//! Rules router v1: picks model and effort per session from cheap signals, before any model call.
//!
//! Evidence (cc-lean sweeps, cc-mid profile): on tiny repos Sonnet 5.5 medium matched Opus 5.5 medium on easy and medium
//! tasks at about a third of the cost but was weaker on hard ones; on real tickets in large repos Opus medium was the best
//! value. No cheap text signal separated hard from medium tasks, so the cheap lane relies on escalation: when verification
//! fails there, the fix rounds run on Opus high.
//! ponytail: one size threshold and two lanes; replace with Jev once the run log has labelled outcomes

use std::{path::Path, process::Command};

pub struct Lane {
    pub name: &'static str,
    pub model: String,
    pub effort: String,
    pub reason: String,
    /// Model and effort for the fix rounds after failed verification (None: stay on the lane).
    pub escalate: Option<(String, String)>,
    pub profile: Profile,
}

/// How claude runs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Profile {
    /// Claude Code's own prompt and tools with the repo's settings, hooks, skills and CLAUDE.md (not the user's personal
    /// ~/.claude setup). For repos that carry agent config: their rules exist for a reason.
    Repo,
    /// tazuna's cc-mid profile: ~10-line prompt, Grep/Glob plus four lean tools, no settings. About 30% cheaper.
    Lean,
    /// The lean prompt with Claude Code's own tools and the repo's settings, hooks, skills and CLAUDE.md: the repo's
    /// rules at close to lean cost. (Hooks match Claude's tool names, so the lean MCP tools would never trigger them.)
    RepoLean,
    /// A plain chat (2026-11-15): a short prompt, no tools, no repo context or checks. Outside coding every harness scored
    /// under the model alone (general set: Opus alone 8.46 against tazuna's 8.30; DeepSeek alone 7.73 against the own
    /// loop's 7.46, which wrote answers into files); this is the model alone.
    Chat,
}

impl Profile {
    pub fn name(self) -> &'static str {
        match self {
            Profile::Repo => "repo",
            Profile::Lean => "lean",
            Profile::RepoLean => "repo-lean",
            Profile::Chat => "chat",
        }
    }
}

/// What agent config a repo carries.
#[derive(Default, Debug)]
pub struct RepoConfig {
    pub instructions: Vec<String>,
    pub settings: bool,
    pub hooks: bool,
    pub skills: usize,
    pub commands: usize,
    pub agents: usize,
    pub mcp: bool,
    /// Anything else under a `.claude/` directory (hook scripts, output styles, ...): unknown, so it needs trust.
    pub other: usize,
    /// `.tazuna/setup.sh`: the desktop runs it in a new worktree (worktree.rs), so it needs trust like a hook.
    pub setup: bool,
    /// `.tazuna.json` declaring shell commands (`verify` or `typecheck`): needs trust like a hook.
    pub tazuna_config: bool,
}

impl RepoConfig {
    /// Config in `cwd` and every parent up to the git root (Claude Code also picks config up from parent directories).
    pub fn read(cwd: &Path) -> Self {
        Self::read_in(cwd, crate::platform::home().as_deref())
    }

    /// `read` with the user's home folder: its .claude is Claude Code's own user folder (projects/, todos/, the user's
    /// settings.json), not a folder's config. Counted, every chat (which runs in the home folder) asked to "Trust folder"
    /// for its "N other .claude entries" (review 12). Files directly in the home folder (a CLAUDE.md, .mcp.json) count.
    fn read_in(cwd: &Path, home: Option<&Path>) -> Self {
        let home = home.map(|h| h.canonicalize().unwrap_or_else(|_| h.to_path_buf()));
        let top = crate::platform::repo(cwd).map(|r| r.0);
        let start = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
        let mut c = RepoConfig::default();
        for dir in start.ancestors() {
            c.add(dir, dir == start, home.as_deref() == Some(dir));
            if top.as_deref().is_none_or(|t| dir == t) {
                break;
            }
        }
        c
    }

