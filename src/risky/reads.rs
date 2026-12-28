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
    "whereis", "hash", "help", "bg", "fg", "disown", "sleep", "setopt", "unsetopt",
    "ls", "eza", "cat", "bat", "head", "tail", "less", "more", "wc", "nl", "od", "hexdump", "strings", "file", "stat", "du", "df", "realpath", "readlink", "basename", "dirname", "tac", "rev", "seq", "shuf",
    "grep", "egrep", "fgrep", "zgrep", "rg", "ag", "ack", "cut", "tr", "paste", "join", "comm", "diff", "cmp", "colordiff", "delta", "fold", "fmt", "expand", "unexpand", "column", "jq", "gron", "xq", "zcat",
    "gzcat", "bzcat", "xzcat", "date", "cal", "man", "info", "tldr", "mktemp", "bc", "expr", "yes", "md5", "md5sum", "shasum", "sha1sum", "sha256sum", "sha512sum", "cksum", "b2sum",
    "whoami", "id", "groups", "users", "who", "w", "last", "hostname", "uname", "sw_vers", "arch", "uptime", "ps", "pgrep", "top", "lsof", "netstat", "ss", "dig", "nslookup", "host", "whois", "ping",
    "traceroute", "printenv", "locale", "getconf", "nproc", "free", "vmstat", "iostat", "system_profiler", "journalctl", "dmesg", "mdfind", "mdls", "apt-cache", "dpkg-query", "otool", "nm", "objdump",
    "readelf", "ldd", "lipo", "dwarfdump", "ffprobe", "identify", "mediainfo", "pdfinfo", "cloc", "tokei", "scc", "difft", "code2prompt",
];

/// The readers that write a file when a flag names one: (name, its short flags with a value, the flags that name the file).
const INTO: &[(&str, &str, &[&str])] = &[
    ("shuf", "ino", &["-o", "--output"]), ("less", "oOpPjkbhtTxyz", &["-o", "-O", "--log-file", "--LOG-FILE"]), ("info", "dfkno", &["-o", "--output", "--dribble"]), ("dwarfdump", "o", &["-o", "--out-file"]), ("ffprobe", "o", &["-o"]),
    ("cloc", "", &["--out", "--report-file", "--write-lang-def"]), ("scc", "of", &["-o", "--output"]), ("code2prompt", "oO", &["-o", "-O", "--output", "--output-file"]),
];

/// What runs other programs or a script of its own: no "--help" and no "--dry-run" on its line says that nothing happens.
const RUNNERS: &[&str] = &["osascript", "expect", "tclsh", "wish", "parallel", "socat", "script", "gdb", "lldb", "strace", "ltrace", "dtruss", "flock", "systemd-run", "systemd-inhibit", "unshare", "nsenter", "chroot", "entr", "unbuffer",
    "chronic", "taskset", "at", "batch", "ghci", "runghc", "elixir", "erl", "escript", "clojure", "clj", "scala", "groovy", "racket", "guile", "sbcl", "ocaml", "powershell", "pwsh", "screen", "tmux"];

/// What xargs and fd put behind a command: names nobody can tell from the line.
pub(super) const HANDED: &str = "$@";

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

/// Whether `flag` is `name` or short for it: most programs take "--outp" for "--output". Not where the short one is a flag
/// of its own.
fn short_for(flag: &str, name: &str) -> bool {
    flag == name || (flag.len() > 3 && flag.starts_with("--") && name.starts_with(flag) && !matches!(flag, "--head" | "--checkpoint" | "--list"))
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
            let (k, v) = a.split_once('=').map_or((a.as_str(), None), |(k, v)| (k, Some(v)));
            let named = long.iter().find(|l| **l == k).or_else(|| long.iter().find(|l| short_for(k, l)));
            let v = if v.is_none() && named.is_some() { next() } else { v };
            o.flags.push((named.map_or(k, |n| n).to_string(), v));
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

    /// The same for what must not be missed: cut short too.
    fn may(&self, names: &[&str]) -> bool {
        self.flags.iter().any(|(k, _)| names.iter().any(|n| short_for(k, n)))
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
    name == HANDED || any(&w, GOALS) && !any(&w, &["check", "dry", "status", "list", "diff", "plan", "verify"])
}

/// Functions that write, load or stop something from inside a query.
const ACTS: &[&str] = &["writefile", "load_extension", "edit", "lo_export", "lo_import", "lo_unlink", "pg_terminate_backend", "pg_cancel_backend", "pg_reload_conf", "pg_rotate_logfile", "pg_switch_wal", "pg_file_write", "pg_file_unlink",
    "pg_file_rename", "pg_logical_emit_message", "setval", "dblink_exec", "query_to_file", "sys_exec", "sys_eval"];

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
            "with" | "explain" => !has(&["insert", "update", "delete", "merge", "into", "create"]),
            // (one that sets something says so: "pragma user_version = 3")
            "pragma" => !one.contains('=') || has(&["query_only", "busy_timeout", "foreign_keys", "case_sensitive_like", "cache_size"]),
            "set" => !has(&["global", "persist", "persist_only", "password"]),
            "show" | "describe" | "desc" | "use" | "begin" | "commit" | "rollback" | "end" => true,
            w if w.starts_with(['.', '\\']) => shell(w),
            _ => false,
        };
        if !ok || has(ACTS) || !asides(one).iter().all(|c| shell(c)) {
            return false;
        }
    }
    some
}

/// Whether a command of a database's own shell reads: sqlite's and duckdb's behind a dot, psql's behind a backslash.
fn shell(word: &str) -> bool {
    const DOTS: &[&str] = &["tables", "table", "schema", "fullschema", "indexes", "indices", "index", "databases", "dbinfo", "dump", "headers", "header", "mode", "width", "widths", "nullvalue", "separator", "timer", "stats", "show", "help", "quit", "exit",
        "limit", "eqp", "explain", "echo", "bail", "print", "changes", "lint", "sha3sum", "timeout", "version", "maxrows", "maxwidth", "columns", "rows", "highlight", "vfsinfo", "vfslist", "selftest", "connection", "auth", "prompt", "scanstats"];
    match word.strip_prefix('.') {
        Some(w) => DOTS.contains(&w),
        None => word.strip_prefix('\\').is_some_and(|c| c.starts_with('d') || matches!(c, "" | "l" | "x" | "gx" | "timing" | "pset" | "conninfo" | "a" | "t" | "q" | "echo" | "encoding" | "sf" | "sv" | "z")),
    }
}

/// psql's commands behind a statement ("select 1 \g out"), not the backslashes in its texts.
fn asides(one: &str) -> Vec<String> {
    let (mut out, mut quote) = (vec![], None);
    for (i, c) in one.char_indices() {
        match (quote, c) {
            (Some(q), _) => quote = (c != q).then_some(q),
            (None, '\'' | '"') => quote = Some(c),
            (None, '\\') => out.push(one[i..].split(|c: char| c.is_whitespace() || c == '|').next().unwrap_or_default().to_ascii_lowercase()),
            _ => {}
        }
    }
    out
}

/// Whether a value takes a file's contents, or the environment's: "$(base64 < key)", "$(cat key)".
pub(super) fn contents(value: &str) -> bool {
    value.match_indices("$(").map(|(i, _)| &value[i + 2..]).chain(value.split('`').skip(1).step_by(2)).any(|line| {
        line.replace("<<<", " ").replace("<<", " ").contains('<')
            || line.split(['|', ';', '&', '(', ')', '\n']).any(|c| c.split_whitespace().next().is_some_and(|w| matches!(base(w), "cat" | "base64" | "xxd" | "od" | "openssl" | "security" | "env" | "printenv" | "gzip" | "tar")))
    })
}

/// What fd has run on what it finds: "-x CMD ... ;", "-xCMD", "-HX CMD", "--exec=CMD".
fn fd(args: &[String]) -> Vec<Vec<String>> {
    let (mut out, mut i) = (vec![], 0);
    while let Some(a) = args.get(i).filter(|a| *a != "--") {
        i += 1;
        let first = if let Some(r) = a.strip_prefix("--exec-batch").or(a.strip_prefix("--exec")) {
            Some(r)
        } else {
            // (behind a letter that takes a value stands the value)
            a.strip_prefix('-').and_then(|r| r.char_indices().find(|(_, c)| "xXdEtecSoj-".contains(*c)).filter(|(_, c)| matches!(c, 'x' | 'X')).map(|(at, _)| &r[at + 1..]))
        };
        let Some(first) = first.map(|f| f.trim_start_matches('=')) else { continue };
        let mut one: Vec<String> = Some(first).filter(|f| !f.is_empty()).map(String::from).into_iter().collect();
        while let Some(a) = args.get(i) {
            i += 1;
            if a == ";" {
                break;
            }
            one.push(a.clone());
        }
        if !one.iter().any(|w| w.contains('{')) {
            one.push(HANDED.into());
        }
        out.push(one);
    }
    out
}