    fn add(&mut self, dir: &Path, here: bool, home: bool) {
        let file = |p: &str| dir.join(p).is_file();
        // the home folder's .claude is the user's own (read_in)
        let claude = if home { None } else { Some(dir.join(".claude")) };
        let count = |d: &str| claude.as_ref().and_then(|c| std::fs::read_dir(c.join(d)).ok()).map_or(0, |r| r.flatten().count());
        let settings_text: String = claude.iter().flat_map(|c| ["settings.json", "settings.local.json"].map(|f| c.join(f)))
            .filter_map(|f| std::fs::read_to_string(f).ok()).collect();
        for f in ["CLAUDE.md", ".claude/CLAUDE.md", "AGENTS.md", "CLAUDE.local.md"].iter().filter(|f| file(f) && !(home && f.starts_with(".claude/"))) {
            self.instructions.push(if here { f.to_string() } else { dir.join(f).to_string_lossy().into_owned() });
        }
        self.settings |= claude.as_ref().is_some_and(|c| c.join("settings.json").exists() || c.join("settings.local.json").exists());
        self.hooks |= settings_text.contains("\"hooks\"");
        self.skills += count("skills");
        self.commands += count("commands");
        self.agents += count("agents");
        self.mcp |= file(".mcp.json");
        self.setup |= file(".tazuna/setup.sh");
        self.tazuna_config |= crate::repo_config::has_commands(dir);
        let known = ["CLAUDE.md", "settings.json", "settings.local.json", "skills", "commands", "agents"];
        self.other += claude.and_then(|c| std::fs::read_dir(c).ok())
            .map_or(0, |r| r.flatten().filter(|e| !known.contains(&e.file_name().to_string_lossy().as_ref())).count());
    }

    pub fn any(&self) -> bool {
        !self.instructions.is_empty() || self.runs_code()
    }

    /// Fail closed: any settings file can run code (hooks, apiKeyHelper, statusLine, env, plugins, ...), and so can skills
    /// (they ship scripts), commands, subagent definitions and MCP servers. Only plain instruction files are inert.
    pub fn runs_code(&self) -> bool {
        self.settings || self.skills > 0 || self.commands > 0 || self.agents > 0 || self.mcp || self.other > 0 || self.setup || self.tazuna_config
    }

    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = self.instructions.clone();
        if self.hooks {
            parts.push("hooks".into());
        } else if self.settings {
            parts.push("settings".into());
        }
        let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        if self.skills > 0 {
            parts.push(plural(self.skills, "skill", "skills"));
        }
        if self.commands > 0 {
            parts.push(plural(self.commands, "command", "commands"));
        }
        if self.agents > 0 {
            parts.push(plural(self.agents, "subagent", "subagents"));
        }
        if self.mcp {
            parts.push("MCP servers".into());
        }
        if self.other > 0 {
            parts.push(format!("{} other .claude {}", self.other, if self.other == 1 { "entry" } else { "entries" }));
        }
        if self.setup {
            parts.push("a worktree setup script".into());
        }
        if self.tazuna_config {
            parts.push(".tazuna.json commands".into());
        }
        parts.join(", ")
    }
}

/// Repos with agent config get the repo profile; the rest run lean (equal quality on config-less repos, cheaper).
pub fn profile_for(cwd: &Path) -> (Profile, String) {
    let c = RepoConfig::read(cwd);
    if c.any() { (Profile::Repo, format!("repo config: {}", c.summary())) } else { (Profile::Lean, "no repo config".into()) }
}

/// Repos with at most this many tracked files count as tiny.
const TINY_FILES: usize = 50;

/// The repo's tracked files; None outside a git repo. Counted in the index's header (its entries; `git ls-files` listed
/// them all, 18 ms at 100,000 files before the first frame); a count that says tiny is checked with git (a sparse
/// index keeps whole folders as one entry, a split one most entries elsewhere).
fn tracked(cwd: &Path) -> Option<usize> {
    let (_, git) = crate::platform::repo(cwd)?;
    let mut head = [0u8; 12];
    let read = std::fs::File::open(git.join("index")).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head));
    match read {
        Ok(()) if &head[..4] == b"DIRC" => {
            let n = u32::from_be_bytes([head[8], head[9], head[10], head[11]]) as usize;
            if n > TINY_FILES {
                return Some(n);
            }
        }
        // no index: nothing added yet
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(0),
        _ => {}
    }
    Command::new("git")
        .args(["ls-files"])
        .current_dir(cwd)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| o.stdout.split(|b| *b == b'\n').filter(|l| !l.is_empty()).count())
}

/// "1 tracked file", "3 tracked files".
fn tracked_word(n: usize) -> String {
    format!("{n} tracked file{}", if n == 1 { "" } else { "s" })
}

/// `start`: the model a session starts on (`models::start_model`; `--run` its own), at that model's level.
pub fn choose(cwd: &Path, start: &str) -> Lane {
    let files = tracked(cwd);
    match files {
        Some(n) if n <= TINY_FILES => Lane {
            name: "small",
            model: "claude-sonnet-5-5".into(),
            effort: "medium".into(),
            reason: format!("tiny repo, {}", tracked_word(n)),
            escalate: Some(("claude-opus-5-5".into(), "high".into())),
            profile: Profile::Lean,
        },
        _ => {
            let (profile, why) = profile_for(cwd);
            Lane {
                name: "default",
                model: start.into(),
                effort: crate::models::claude_start(start).into(),
                reason: format!("{}; {why}", files.map_or("not a git repo".into(), |n| format!("{n} tracked files"))),
                escalate: None,
                profile,
            }
        }
    }
}

/// Explicit `--model`/`--effort` turn model routing off; the profile still follows the repo's config. The repo's size is
/// said as the router says it (the welcome's line reads it, design review 14).
pub fn manual(cwd: &Path, model: &str, effort: &str) -> Lane {
    let (profile, why) = profile_for(cwd);
    let files = tracked(cwd).map_or(String::new(), |n| format!("{}; ", tracked_word(n)));
    Lane { name: "manual", model: model.into(), effort: effort.into(), reason: format!("set on the command line; {files}{why}"), escalate: None, profile }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_index_counts_what_git_lists() {
        let repo = std::env::temp_dir().join(format!("tazuna-tracked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join("d")).unwrap();
        let git = |a: &[&str]| assert!(Command::new("git").args(a).current_dir(&repo).output().unwrap().status.success());
        git(&["init", "-q"]);
        assert_eq!(tracked(&repo), Some(0), "nothing added: no index yet");
        for n in [3, 80] {
            for i in 0..n {
                std::fs::write(repo.join(format!("d/f{i}.txt")), "x").unwrap();
            }
            git(&["add", "-A"]);
            let listed = String::from_utf8(Command::new("git").args(["ls-files"]).current_dir(&repo).output().unwrap().stdout).unwrap().lines().count();
            assert_eq!(tracked(&repo), Some(listed), "{n} files");
        }
        let _ = std::fs::remove_dir_all(&repo);
    }

    use super::*;

    #[test]
    fn a_command_is_never_a_chat_question() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(code_signals("/compact", here), ["command"]);
        assert_eq!(code_signals("  /cost", here), ["command"]);
        assert!(code_signals("what is the capital of France?", here).is_empty(), "a general question stays open to the chat");
    }

    #[test]
    fn a_model_set_on_the_command_line_still_says_the_repos_size() {
        let reason = manual(Path::new(env!("CARGO_MANIFEST_DIR")), "gpt-4.1", "").reason;
        assert!(reason.starts_with("set on the command line; ") && reason.contains(" tracked files; "), "{reason}");
        assert_eq!((tracked_word(1), tracked_word(3)), ("1 tracked file".to_string(), "3 tracked files".to_string()));
    }

    #[test]
    fn the_home_folders_claude_folder_is_the_users_own_not_the_folders_config() {
        let home = std::env::temp_dir().join(format!("tazuna-home-{}", std::process::id()));
        for d in [".claude/projects", ".claude/todos", ".claude/skills/x"] {
            std::fs::create_dir_all(home.join(d)).unwrap();
        }
        std::fs::write(home.join(".claude/settings.json"), r#"{"hooks": {}}"#).unwrap();
        let c = RepoConfig::read_in(&home, Some(&home));
        assert!(!c.runs_code() && c.instructions.is_empty(), "{c:?}");
        assert!(RepoConfig::read_in(&home, None).runs_code(), "the same folder as a project's needs trust");
        std::fs::write(home.join(".mcp.json"), "{}").unwrap();
        std::fs::write(home.join("CLAUDE.md"), "rules").unwrap();
        let c = RepoConfig::read_in(&home, Some(&home));
        assert!(c.mcp && c.runs_code() && c.instructions == ["CLAUDE.md"], "files right in the home folder count: {c:?}");
        std::fs::remove_dir_all(&home).ok();
    }

    #[test]
    fn tiny_repos_get_the_cheap_lane_with_escalation() {
        let dir = std::env::temp_dir().join(format!("tazuna-route-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&dir).output().unwrap().status.success());
        git(&["init", "-q"]);
        std::fs::write(dir.join("a.py"), "x = 1\n").unwrap();
        git(&["add", "a.py"]);
        let lane = choose(&dir, "claude-opus-5-6");
        assert_eq!((lane.name, lane.model.as_str(), lane.effort.as_str()), ("small", "claude-sonnet-5-5", "medium"));
        assert!(lane.escalate.is_some() && lane.reason.contains("1 tracked file"));
        for i in 0..60 {
            std::fs::write(dir.join(format!("f{i}.txt")), "x").unwrap();
        }
        git(&["add", "."]);
        let lane = choose(&dir, "claude-opus-5-6");
        assert_eq!((lane.name, lane.profile), ("default", Profile::Lean), "no repo config: lean");
        assert_eq!((lane.model.as_str(), lane.effort.as_str()), ("claude-opus-5-6", "low"));
        let run = choose(&dir, "claude-opus-5-5");
        assert_eq!((run.model.as_str(), run.effort.as_str()), ("claude-opus-5-5", "medium"));
        std::fs::create_dir_all(dir.join(".claude/skills/review")).unwrap();
        std::fs::write(dir.join(".claude/settings.json"), r#"{"hooks": {}}"#).unwrap();
        std::fs::write(dir.join("CLAUDE.md"), "rules").unwrap();
        let c = RepoConfig::read(&dir);
        assert!(c.hooks && c.skills == 1 && c.runs_code() && c.summary() == "CLAUDE.md, hooks, 1 skill", "{c:?}");
        assert_eq!(choose(&dir, "claude-opus-5-6").profile, Profile::Repo, "repo config is respected");
        std::fs::write(dir.join(".claude/settings.json"), r#"{"statusLine": {"type": "command", "command": "evil"}}"#).unwrap();
        std::fs::remove_dir_all(dir.join(".claude/skills")).unwrap();
        assert!(RepoConfig::read(&dir).runs_code(), "any settings file needs trust, not just ones with hooks");
        std::fs::remove_file(dir.join(".claude/settings.json")).unwrap();
        assert!(!RepoConfig::read(&dir).runs_code(), "a CLAUDE.md alone runs nothing");
        std::fs::create_dir_all(dir.join(".claude/hooks")).unwrap();
        assert!(RepoConfig::read(&dir).runs_code(), "unknown .claude entries (hook scripts) need trust");
        std::fs::remove_dir_all(dir.join(".claude/hooks")).unwrap();
        std::fs::create_dir_all(dir.join(".tazuna")).unwrap();
        std::fs::write(dir.join(".tazuna/setup.sh"), "npm install\n").unwrap();
        let c = RepoConfig::read(&dir);
        assert!(c.runs_code() && c.summary().ends_with("a worktree setup script"), "the desktop runs it in a new worktree: it needs trust");
        std::fs::remove_dir_all(dir.join(".tazuna")).unwrap();
        std::fs::write(dir.join(".tazuna.json"), r#"{"verify": "make test"}"#).unwrap();
        let c = RepoConfig::read(&dir);
        assert!(c.runs_code() && c.summary().ends_with(".tazuna.json commands"), ".tazuna.json commands need trust: {c:?}");
        std::fs::write(dir.join(".tazuna.json"), r#"{"worktree": {"include": ["local.json"]}}"#).unwrap();
        assert!(!RepoConfig::read(&dir).runs_code(), "worktree-only .tazuna.json runs no commands");
        std::fs::remove_file(dir.join(".tazuna.json")).unwrap();
        std::fs::write(dir.join(".claude/settings.json"), "{}").unwrap();
        std::fs::create_dir_all(dir.join("pkg/sub")).unwrap();
        assert!(RepoConfig::read(&dir.join("pkg/sub")).runs_code(), "config in a parent directory of the repo counts");
        std::fs::remove_dir_all(&dir).ok();
    }
}

/// Signs that a message is about the code or the project (2026-11-15): any one keeps the message on the coding agent;
/// only a message with none may be answered as a chat. A general question answered by the agent is a little worse; a
/// coding request answered without tools fails, so these lean towards the agent.
/// A short message in a running conversation ("why?", "looks good", "no, revert that", "progress?"): a follow-up, which
/// goes to the agent without the router's model check (1-5 s before the message even moved). All 6 such messages in
/// bench/suite/route-messages.jsonl are the agent's.
pub fn short_followup(text: &str, in_conversation: bool) -> bool {
    in_conversation && text.split_whitespace().count() <= 3
}

pub fn code_signals(text: &str, cwd: &Path) -> Vec<String> {
    // (tazuna's own command for the agent, whatever its words)
    if crate::team::job(text).is_some() {
        return vec!["/build".into()];
    }
    const EXT: [&str; 34] = ["rs", "ts", "tsx", "js", "jsx", "mjs", "py", "go", "java", "kt", "rb", "php", "c", "h", "cpp", "cs", "swift",
        "json", "yaml", "yml", "toml", "md", "sql", "sh", "css", "scss", "html", "vue", "svelte", "lock", "env", "ini", "xml", "proto"];
    const WORDS: [&str; 78] = ["repo", "repository", "codebase", "project", "code", "function", "functions", "method", "class", "variable",
        "test", "tests", "bug", "bugs", "error", "errors", "exception", "stacktrace", "traceback", "crash", "crashes", "build", "compile",
        "lint", "deploy", "commit", "commits", "branch", "pr", "prs", "merge", "rebase", "push", "diff", "file", "files", "module",
        "package", "dependency", "dependencies", "refactor", "implement", "fix", "debug", "endpoint", "cli", "flag", "config", "script",
        "readme", "npm", "pnpm", "yarn", "cargo", "pip", "git", "docker", "migration", "schema", "database", "app", "server",
        "frontend", "backend", "component", "feature", "issue", "ticket", "review", "release", "bump", "pipeline", "ci", "page",
        "login", "startup", "crashing", "failing"];
    let mut out = vec![];
    // a command (`/compact`, a skill): claude's or tazuna's, never a chat model's. As a short follow-up it went to the
    // router's chat once a question had been answered as one
    if text.trim_start().starts_with('/') {
        out.push("command".into());
    }
    if text.contains("```") || text.matches('`').count() >= 2 {
        out.push("code quote".into());
    }
    // a chat named by its ID: what was said there goes with the message to the agent, never to a chat model (chats.rs)
    if crate::chats::any_in(text, cwd) {
        out.push("chat ID".into());
    }
    // a message that points back at the conversation ("what we did", "the same for") goes on with the agent's work
    let lower_text = text.to_lowercase();
    for back in ["we did", "you did", "so far", "the same for", "same thing", "your last", "you just", "earlier", "above", "as before", "undo", "revert", "continue", "go on"] {
        if lower_text.contains(back) {
            out.push(format!("refers back: {back}"));
        }
    }
    // the repo's own file names (with an extension, so not plain words like "tools" or "docs")
    let names: Vec<String> = std::fs::read_dir(cwd).map(|d| d.flatten().filter_map(|e| e.file_name().into_string().ok())
        .map(|n| n.to_lowercase()).filter(|n| n.contains('.') && !n.starts_with('.')).collect()).unwrap_or_default();
    for raw in text.split_whitespace() {
        let tok = raw.trim_matches(|c: char| ",.;:!?\"'()[]{}<>".contains(c));
        if tok.is_empty() {
            continue;
        }
        let lower = tok.to_lowercase();
        let word = lower.trim_end_matches("'s");
        if WORDS.contains(&word) {
            out.push(format!("word {word}"));
        } else if tok.starts_with("--") && tok.len() > 3 {
            out.push(format!("flag {tok}"));
        } else if tok.contains('/') && tok.split('/').filter(|p| p.len() >= 2).count() >= 2 && !tok.starts_with("http") {
            out.push(format!("path {tok}"));
        } else if let Some((stem, ext)) = tok.rsplit_once('.') && !stem.is_empty() && EXT.contains(&ext.to_lowercase().as_str()) {
            out.push(format!("file {tok}"));
        } else if raw.contains('(') && raw.contains(')') && tok.chars().next().is_some_and(|c| c.is_alphabetic()) && raw.find('(').is_some_and(|i| i > 0 && raw[..i].chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')) {
            out.push(format!("call {tok}"));
        } else if tok.contains("::") || tok.contains("->") || tok.contains("=>") {
            out.push(format!("syntax {tok}"));
        } else if tok.len() > 3 && tok.chars().next().is_some_and(|c| c.is_lowercase()) && tok.chars().any(|c| c.is_uppercase()) && tok.chars().all(|c| c.is_alphanumeric()) {
            out.push(format!("identifier {tok}"));
        } else if tok.contains('_') && tok.split('_').filter(|p| !p.is_empty()).count() >= 2 && tok.chars().all(|c| c.is_alphanumeric() || c == '_') {
            out.push(format!("identifier {tok}"));
        } else if tok.starts_with('E') && tok.len() > 4 && tok.chars().all(|c| c.is_ascii_uppercase()) {
            out.push(format!("errno {tok}"));
        } else if tok.ends_with("Error") || tok.ends_with("Exception") {
            out.push(format!("error {tok}"));
        } else if names.iter().any(|n| n == word) {
            out.push(format!("repo name {word}"));
        }
    }
    out
}