/// The files and folders a command writes to by a flag of its own, for a run that keeps to its folder.
pub(super) fn aims<'a>(name: &str, args: &'a [String]) -> Vec<&'a str> {
    match name {
        "cp" | "ln" | "install" | "mv" => opts(args, "t", &["--target-directory"]).values(&["-t", "--target-directory"]),
        "curl" => opts(args, "AbcCdDeEFhHKmoPQrtTuUwxXyYz", &["--output", "--output-dir", "--cookie-jar", "--dump-header"]).values(&["-o", "--output", "--output-dir", "-c", "--cookie-jar", "-D", "--dump-header"]),
        "wget" => opts(args, "OPoaUtTwQeDlARXIi", &["--output-document", "--directory-prefix", "--output-file"]).values(&["-O", "--output-document", "-P", "--directory-prefix", "-o", "--output-file"]),
        "sort" | "shuf" => opts(args, "oktSTin", &["--output"]).values(&["-o", "--output"]),
        "tar" | "bsdtar" | "gtar" => opts(args, "CfTXb", &["--directory", "--file"]).values(&["-C", "--directory"]),
        "unzip" => opts(args, "dP", &[]).values(&["-d"]),
        // (not where it only looks at a key: -l its fingerprint, -y its public half, -F a host, -B, -e)
        "ssh-keygen" => {
            let o = opts(args, "bCEfFGIJjKMmNnOPRrSsTtVWwYZz", &[]);
            if o.has(&["-l", "-y", "-F", "-B", "-e"]) { vec![] } else { o.values(&["-f"]) }
        }
        _ => vec![],
    }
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
            // ("-Pcat")
            let glued = names.iter().find(|n| n.len() == 2 && a.len() > 2 && a.starts_with(**n)).map(|n| (*n, Some(&a[2..])));
            let (flag, line) = glued.unwrap_or_else(|| a.split_once('=').map_or((a.as_str(), args.get(i + 1).map(String::as_str)), |(k, v)| (k, Some(v))));
            if names.iter().any(|n| short_for(flag, n)) { self.sub().line(line.unwrap_or_default()) } else { None }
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
            "LD_PRELOAD" | "DYLD_INSERT_LIBRARIES" | "BASH_ENV" | "PYTHONSTARTUP" | "PERL5OPT" | "RUBYOPT" | "GIT_CONFIG_PARAMETERS" | "TAR_OPTIONS" => alone(true),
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
            _ if key.starts_with("protocol.") && value == "always" => Some(format!("git: {key} has it start programs")),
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
    pub(super) fn changing(&self, name: &str, word: &str, args: &[String], s: &Seg) -> Option<String> {
        let changes = |what: bool| what.then(|| format!("{name}: changes something"));
        let writes = |files: &[&str]| self.not_writable(name, files);
        let sends = |what: bool| what.then(|| format!("{name}: sends something"));
        let flag = |names: &[&str]| args.iter().any(|a| names.contains(&a.split_once('=').map_or(a.as_str(), |a| a.0)));
        // the word behind a flag that is not read as letters (find -fprint, openssl -out)
        let after = |names: &[&str]| after(args, names);
        // (cut short too: for what must not be missed)
        let might = |names: &[&str]| args.iter().any(|a| names.iter().any(|n| short_for(a.split_once('=').map_or(a.as_str(), |a| a.0), n)));
        let dry = || args.iter().take_while(|a| *a != "--").any(|a| a == "--dry-run" || a.strip_prefix("--dry-run=").is_some_and(|v| v != "none" && v != "false"));
        // "prettier@3", "@biomejs/biome"
        let name = name.split_once('@').map_or(name, |n| if n.0.is_empty() { name } else { n.0 });
        let plain = opts(args, "", &[]);
        if READERS.contains(&name) {
            // but for a program or a file they are told to use
            let into = INTO.iter().find(|i| i.0 == name).and_then(|(_, short, names)| writes(&opts(args, short, names).values(names)));
            return self.told(args, &["--pager", "--pre", "--hostname-bin", "--compress-program"]).or(into).or_else(|| match name {
                "man" => self.told(args, &["-P"]),
                "mapfile" | "readarray" => self.told(args, &["-C"]),
                // ("-us x"; not "-Iseconds" and "-v+1s")
                "date" => changes(might(&["--set"]) || args.iter().any(|a| a.starts_with('-') && !a.starts_with("--") && a.split(['I', 'd', 'f', 'r', 'v']).next().is_some_and(|a| a.contains('s')))),
                "hostname" => changes(!plain.words.is_empty()),
                "lipo" => writes(&after(&["-output", "-o"])),
                "identify" => writes(&after(&["-write"])),
                "file" => changes(plain.may(&["-C", "--compile"])),
                "xq" => changes(plain.may(&["-i", "--in-place"])),
                "journalctl" => changes(args.iter().any(|a| ["--vacuum", "--rotate", "--flush", "--sync"].iter().any(|f| a.starts_with(f)))),
                "dmesg" => changes(plain.may(&["-c", "-C", "--clear", "--read-clear"])),
                // a name that is looked up is told to its server
                "dig" | "nslookup" | "host" | "whois" | "ping" => sends(self.tells(&plain.words)),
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
                let far = matches!(name, "rsync" | "scp");
                let o = opts(args, match name { "rsync" => "efBTM", "scp" => "cDFiJloPSX", "install" => "tmogS", _ => "tS" }, &["--target-directory", "--rsh", "--rsync-path", "--log-file", "--backup-dir", "--partial-dir", "--suffix"]);
                if let Some(why) = o.values(&["-e", "--rsh", "--rsync-path"]).iter().chain(o.values(&["-S"]).iter().filter(|_| name == "scp")).find_map(|v| if *v == "rsync" { None } else { self.connects(v) }).or_else(|| self.by_way(&o)) {
                    return Some(why);
                }
                if name == "rsync" && (dry() || o.has(&["-n"])) {
                    return None;
                }
                if o.may(&["--remove-source-files"]) {
                    return changes(true);
                }
                let to = o.values(&["-t", "--target-directory"]).into_iter().next().filter(|_| !far).or(o.words.last().copied());
                // "host:x"
                if far && to.is_some_and(|t| t.split_once(':').is_some_and(|(host, _)| !host.contains('/'))) {
                    return sends(true);
                }
                // (a link with one name goes where the shell is)
                let to = if name == "ln" && o.words.len() == 1 && !o.may(&["-t", "--target-directory"]) { Some("./link") } else { to };
                writes(&o.values(&["--log-file", "--backup-dir", "--partial-dir"])).or_else(|| to.map_or_else(|| changes(true), |t| writes(&[t])))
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
                if more.is_some() || !(might(&["--in-place"]) || args.iter().any(|a| a.starts_with('-') && !a.starts_with("--") && a.split('e').next().unwrap_or(a).contains(['i', 'I']))) {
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
                // (gawk's -o, -p and -d write what they know of the program)
                if o.values(&["-i", "--include"]).iter().any(|f| f.contains("inplace")) || o.may(&["-o", "-p", "-d", "--pretty-print", "--profile", "--dump-variables"]) {
                    return changes(true);
                }
                files.iter().find_map(|f| self.script(f)).or_else(|| said.iter().find_map(|t| match code::awk(t) {
                    Some((to, runs)) => writes(&to.iter().map(String::as_str).collect::<Vec<_>>()).or_else(|| runs.iter().find_map(|r| self.sub().line(r))),
                    None => Some(format!("{name}: its program writes or starts something")),
                }))
            }
            "pandoc" if might(&["--filter", "--lua-filter", "--pdf-engine", "--extract-media", "--log"]) || plain.has(&["-F", "-L"]) => changes(true),
            "dot" if plain.has(&["-O"]) => changes(!self.here()),
            "sort" | "tree" | "pandoc" | "dot" | "base64" => self.told(args, &["--compress-program"]).or_else(|| writes(&opts(args, "oktSTIPL", &["--output"]).values(&["-o", "--output"]))),
            "uniq" | "xxd" => writes(opts(args, if name == "uniq" { "fsw" } else { "cglos" }, &["--skip-fields", "--skip-chars", "--check-chars"]).words.get(1..).unwrap_or_default()),
            "yq" if plain.may(&["-i", "--inplace", "--in-place", "-s", "--split-exp", "--split-exp-file"]) => changes(true),
            "yq" => None,
            "openssl" => writes(&after(&["-out", "-keyout"])),
            "pdftotext" => writes(&[plain.words.get(1).copied().unwrap_or("text beside it")]),
            "patch" => if dry() || self.here() { None } else { changes(true) },
            "find" => {
                let starts: Vec<&str> = args.iter().map(String::as_str).take_while(|a| !a.starts_with(['-', '(', '!'])).collect();
                if args.iter().any(|a| a == "-delete") && (starts.is_empty() || !starts.iter().all(|p| self.temporary(p))) {
                    return changes(true);
                }
                writes(&after(&["-fprint", "-fprint0", "-fprintf", "-fls"])).or_else(|| super::execs(args).into_iter().find_map(|r| {
                    // what it hands on is where it looks
                    let r: Vec<String> = r.iter().map(|w| if w.contains("{}") { w.replace("{}", starts.first().unwrap_or(&".")) } else { w.clone() }).collect();
                    self.rest(&r)
                }))
            }
            "fd" | "fdfind" => fd(args).iter().find_map(|r| self.rest(r)),
            "tar" | "bsdtar" | "gtar" => self.tar(name, args),
            "unzip" => {
                let to = opts(args, "dP", &[]).values(&["-d"]);
                // (-: lets it out of the folder)
                if plain.has(&["-l", "-p", "-t", "-v", "-Z"]) { None } else if to.is_empty() { changes(!self.here()) } else if plain.has(&["-:"]) { changes(true) } else { writes(&to) }
            }
            "gzip" | "gunzip" | "pigz" | "bzip2" | "bunzip2" | "xz" | "unxz" | "lzma" | "zstd" | "unzstd" | "zstdmt" | "lz4" | "brotli" => {
                let to = opts(args, "o", &["--output"]).values(&["-o", "--output"]);
                if !to.is_empty() { writes(&to) } else if plain.has(&["-c", "-l", "-t", "--stdout", "--list", "--test"]) || plain.words.is_empty() { None } else { writes(&plain.words) }
            }
            "zip" => self.told(args, &["-TT", "--unzip-command"]).or_else(|| if plain.may(&["-m", "--move"]) { changes(true) } else { writes(&after(&["-O", "--out", "--output-file"])).or_else(|| writes(&[plain.word(0)])) }),
            // ---- the web and other machines ----
            "curl" => {
                let o = opts(args, "AbcCdDeEFhHKmoPQrtTuUwxXyYz", &["--output", "--output-dir", "--request", "--cookie-jar", "--dump-header", "--data", "--data-raw", "--data-binary", "--data-urlencode", "--data-ascii", "--form", "--form-string",
                    "--upload-file", "--json", "--header", "--proxy-header", "--url", "--url-query", "--config", "--write-out", "--etag-save", "--hsts", "--alt-svc", "--trace", "--trace-ascii", "--stderr", "--libcurl", "--quote", "--prequote", "--postquote",
                    "--variable", "--user", "--user-agent", "--cookie", "--referer", "--proxy", "--max-time", "--connect-timeout", "--retry", "--resolve", "--cacert", "--cert", "--key"]);
                const DATA: &[&str] = &["-d", "--data", "--data-binary", "--data-ascii", "--json", "-F", "--form"];
                let methods = o.values(&["-X", "--request"]);
                let data = o.has(DATA) || o.has(&["--data-raw", "--data-urlencode", "--form-string"]);
                // a file's contents, into the address or a header: "-G -d @key", "-H @key", "?k=$(base64 < key)"
                let file = o.values(DATA).iter().chain(&o.values(&["-H", "--header", "--proxy-header", "-w", "--write-out"])).any(|v| v.starts_with('@'))
                    || o.values(&["--data-urlencode", "--url-query", "--variable"]).iter().any(|v| v.split_once('@').is_some_and(|(k, _)| !k.contains('=')))
                    || self.tells(&o.words) || self.tells(&o.values(&["--url", "--url-query", "-d", "--data", "--data-raw", "--data-urlencode"]));
                let addresses = o.words.iter().chain(&o.values(&["--url"])).any(|u| ["gopher", "dict:", "telnet", "smtp", "mqtt"].iter().any(|s| u.to_ascii_lowercase().starts_with(s)));
                if file || addresses || o.has(&["-T", "--upload-file", "-Q", "--quote", "--prequote", "--postquote"]) || methods.iter().any(|m| !matches!(m.to_ascii_uppercase().as_str(), "GET" | "HEAD" | "OPTIONS"))
                    || (data && !o.may(&["-G", "--get"]) && methods.first() != Some(&"GET")) {
                    return sends(true);
                }
                if o.has(&["-K", "--config"]) || o.values(&["-w", "--write-out"]).iter().any(|v| v.contains("%output{")) {
                    return Some("curl: is told by a file, or to write one".into());
                }
                let named = o.values(&["-o", "--output"]);
                // (one behind the other: "--output-dir /tmp -o ../x")
                let into: Vec<String> = match o.values(&["--output-dir"]).last() {
                    Some(d) if named.is_empty() => vec![d.to_string()],
                    Some(d) => named.iter().map(|f| format!("{d}/{f}")).collect(),
                    None if o.may(&["-O", "--remote-name", "--remote-name-all", "-J", "--remote-header-name"]) && !self.here() => return changes(true),
                    None => named.iter().map(|f| f.to_string()).collect(),
                };
                writes(&into.iter().map(String::as_str).collect::<Vec<_>>()).or_else(|| writes(&o.values(&["-c", "--cookie-jar", "-D", "--dump-header", "--etag-save", "--hsts", "--alt-svc", "--trace", "--trace-ascii", "--stderr", "--libcurl"])))
            }
            "wget" => {
                let o = opts(args, "OPoaUtTwQeDlARXIi", &["--output-document", "--directory-prefix", "--output-file", "--append-output", "--execute", "--save-cookies", "--warc-file", "--hsts-file", "--rejected-log", "--use-askpass"]);
                if o.may(&["--post-data", "--post-file", "--method", "--body-data", "--body-file"]) || self.tells(&o.words) {
                    return sends(true);
                }
                // (a line of its settings: "-e robots=off")
                if o.has(&["--use-askpass"]) || o.values(&["-e", "--execute"]).iter().any(|v| !v.trim_start().starts_with("robots")) {
                    return changes(true);
                }
                let to = o.values(&["-O", "--output-document", "-P", "--directory-prefix"]);
                writes(&o.values(&["-o", "--output-file", "-a", "--append-output", "--save-cookies", "--warc-file", "--hsts-file", "--rejected-log"])).or_else(|| if o.has(&["--spider"]) { None } else if to.is_empty() { changes(!self.here()) } else { writes(&to) })
            }
            "http" | "https" | "xh" => {
                let o = opts(args, "oajspAx", &["--output", "--session", "--auth", "--pretty", "--style", "--print", "--proxy", "--timeout"]);
                // (what comes in is what it posts)
                let fed = (s.piped || s.text.is_some() || s.from.as_deref().is_some_and(|f| f != "/dev/null")) && !flag(&["--ignore-stdin", "-I"]);
                sends(fed || self.tells(&o.words) || o.words.iter().enumerate().any(|(i, w)| (i == 0 && !matches!(*w, "GET" | "HEAD" | "OPTIONS") && w.chars().all(|c| c.is_ascii_uppercase())) || (i > 0 && w.contains(['=', '@']) && !w.contains("==") && !w.contains("://"))))
                    .or_else(|| if o.may(&["-d", "--download"]) && !o.has(&["-o", "--output"]) { changes(!self.here()) } else { writes(&o.values(&["-o", "--output"])) })
            }
            // is a port open: anything else goes over the line
            "nc" | "ncat" | "netcat" => sends(!plain.has(&["-z"]) || plain.has(&["-e", "-c", "-l"])),
            "ssh" => {
                let o = opts(args, "bcDEeFIiJLlmOopQRSWw", &[]);
                if let Some(why) = self.by_way(&o) {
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
            "codesign" => changes(!plain.has(&["-d", "-v", "--verify", "--display"]) || plain.may(&["-s", "-f", "--sign", "--force", "--remove-signature"])),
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
                    "exec" | "x" | "dlx" => self.runner(behind()),
                    _ if dry() => None,
                    // (its script gets the words behind "--")
                    "run" | "run-script" => changes(goal(sub) && !args.iter().any(|a| a == "--dry-run")),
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
            "npx" | "bunx" | "uvx" | "pipx" => self.runner(args),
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
            // python's own: a second name is where it writes, and what it times is code
            "json.tool" => writes(opts(args, "", &["--indent"]).words.get(1..).unwrap_or_default()),
            "timeit" if args.iter().any(|a| code::writes("python", a)) => changes(true),
            // a small shell of its own (cmake -E rm), and what a build puts elsewhere
            "cmake" if flag(&["-E", "-P", "--install"]) || args.windows(2).any(|w| matches!(w[0].as_str(), "--target" | "-t") && goal(&w[1])) => changes(true),
            "cc" | "gcc" | "g++" | "clang" | "clang++" | "rustc" if after(&["-o"]).iter().any(|f| !self.may_write(f) && !self.inside(self.resolve(f).as_deref(), false)) => writes(&after(&["-o"])),
            n if CHECKS.contains(&n) => {
                let mends = plain.flags.iter().any(|(k, _)| MENDS.contains(&k.as_str()) && !(matches!(k.as_str(), "-i" | "-w") && !matches!(n, "prettier" | "gofmt" | "goimports" | "shfmt" | "clang-format")))
                    || (matches!(n, "jest" | "vitest" | "playwright") && plain.has(&["-u", "--update"])) || (n == "rubocop" && plain.has(&["-a", "-A"]));
                changes(mends || goal(plain.word(0)))
            }
            "uv" | "poetry" | "pdm" | "pipenv" | "hatch" | "rye" | "conda" | "mamba" | "bundle" | "dotenv" | "direnv" | "doppler" | "mise" | "asdf" | "nix" | "op" if matches!(plain.word(0), "run" | "exec") => {
                let at = args.iter().position(|a| a == plain.word(0)).unwrap_or(0) + 1;
                // (direnv names its folder first)
                self.rest(tool(&args[at..]).get(usize::from(name == "direnv")..).unwrap_or_default())
            }
            // the shell reads what it repeats
            "watch" => {
                let mut i = 0;
                while args.get(i).is_some_and(|a| a.starts_with('-')) {
                    i += if matches!(args[i].as_str(), "-n" | "--interval" | "-q" | "--equexit") { 2 } else { 1 };
                }
                self.sub().line(&args.get(i..).unwrap_or_default().join(" "))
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
                    let packs = matches!(module.as_str(), "zipfile" | "tarfile") && !flag(&["-l", "-t", "--list", "--test"]);
                    return if known { self.rest(&args[i + 1..]) } else { changes(packs || goal(module) || module == "venv" && !self.temporary(args.get(i + 2)?)) };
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
            "crontab" => { let o = opts(args, "u", &[]); changes(!o.has(&["-l"]) || o.has(&["-r", "-e", "-i"]) || !o.words.is_empty()) }
            // what is in the keychain, not the passwords themselves
            "security" => match plain.word(0) {
                "find-generic-password" | "find-internet-password" | "find-certificate" | "find-identity" | "verify-cert" | "show-keychain-info" | "error" | "help" => plain.has(&["-w", "-g"]).then(|| "security: hands out a password".into()),
                "list-keychains" | "default-keychain" | "login-keychain" => changes(plain.has(&["-s"])),
                _ => changes(true),
            },
            "defaults" => changes(!matches!(plain.word(0), "read" | "domains" | "find" | "help" | "read-type")),
            "plutil" => changes(!plain.has(&["-p", "--lint"]) && !flag(&["-lint"])),
            "dpkg" => changes(!plain.has(&["-l", "-L", "-s", "-S"])),
            // ---- databases ----
            "sqlite3" | "duckdb" | "psql" | "mysql" | "mariadb" | "clickhouse-client" | "bq" => {
                let o = opts(args, "cefdhpUu", &["--command", "--execute", "--file", "--query", "--host", "--port", "--dbname", "--username", "--user"]);
                // (their flags are words behind one dash; the first word is the database)
                if matches!(name, "sqlite3" | "duckdb") {
                    let (mut words, mut said, mut i) = (vec![], vec![], 0);
                    while let Some(a) = args.get(i) {
                        i += 1;
                        match a.trim_start_matches('-') {
                            _ if !a.starts_with('-') => words.push(a.as_str()),
                            "cmd" | "c" | "s" => { said.extend(args.get(i).map(String::as_str)); i += 1; }
                            "init" | "f" | "A" | "archive" | "ui" => return changes(true),
                            "separator" | "nullvalue" | "newline" | "vfs" | "maxsize" | "mmap" | "escape" => i += 1,
                            _ => {}
                        }
                    }
                    said.extend(words.into_iter().skip(1).chain(s.text.as_deref()));
                    // (a database opened to read still has a shell: ".shell rm x")
                    let own = said.iter().flat_map(|t| t.split([';', '\n'])).filter_map(|l| l.split_whitespace().next()).filter(|w| w.starts_with('.')).all(|w| shell(&w.to_ascii_lowercase()));
                    return changes(!(flag(&["-readonly", "--readonly"]) && own && !said.is_empty()) && !sql(&said.join(" ; ")));
                }
                if let Some(why) = self.told(args, &["--pager"]).or_else(|| writes(&opts(args, "cefdhpUuoL", &["--output", "--log-file", "--tee"]).values(&["-o", "-L", "--output", "--log-file", "--tee"]))) {
                    return Some(why);
                }
                if name == "bq" && args.iter().any(|a| ["--destination", "--append", "--replace", "--schedule"].iter().any(|f| a.starts_with(f))) {
                    return changes(true);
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
            _ if (args.len() == 1 && matches!(args[0].as_str(), "--version" | "-V" | "-v" | "-h" | "version" | "help")) || helps(name, args) => None,
            _ => {
                let o = opts(args, "nRl", &["--namespace", "--context", "--kubeconfig", "--profile", "--region", "--project", "--output", "--host", "--file", "--config"]);
                let builds = matches!(name, "docker" | "podman") && o.words.iter().take(2).any(|w| *w == "build") && !flag(&["--push"]);
                // (its words are names: "logs deploy/x")
                let logs = matches!(name, "docker" | "podman" | "kubectl") && o.word(0) == "logs";
                (!builds && !logs && (!dry() || RUNNERS.contains(&name)) && !reads(&o.words)).then(|| format!("{name}: not known to only read"))
            }
        }
    }

    fn git(&self, args: &[String]) -> Option<String> {
        let (i, at) = self.git_at(args);
        let verb = args.get(i)?.as_str();
        let rest = &args[i + 1..];
        let o = opts(rest, "", &["--sort", "--format", "--message"]);
        let first = o.words.first().copied();
        let has = |names: &[&str]| rest.iter().any(|a| names.contains(&a.split_once('=').map_or(a.as_str(), |a| a.0)));
        let to: Vec<&str> = rest.iter().filter_map(|a| a.split_once('=').filter(|(k, _)| short_for(k, "--output") || short_for(k, "--output-directory")).map(|a| a.1)).chain(rest.windows(2).filter(|w| short_for(&w[0], "--output") || short_for(&w[0], "--output-directory") || w[0] == "-o" && matches!(verb, "archive" | "format-patch")).map(|w| w[1].as_str())).collect();
        if let Some(f) = to.iter().find(|f| !self.may_write(f)) {
            return Some(format!("git {verb}: writes {f}"));
        }
        // a program of its own ("difftool -x", "fetch --upload-pack")
        if let Some(why) = self.told(rest, &["--extcmd", "--upload-pack", "--exec", "--open-files-in-pager"]).or_else(|| match verb { "difftool" => self.told(rest, &["-x"]), "clone" => self.told(rest, &["-u"]).or_else(|| after(rest, &["-c", "--config"]).iter().filter_map(|c| c.split_once('=')).find_map(|(k, v)| self.setting(k, v))), _ => None }) {
            return Some(why);
        }
        if verb == "grep" && rest.iter().any(|a| a.starts_with("-O")) {
            return Some("git grep: opens what it finds".into());
        }
        let lists = has(&["-l", "--list", "--contains", "--no-contains", "--merged", "--no-merged", "--points-at", "--show-current", "--get", "--get-all", "--get-regexp", "-a", "-r", "-v", "-vv"]);
        let changes = o.may(&["-d", "-D", "--delete", "-m", "-M", "--move", "-c", "-C", "--copy", "-f", "--force", "--unset", "--unset-all", "--add", "--replace-all", "-e", "--edit", "-u", "--set-upstream-to"]);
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
        // (not a message's text, nor a word for a command of its own: "commit -m --help", "bisect run x --dry-run")
        let dry = matches!(verb, "push" | "pull" | "fetch" | "add" | "rm" | "mv" | "clean" | "commit" | "prune" | "remote" | "worktree" | "notes" | "send-email" | "lfs")
            && rest.iter().take_while(|a| *a != "--").enumerate().any(|(i, a)| a == "--dry-run" && !(i > 0 && (rest[i - 1].starts_with('-') && !rest[i - 1].starts_with("--") && rest[i - 1].ends_with(['m', 'F', 'C', 'c', 't']) || matches!(rest[i - 1].as_str(), "--message" | "--file"))));
        if reads || dry || rest.first().is_some_and(|a| a == "--help") {
            return None;
        }
        // a repository of its own in a temporary folder
        let mine = at.is_some_and(|p| self.temporary(&p.to_string_lossy())) || (matches!(verb, "clone" | "init") && o.words.last().is_some_and(|d| self.temporary(d)));
        (verb == "push" || !mine).then(|| format!("git {verb}: changes the repository"))
    }

    /// A command's files, where one is not to be written.
    fn not_writable(&self, name: &str, files: &[&str]) -> Option<String> {
        files.iter().find(|f| !self.may_write(f)).map(|f| format!("{name}: writes {f}"))
    }

    /// Whether words that go out hold a file's contents, by themselves or by a variable the line filled with them.
    fn tells(&self, words: &[&str]) -> bool {
        words.iter().any(|w| contents(w) || self.own.iter().filter_map(|o| o.strip_prefix('<')).any(|k| w.contains(&format!("${{{k}")) || w.match_indices(&format!("${k}")).any(|(i, m)| !w[i + m.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))))
    }

    /// What ssh and scp start on their way: "-o ProxyCommand=...".
    fn by_way(&self, o: &Opts) -> Option<String> {
        o.values(&["-o"]).iter().filter_map(|v| v.split_once(['=', ' '])).filter(|(k, _)| k.to_ascii_lowercase().ends_with("command")).find_map(|(_, v)| self.sub().line(v))
    }

    /// What npx, npm exec and the like run: a tool with its words, or a line of its own (`-c`).
    fn runner(&self, args: &[String]) -> Option<String> {
        let rest = tool(args);
        match args[..args.len() - rest.len()].iter().find(|a| *a == "-c" || short_for(a.split_once('=').map_or(a, |a| a.0), "--call")) {
            Some(a) => self.sub().line(a.split_once('=').map(|a| a.1).or(rest.first().map(String::as_str)).unwrap_or_default()),
            None => self.rest(rest),
        }
    }

    /// tar: what it does stands in any of its flags, or in its first word without a dash ("xzfC a.tgz dir").
    fn tar(&self, name: &str, args: &[String]) -> Option<String> {
        const VALUES: &str = "CfTXbIKNVgF";
        let (mut line, mut rest): (Vec<String>, _) = (vec![], args);
        if let Some(first) = args.first().filter(|a| !a.starts_with('-')) {
            rest = &args[1..];
            for c in first.chars() {
                line.push(format!("-{c}"));
                if VALUES.contains(c) && let Some((v, r)) = rest.split_first() {
                    line.push(v.clone());
                    rest = r;
                }
            }
        }
        line.extend(rest.iter().cloned());
        let o = opts(&line, VALUES, &["--file", "--directory", "--files-from", "--exclude", "--exclude-from", "--transform", "--strip-components", "--owner", "--group", "--mode", "--mtime", "--format", "--use-compress-program", "--to-command", "--checkpoint-action",
            "--rsh-command", "--rmt-command", "--info-script", "--new-volume-script", "--listed-incremental", "--index-file"]);
        let runs = o.values(&["-I", "-F", "--use-compress-program", "--to-command", "--rsh-command", "--rmt-command", "--info-script", "--new-volume-script"]).into_iter().chain(o.values(&["--checkpoint-action"]).into_iter().filter_map(|v| v.strip_prefix("exec=")));
        if let Some(why) = runs.into_iter().find_map(|r| self.sub().line(r)).or_else(|| self.not_writable(name, &o.values(&["-g", "--listed-incremental", "--index-file"]))) {
            return Some(why);
        }
        let changes = |what: bool| what.then(|| format!("{name}: changes something"));
        if o.may(&["-x", "--extract", "--get"]) {
            if o.has(&["-O", "--to-stdout"]) {
                return None;
            }
            // (each -C from where the one before it led; -P: where the archive says)
            let to = o.values(&["-C", "--directory"]).iter().fold(String::from("."), |at, d| if d.starts_with(['/', '~', '$']) { d.to_string() } else { format!("{at}/{d}") });
            changes(o.may(&["-P", "--absolute-names", "--absolute-paths"])).or_else(|| if to == "." { changes(!self.here()) } else { self.not_writable(name, &[&to]) }).or_else(|| self.not_writable(name, &o.values(&["--one-top-level"])))
        } else if o.has(&["-t", "--list"]) {
            None
        } else {
            // (without a file: to its output)
            changes(o.may(&["--remove-files"])).or_else(|| self.not_writable(name, &o.values(&["-f", "--file"])))
        }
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

/// The words behind these flags, where they are not read as letters.
fn after<'a>(args: &'a [String], names: &[&str]) -> Vec<&'a str> {
    args.windows(2).filter(|w| names.contains(&w[0].as_str())).map(|w| w[1].as_str()).collect()
}

/// A question for a command's own help: "x y --help", with nothing on the line but its names.
fn helps(name: &str, args: &[String]) -> bool {
    let Some((last, before)) = args.split_last() else { return false };
    last == "--help" && before.len() < 4 && !RUNNERS.contains(&name) && before.iter().all(|a| a.starts_with(|c: char| c.is_ascii_alphabetic()) && a.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':')))
}

/// Past a runner's own flags to the tool: "npx --yes -p typescript tsc", "uv run --with x pytest".
fn tool(args: &[String]) -> &[String] {
    let mut i = 0;
    while args.get(i).is_some_and(|a| a.starts_with('-')) {
        i += if matches!(args[i].as_str(), "-p" | "--package" | "--with" | "--python" | "--extra" | "--group" | "--project" | "--directory" | "-n" | "-e" | "--env" | "--env-file" | "--from" | "--name") { 2 } else { 1 };
    }
    args.get(i..).unwrap_or_default()
}
