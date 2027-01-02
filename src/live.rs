//! Drives a real `claude` process (stream-json in and out) with the cc-mid profile, and records every event.
//!
//! One process serves the whole conversation, so follow-ups keep the prompt cache warm. Stopping a run sends the
//! interrupt control request the official Agent SDK uses; if claude does not answer, the process is killed and the
//! next message resumes the session with `--resume`.

use crate::session::HISTORY;
use crate::{diag, pause, review, route::{Lane, Profile}, runlog::{self, Run}, verify};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{Receiver, Sender, channel},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// "Do not commit" until 0.1.116: asked to fix CI "in that PR", the own loop fixed the file and stopped without a commit
/// or a push (suite ops pilot, 2026-11-12).
const MID_PROMPT: &str = "You are a coding agent working in {cwd}. Today is {date}.
- Read the relevant code before editing. Use Grep/Glob to search.
- Fix root causes with the smallest change that follows the existing code style.
- Add or update tests when behavior changes. Run the relevant tests and fix failures before finishing.
- Never run destructive commands (rm -rf outside the working directory, git reset --hard, force push). Commit, push or open a pull request only when the request asks for it.
- Finish with a short summary of what changed and how you verified it.";

/// The own loop (0.0.90): code outside the repo implements and calls exported APIs; DeepSeek added a method to
/// prometheus's exported ExemplarStorage interface in 8 of 10 replayed plans, 4 of 9 with the first version of this line
/// (sigprobe.py, 2026-10-26). 0.0.99 narrows it to breaking changes: under "do not change exported APIs" gpt-6.1-sol added
/// nothing exported at all ("This keeps public APIs unchanged") and broke caddy-retry's upstream tests in 2 of 5 runs,
/// 8/8 and judge 7.75 against 5.30 with this text; DeepSeek on prometheus still left the interface alone.
const API_RULE: &str = "\n- Do not change or remove existing exported APIs (public functions, methods, interfaces and types other packages use), or add methods to exported interfaces, unless the task asks for it; adding a new exported function, or a method on a concrete type, is fine.";

/// Experiment (TAZUNA_API_SCOPE): the rule above held for code only the repo can reach too. On hugo the model quoted it in
/// 5 of 6 runs and worked around Go's internal/ template fork instead of changing it: a parallel interface, a dead field
/// kept, judge 3-4 on "heavier than needed" (2026-11-11). Same protection outside the repo, a free hand inside.
const API_SCOPE_RULE: &str = "\n- Do not change or remove exported APIs that code outside this repository can use (public functions, methods, interfaces and types of its importable packages; in Go, not those under internal/), or add methods to such interfaces, unless the task asks for it; adding a new exported function, or a method on a concrete type, is fine. Inside the repository, change signatures and their call sites when that is the simplest fix, and delete what your change leaves unused.";

/// A slash command and nothing else ("/clear", "/mcp off"): its first word is a command name, not a path ("/usr/bin").
pub fn is_command(text: &str) -> bool {
    text.trim_start().strip_prefix('/').and_then(|t| t.split_whitespace().next())
        .is_some_and(|w| !w.is_empty() && w.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == ':'))
        // (the agent's work, whatever it begins with)
        && crate::team::job(text).is_none()
}

/// The own loop (0.0.96): providers drop a model's earlier reasoning (DeepSeek through SubRouter's foxrouter and LingAI,
/// Chat and Messages alike: a code word planted in it was never recalled), so a design worked out once was worked out
/// again at every new finding (six times, 13-26K characters each, on one caddy run). A plan written in the reply stays.
const PLAN_RULE: &str = "\n- Your reasoning is not kept between steps. Once you have decided on a design or plan, write it in your reply in 2-4 lines before acting on it, and update it when it changes: that text is all you will see of your thinking later.";

/// The plan rule where the reasoning goes back and reaches the model (Mistral's API, engine.rs `reasoning_reaches_model`):
/// there "not kept" and "all you will see of your thinking" are false, and round ms (Mistral Small, 2026-12-02) wrote
/// ~2k characters of plan notes a run. The plan itself stays (the sites rule extends it).
const PLAN_RULE_KEPT: &str = "\n- Once you have decided on a design or plan, write it in your reply in 2-4 lines before acting on it, and update it when it changes.";

/// Experiment (TAZUNA_FIELDS_RULE, 2026-12-02, for an A/B), after the API rule: 7 of 9 DeepSeek runs on
/// caddy-unix-socket-close removed unexported fields (mapKey, count) that the hidden test reads (round cl); the rule above
/// protects only exported API. 37 tokens (a Qwen tokenizer), 178 characters.
const FIELDS_RULE: &str = " Keep existing types and their fields too, exported or not (tests may read them): add new ones beside them instead of reshaping or removing them, unless the fix needs the change.";

/// Experiment (TAZUNA_SITES_RULE, 2026-12-02, for an A/B), after the plan rule: implied cases and sibling sites went
/// missing in rounds cl and gl3: no tazuna run handled a return inside a nested {{template}} (hugo-template-return),
/// GLM's runs all missed parsing sites on caddy-quoted-braces (one run's sweep grep filtered the package out), rclone
/// runs fixed zip only though the request names squashfs. The plan rule asks for a design, not for the sites or cases.
/// 61 tokens (a Qwen tokenizer), 297 characters.
const SITES_RULE: &str = " Before your first edit, list in that plan every place in the package and its sibling packages that handles the same case (grep the whole repository, filtering no package out) and every case the request implies (nesting, each backend, command or format it names, error paths); then cover them all.";

/// Experiment (TAZUNA_KEEP_TESTS, 2026-12-08, for an A/B): DeepSeek runs changed what existing tests check to fit their
/// change, in 4 of 6 runs on k6-run-once and hugo-template-return (round fh: a default-options JSON test given the new
/// field, an issue's regression test rewritten to keep its old assertion); GPT-6.1 Sol did it on caddy-retry (2026-10-28).
const KEEP_TESTS_RULE: &str = "\n- Do not change what an existing test checks (its inputs, expected output or assertions) to make it pass, unless the request asks for that change in behavior: when one fails, fix your code.";

/// Experiment (TAZUNA_DESIGN_RULE, 2026-12-09, for an A/B): round fh lost to Freehand where tazuna took the first working
/// shortcut: fabricated `_index.md` paths and a reach into the page tree's internals on hugo-section-slug (Freehand walked
/// Parent links, as Hugo does), a CLI-only `--once` put into k6's public lib.Options. ROADMAP 2026-12-09: a test rule
/// treated the symptom.
const DESIGN_RULE: &str = "\n- Before your first edit, find how the code already handles the nearest similar case (a sibling feature, an existing helper, the parent or layer it uses) and build on that; name it in your plan. Avoid workarounds: fabricated inputs, reaching into internals, or widening public types for a local need.";

/// The own loop's API and plan rules, each with its experiment when switched on; off, the bytes are as before. `kept`: the
/// model's reasoning goes back and reaches it (`PLAN_RULE_KEPT`).
fn own_rules(api_scope: bool, fields: bool, sites: bool, kept: bool) -> String {
    let mut p = String::from(if api_scope { API_SCOPE_RULE } else { API_RULE });
    if fields {
        p.push_str(FIELDS_RULE);
    }
    p.push_str(if kept { PLAN_RULE_KEPT } else { PLAN_RULE });
    if sites {
        p.push_str(SITES_RULE);
    }
    p
}

/// repo-lean only: with Claude Code's own tools the short prompt read ~25% less code and ran the type check less than
/// Claude Code's own prompt did (company tickets, 2026-10-07), and the judge marked down guessed names.
const CHECK_RULES: &str = "\n- Before changing code, read the code you change, its callers, and the definition of every name you rely on (database columns, fields, functions, APIs). Never assume one exists.\n- Before finishing, run the repo's type check and the relevant tests.";

/// `--self-review`: appended to the system prompt, against ending early and against unchecked assumptions.
/// `--repo-tools core`: Claude Code's tools a coding task uses. Left out: scheduling (Cron*, ScheduleWakeup, RemoteTrigger),
/// messaging and sharing (SendMessage, SendToProject*, PushNotification, ShareOnboardingGuide, PublishPlugin), worktrees,
/// workflows, Monitor, DesignSync, ReportFindings, ListAgents. TaskStop and ToolSearch stay: background tasks and deferred
/// tools need them.
const REPO_CORE_TOOLS: &str = "Task,TaskStop,ToolSearch,AskUserQuestion,Bash,Read,Edit,Write,NotebookEdit,EnterPlanMode,ExitPlanMode,Skill,WebFetch,WebSearch";
/// `--boss-pick`: the stronger worker the lead may hand a hard change to.
const BOSS_STRONG: &str = "sonnet";

/// `--boss-pick`: the lead picks each worker call's effort, and for a hard change the stronger worker, instead of every
/// call running at one level. The levels come from what each worker's model takes (`models::claude_levels`).
fn boss_pick_rule(worker: &str, strong: &str) -> String {
    let levels = |m: &str| {
        let (all, default) = crate::models::claude_levels(m);
        format!("{m}: {} (default {default})", all.join(", "))
    };
    format!("Choose each worker call's effort with the Task tool's effort parameter; the levels each model takes: {}; {}. \
Use low for a lookup, a listing, a mechanical edit (a rename, a one-line change) or running a named check; medium for \
ordinary reading, edits and checks; high for logic that is easy to get wrong (parsing, concurrency, boundaries, a change \
across several files). Never xhigh or max for a worker. A change that is hard even at high (a subtle algorithm, a \
cross-module design, a fix that already failed once) goes to implementer-strong ({strong}) at medium or high instead.", levels(worker), levels(strong))
}

/// `--boss-escalate`: the stronger worker only redoes what the implementer got wrong. Boss runs whose implementer needed a
/// second attempt scored 5.83 against 7.04 on Haiku alone, 6.75 with Sonnet available (2026-11-03); the lead choosing
/// up front (`--boss-pick`) sent 17 of 21 first attempts to Sonnet, at twice the cost.
fn boss_escalate_rule(strong: &str) -> String {
    format!("A fourth subagent, implementer-strong, runs on a stronger model ({strong}) and costs several times as much. Never give it a first attempt: every change goes to the implementer first. Use implementer-strong only to redo a change the implementer got wrong (its checks still fail after its attempt, the tester reports failures it caused, or tazuna sends back failing tests), and give it your original instructions, what the implementer did, and the failure output.")
}

/// Boss mode's workers' effort when `--boss-effort` does not say (2026-11-02, six tasks x two runs, Opus medium leading:
/// Haiku at medium judge 6.79, $0.45 a run; high 6.58, $0.67; xhigh 6.55, $1.02; no boss 6.42, $0.70).
const BOSS_EFFORT: &str = "medium";

/// `--batch-calls`: fewer turns, each of which re-reads the whole conversation (a run's cost is about a third reading back
/// the cache, 2026-11-02). Measured on DeepSeek in the own loop only (TAZUNA_BATCH: rclone 39 against 77 turns, caddy-unix
/// 71 against 60).
const BATCH_RULE: &str = "Make independent tool calls together in one turn: read all the files you need at once, and run commands that do not depend on each other at once, instead of one call per turn. Only wait for a result when the next call depends on it.";
/// `--history`: one of the gaps to the human authors on company tickets (2026-11-03) was what they knew from earlier work
/// (why a sync has an echo guard, what a field's format is); the repository's history holds some of it. Only where there is
/// history to read. Under measurement.
const HISTORY_RULE: &str = "Before you change a file, read why it is the way it is: `git log -n 10 --format='%h %ad %s%n%b' -- <file>` (commit messages often carry the pull request's description) and `git blame -L <start>,<end> <file>` for the lines you change. Earlier decisions and their reasons are there; keep them unless the task says otherwise.";

/// `--test-scope`: package and repo-wide test runs took 37% of a no-boss run's time on tasks/ (5.0 of 13.6 minutes,
/// 2026-11-02), and tazuna runs the changed packages' tests itself when claude finishes (verify). Default since 0.1.40:
/// same judge, -17% cost, 40-58% faster (2026-11-03).
const CALLERS_RULE: &str = "Before you change a function, type or option, find every place that uses it and every code path that reaches it (other commands and entry points too), and make your change cover all of them.";

/// Experiment (TAZUNA_DIRECT_ANSWERS, 2026-11-14): on the general set (math, writing, guidance...) tazuna trailed Claude
/// Code by 0.3 and the model alone by 0.5, the judge citing remarks no other harness made ("not touching a repository"
/// above a recipe, "did not run code or change files" under a spreadsheet answer, a word-count footer on an essay).
const DIRECT_RULE: &str = "When a request is not about this repository's code, answer it directly: no remarks about files, tools, the repository or what you did or did not run, and keep to any length or form the request sets.";

/// Experiment (TAZUNA_ANSWER_RULES): how to answer a request that asks for no change.
const ANSWER_RULE: &str = "When the request asks for an answer, a review or a plan rather than a change, the rules about changing code do not apply. Base every claim on code you read, with file:line, and say what you did not check. In a review, look past the diff: callers, data and formats written before the change, error and retry paths, and what the change stops doing; call a blocker a blocker. In a plan, recommend the change that solves the reported problem with the least risk for this codebase, and weigh broader fixes as alternatives.";

/// Experiment (TAZUNA_PRECISE_ANSWERS, 2026-11-15): the held-out answer tasks, read after the own loop trailed OpenCode
/// there (5.93 against 6.80): its notes said "invents a story", "unsupported claims", "states jiter-internal behaviour as
/// fact with no caveat", "never identifies why the store is dirty". OpenCode's: "honest about limits", "nothing
/// invented". Same effort and reading; the own loop asserted more and traced less. Measured on Mistral (xhigh), 15 dev
/// answer tasks x 2 per arm: judge 7.67 to 7.60 (-0.07, CI -0.60 .. +0.33), precision 3.83 to 4.07, questions up
/// (6.9 to 7.6), plans down (plan-astro-18399 8.0 to 5.5); 10% cheaper, 15% less output. Stays off.
const PRECISE_ANSWER_RULE: &str = "When the request asks for an answer rather than a change: state as fact only what you read in the code or saw a command print, with file:line; call anything else (library internals, behaviour you did not run) unverified, or leave it out. For a cause, follow the chain to its start: say why each step happens, not only where. Keep to the length the request asks for.";

/// The chat profile's whole prompt: the model alone, as the general set's baselines ran it (plus the date).
const CHAT_PROMPT: &str = "You are a helpful assistant.";

/// The chat's hand-off (2026-11-21, on by default): a chat has no tools, so a question about live data or this computer
/// got a guess or "I cannot browse" (the user asked a chat for the weather and the crypto market). With this line the model
/// itself says that it needs to look something up (a word list cannot know every such question), and tazuna gives the
/// message to the agent (`hand_off`). Measured with bench/handoff.py on Opus 5.5, DeepSeek V4.1 Flash, GPT-6.2 Sol and
/// ERNIE: 266 of 268 live or machine questions handed off, 0 of 510 ordinary ones; ordinary answers unchanged on Opus,
/// DeepSeek and Sol, ERNIE's about 0.5 worse (accepted). An earlier wording ("reply with exactly [[agent]] and nothing
/// else") made every model's ordinary answers shorter (Sol judge 8.46 to 8.04): this one names the rule as an exception
/// and says that it changes nothing else. TAZUNA_CHAT_HANDOFF=0 leaves it out (benchmarks of the plain model).
const CHAT_HANDOFF: &str = "One exception to how you answer: if a good answer needs something you cannot know from your training alone \
(anything current or live: prices, weather, news, scores, schedules, recent releases or events; the content of a web page or URL; or \
anything about the user's own computer, files or accounts), your whole reply is [[agent]], and an agent that can look it up takes \
the question. A question whether you can see, check or reach such things (\"do you have access to my files?\", \"can you browse the \
web?\") counts too: the agent can, so that reply is [[agent]] as well. The exception changes nothing else: answer every other question just as you would without it, with the same length \
and detail.";

/// A chat reply that is a hand-off starts with this (trimmed); one that only mentions it later is an answer.
pub const HANDOFF: &str = "[[agent]]";

/// tazuna's line over an answer the agent gave in a chat's place.
pub const HANDOFF_NEEDS: &str = "answered by the agent: needed to look something up";
/// One the user sent there (`/agent`, the window's "send to agent") in a chat-profile session.
pub const HANDOFF_SENT: &str = "answered by the agent";
/// A question in a turn a chat handed over: allowed once or not, never "always" (that turn's process is gone after it).
pub const HANDOFF_ONCE: &str = "once only: the agent is answering a chat's question";
/// The scope of a destructive command (risky.rs): yes or no, never always (design review 13).
pub const RISKY_ONCE: &str = "once only: a destructive command";

/// Whether a chat may hand its message to the agent (TAZUNA_CHAT_HANDOFF=0: benchmarks of the plain model).
pub fn handoff_on() -> bool {
    std::env::var_os("TAZUNA_CHAT_HANDOFF").is_none_or(|v| v != "0")
}

/// The chat profile's system prompt (both paths, and the router's chat answers): the one line, on the own loop the model
/// and route tazuna sent it to (asked "what model are you?", DeepSeek V4.1 Flash on Mortera answered Claude, then GPT,
/// 2026-11-30), said as what was requested and not as a fact: the user asks to catch a provider that serves another model,
/// and a line naming the model as fact would make a substitute repeat it (0.1.241 did; the user, 2026-11-30). A model
/// cannot verify itself; the tokenizer and the response's shape can (bench/fingerprint.py). Then the date and the hand-off
/// line. `own`: the own loop's (model, url); None on the Claude path, whose CLI names the model itself.
pub fn chat_prompt(today: &str, own: Option<(&str, &str)>) -> String {
    let name = own.filter(|_| std::env::var_os("TAZUNA_NO_IDENTITY").is_none()).map_or(String::new(), |(model, url)| {
        let host = url.split("//").nth(1).unwrap_or(url).split('/').next().unwrap_or_default();
        format!(" tazuna sends this conversation to the model {model} through {host}; you cannot check which model really answers. Asked what model you are, say that it was sent to {model} through {host} and that you cannot verify that yourself.")
    });
    let mut p = format!("{CHAT_PROMPT}{name} Today is {today}.");
    if handoff_on() {
        p.push(' ');
        p.push_str(CHAT_HANDOFF);
    }
    p
}

/// A chat's reply that hands its message to the agent: `[[agent]]`, or an opening that says it cannot reach live data or
/// the web, which a model missing the hand-off line writes instead (2026-11-30: GPT-6.2 Sol on Mortera at xhigh opened a
/// crypto-market answer with "this session has no live market feed"; bench/handoff.py had 2 such misses in 268). Only the
/// first 300 characters count, and only a refusal's wording: an answer about real-time systems stays an answer.
pub fn hands_off(reply: &str) -> bool {
    let head: String = reply.trim_start().chars().take(300).collect::<String>().to_lowercase().replace('\u{2019}', "'");
    // or ending with it: GPT on Mortera narrated its plan first ("I'm going to review this…") and closed with the marker,
    // which left the chat stopped on "[[agent]]" (2026-11-30)
    if head.starts_with(HANDOFF) || reply.trim_end().ends_with(HANDOFF) {
        return true;
    }
    const NO: [&str; 9] = ["no ", "can't ", "cannot ", "can not ", "unable to ", "don't have ", "do not have ", "without ", "lack "];
    const LIVE: [&str; 12] = ["live market", "live data", "live feed", "live prices", "real-time data", "real-time access", "real-time prices",
        "realtime data", "browse the web", "browse the internet", "internet access", "access to the internet"];
    head.split(['.', '!', '?', ';', '\n']).any(|sentence| NO.iter().any(|n| sentence.contains(n)) && LIVE.iter().any(|l| sentence.contains(l)))
}

/// A chat's reply that opens by saying the question is past what it learned, or that it did not look it up, instead of
/// handing it over: marked as the hand-off it should have been, so that all that follows takes it for one. The user met it
/// as "4.0.0 came out after my training data, so I don't know its exact changes", where another harness would have looked
/// (2026-12-25). Tried on 3,155 recorded chat answers and the 1,123 ordinary ones of bench/handoff.py: two and none caught,
/// both questions to be looked up. Never for the agent's own answer, which may well open so before what it found. And one
/// that says it has no browser, shell or command here, which the agent has ("I no longer have browser or command access in
/// this chat", 2027-01-02): on 1,926 recorded chat answers and the 1,825 of the bench 28 caught, all asked for such a thing
/// and none of 1,198 ordinary ones.
pub fn missed_hand_off(reply: &str) -> Option<String> {
    let head: String = reply.trim_start().chars().take(400).collect::<String>().to_lowercase().replace('\u{2019}', "'");
    const UNKNOWN: [&str; 9] = ["don't know", "do not know", "didn't know", "haven't ", "have not ", "hadn't ", "not aware", "can't ", "cannot "];
    const PAST: [&str; 12] = ["after my training", "after my knowledge", "past my training", "past my knowledge", "beyond my training", "beyond my knowledge",
        "since my training", "my knowledge stops", "my knowledge ends", "my training stops", "my training ends", "my training data ends"];
    const NOT_LOOKED: [&str; 8] = ["i haven't looked it up", "i haven't looked that up", "i haven't looked this up", "i have not looked it up", "i can't look it up", "i can't look that up", "i can't look up", "i cannot look up"];
    // (what it lacks right after: "I have no strong preference, but a browser game…" is an answer)
    const LACKS: [&str; 14] = ["i no longer have ", "i don't have ", "i do not have ", "i have no ", "i currently have no ", "i still have no ", "i don't actually have ", "given this chat ",
        "this chat has no ", "this chat doesn't have ", "this session has no ", "this session currently has no ", "this session doesn't have ", "this conversation has no "];
    const TOOL: [&str; 17] = ["access to your", "browser", "command", "shell", "terminal", "file access", "file tool", "tools", "any tools", "a way to run", "any way to run",
        "a browser", "a shell", "a terminal", "any browser", "any shell", "any terminal"];
    const CANNOT_RUN: [&str; 7] = ["i can't run commands", "i cannot run commands", "i can't run any commands", "i can no longer run", "i can't execute commands", "i cannot execute commands", "i'm unable to run commands"];
    let lacks = |s: &str| LACKS.iter().filter_map(|l| s.split_once(l)).any(|(_, what)| TOOL.iter().any(|t| what.starts_with(t)));
    let says = |s: &str| [&NOT_LOOKED[..], &CANNOT_RUN].concat().iter().any(|p| s.contains(p)) || lacks(s) || (UNKNOWN.iter().any(|u| s.contains(u)) && PAST.iter().any(|p| s.contains(p)));
    (!hands_off(reply) && head.split(['.', '!', '?', ';', '\n']).any(says)).then(|| format!("{HANDOFF} {}", reply.trim_start()))
}

/// A chat message with the exchanges before it that its conversation does not hold (question, answer): a router chat
/// answer's follow-up (main.rs), and a chat's next message after the agent answered in its place (`start_run`).
pub fn with_earlier(text: &str, earlier: &[(String, String)]) -> String {
    let mut m: String = earlier.iter().map(|(q, a)| match a.as_str() {
        "" => format!("Earlier in this chat you were asked: {}\nYou were stopped before you answered.\n\n", q.chars().take(1500).collect::<String>()),
        a => format!("Earlier in this chat you were asked: {}\nYou answered: {}\n\n", q.chars().take(1500).collect::<String>(), a.chars().take(3000).collect::<String>()),
    }).collect();
    if !m.is_empty() {
        m.push_str("The new message: ");
    }
    m + text
}

/// The exchanges a switch carries to a model that cannot read the conversation's history (`switch`): the latest that fit
/// in about 40k characters as `with_earlier` cuts them, a message without an answer said so.
#[inline(never)]
pub fn carried(conv: &[(String, String)]) -> Vec<(String, String)> {
    let mut room = 40_000usize;
    let from = conv.iter().rposition(|(q, a)| {
        let n = q.chars().count().min(1500) + a.chars().count().min(3000);
        let over = n > room;
        room = room.saturating_sub(n);
        over
    }).map_or(0, |i| i + 1);
    conv[from..].iter().map(|(q, a)| (q.clone(), if a.is_empty() { "(no answer)".into() } else { a.clone() })).collect()
}

/// Experiment (TAZUNA_ANSWER_REVIEW, 2026-11-15): the self-review turn (`--self-review`) runs only after a change, so a plan
/// or a review (the weakest kinds: 3-7 against 8-9 for questions) never got one. This turn follows an answer that changed
/// nothing. Measured on Mistral's DeepSeek (5 dev plans): judge 7.10 to 7.40 (5 runs), acceptable 80% to 60%, billed
/// $0.21 to $0.93 a plan; effective cost $1.54 to $3.60 (docs/WORKING.md). Stays off.
const ANSWER_REVIEW: &str = "Before you finish, check your answer against the code: re-open the places you cite and confirm each claim, look for what you missed (callers, other code paths, data written before, error and retry cases, a simpler or safer fix), and correct anything wrong. Then give your final answer in full, as the reply to the original request, not as a list of changes to the earlier one.";

const COVER_ALL_RULE: &str = "Make your change, and its tests, cover every command, flag or API the task names, and each one's error cases, not only the main path: read the code behind each one before you change it.";

/// The desktop app's conversations (2026-12-24, `Live::window`): its answers draw a picture where it is named and a Mermaid
/// block as a diagram, and since 2026-12-31 play a sound there; without a word of it the agent said where the file was. About
/// 101 tokens a request, cached. With it Opus 5.6 low and DeepSeek V4.1 Flash drew in 20 of 20 answers a picture helps, and in none of 20 others (bench/drawings).
const WINDOW_RULE: &str = "Your answers show in a window that draws pictures and diagrams and plays sounds in place: write an image or sound file as ![what it is](path) on a line of its own, and a diagram as a ```mermaid block (flowchart, sequence, state, class, ER or Gantt). Use them only where seeing or hearing says more than reading.";

/// A conversation the phone or another computer began (phone/host.rs `core`) has no browser, since no window shows its page
/// (0.40.3): asked for "tazuna's browser", the agent knew of none and told the user to set up another one (2027-01-02).
/// About 70 tokens a request, cached, in those conversations alone.
const NO_PAGE_RULE: &str = "The user writes from their phone or another computer, where you have no browser. tazuna's own browser is in its desktop app on the computer you run on. If a task needs it (signing in, clicking, a page that fetch cannot read), say so and that they can open this conversation in that app and ask again there; do not set up another browser for it.";

/// Live sessions in the repo profile (2026-12-01): claude refused git and edits outside a worktree it had entered, and the
/// agent told the user to open a session in the other repository and paste a prompt there. ExitWorktree (keep) leaves the
/// isolation and keeps the worktree. About 40 tokens a request, cached.
const WORKTREE_RULE: &str = "If worktree isolation refuses work the task needs outside the worktree, offer to leave it with ExitWorktree (action \"keep\") and do so once the user agrees, instead of suggesting another session.";

const WRITE_TESTS_RULE: &str = "Add or update tests for the behavior you change, including its edge cases: tazuna's check only runs the tests, it does not write them.";

/// Opt-in since 2026-12-13 (TAZUNA_TEST_SCOPE_RULE): on the Go PRs it made the Claude path stop at partial fixes (a
/// second code path missed). Sonnet 5.5 low, two rounds: hidden tests 54.5 a round without it against 52.0 with it
/// (Claude Code 54.5), every hidden test passed in 53% of runs against 43% (Claude Code 61%), +22% time; Opus 5.5
/// medium: 64/72 against 61-62, same time, -5% cost; Haiku 5.5 low (2026-12-14): 56/72 against Claude Code's 54 the
/// same night (49 against 57 two days before, with it). Rewording it to drop only the hand-off to the final check
/// did not help (49/72): the narrow testing itself kept the model from the second path.
const TEST_SCOPE_RULE: &str = "While working, run only the tests that cover your change (in Go: `go test -run 'TestA|TestB' ./pkg/`), not whole packages or the whole repository: when you finish, tazuna runs the changed packages' tests and sends you any failure.";
/// Where verify does not cover the repo (JS workspaces since 0.1.120), no rule kept the agent's own checks narrow: on the
/// suite's Astro change tasks 74% of tazuna's time was its shell commands (a repo-wide `pnpm lint:ai` of 224 s, a biome
/// run of 213 s, full rebuilds, the whole unit suite, stashing the fix to rebuild and watch a test fail first), as with
/// Claude Code. With this rule (0.1.122): 27% less time on 5 dev change tasks and 35% on the 2 held-out ones, same
/// cost, hidden tests 16/21 against 17/21 (the miss on a task every harness fails a third of the time).
/// TAZUNA_WIDE_CHECKS turns it off (bench baselines).
const NARROW_CHECKS_RULE: &str = "Keep your checks narrow: run the test files that cover your change, and lint or type-check only the files you changed. Build only what those tests need. Do not run the whole test suite, a repository-wide lint or format check, or extra builds just to watch a test fail before your fix.";
/// Experiment (TAZUNA_QUICK_BUILD, 2026-11-14): with narrow checks, full builds were still 47% of tazuna's time on the
/// Astro change tasks (3.3 a run, 169 s): `pnpm build` there also runs `tsc -b` and astro-check, where the unit tests
/// need only the transpile (`build:ci`). OMP, whose shell could not start pnpm, called the transpile step directly and
/// took 59-107 s on three tasks tazuna took 212-385 s on, with the same hidden tests passing. Measured (5 dev change
/// tasks x 3, side by side): full builds 140 to 23 s a run, but quick builds took 44 s, turns +3, output +19%; time
/// 314 to 330 s (one run's 480 s of hanging repro scripts), cost +16%, hidden tests 12/15 both. Stays off.
const QUICK_BUILD_RULE: &str = "When a test needs compiled output, build with the package's quickest script that produces it (a transpile-only or CI build, if there is one) while you work; run the full build or type check once, at the end.";
const FINISH_RULES: &str = "Finish only when the task is fully done: every requirement and acceptance criterion in the request is met and checked. Do not stop to ask for confirmation or leave steps for the user. Before relying on a name you have not read (a database column, function, field, API), read where it is defined.";

/// `--explorer`: reading code is most of a run's cost (each turn re-reads everything read so far at the main model's
/// rate), so a cheaper subagent answers broad questions in short. Until 0.1.121 every lookup went to it ("Do not explore
/// the code yourself"): on Opus a two-file question waited 25 s on Haiku (52 s against stock Claude Code's 22 s). Now the
/// main model reads what it can find itself and sends only broad searches: 12 dev tasks of the suite took 36% less time
/// (24.5 to 15.8 min, level with Claude Code's 15.6) at 13% more cost (still 23% under Claude Code), judge 7.75 to 7.63.
/// Experiment (TAZUNA_EXPLORER_STRICT): 0.1.120's rule, for measuring where delegating every lookup pays off (hard tasks).
const EXPLORER_STRICT_RULE: &str = "Do not explore the code yourself: no Read, cat, sed, head, tail, grep, rg or find to look around. Send every question about the code to the explorer subagent (Task tool, subagent_type explorer); it reads and searches the repo and answers with file paths, line ranges and the lines that matter. Ask several questions in parallel when they are independent. Read a file yourself only right before you edit it, and only the part you edit.";
const EXPLORER_RULE: &str = "Read the code yourself when you know where to look (a file or two, or a function you can find with one grep). Send broader questions, such as where something is used across the repo or how a flow runs through many files, to the explorer subagent (Task tool, subagent_type explorer), several in parallel when they are independent; it answers with file paths, line ranges and the lines that matter.";

/// `--explorer MODEL@URL`: the same rule for the explore tool, a cheap model on tazuna's own loop (`tazuna explore-mcp`).
const EXPLORE_TOOL_RULE: &str = "Do not explore the code yourself: no Read, cat, sed, head, tail, grep, rg or find to look around. Send every question about the code to the explore tool (mcp__explore__explore); it searches and reads the repo and answers with file paths, line ranges and the lines that matter. Ask several questions in parallel when they are independent. Read a file yourself only right before you edit it, and only the part you edit.";

/// `--tester`: test and type-check output is long and stays in the main model's context for every later turn; a cheaper
/// subagent runs the checks and reports only what failed.
const TESTER_RULE: &str = "Do not run tests, type checks, builds or linters yourself. Ask the tester subagent (Task tool, subagent_type tester) to run them, naming the command or the files to check; it reports only the failures, with the lines that explain them. Run independent checks in parallel.";

/// `--boss`: the main model only directs. Reading, editing and running commands are blocked for it by a hook
/// (`tazuna boss-hook`); subagents on a cheaper model do that work.
const BOSS_RULE: &str = "You are the lead engineer. You do not touch the repository yourself: reading, searching, editing and running commands are blocked for you. Three subagents on a cheaper model do that work (Task tool):
- explorer: answers precise questions about the code with file paths, line numbers and the lines that matter.
- implementer: makes the code changes you specify. Give it exact instructions: files, functions, what to change and why, edge cases, tests to add or update.
- tester: runs the tests, type checks or builds you name and reports only the failures.
Work like this: ask the explorer until you understand the task and the code (independent questions in parallel); decide the change and hand it to the implementer with precise instructions (parallel implementers only for parts in different files); have the tester run the relevant checks; review the reports and delegate fixes until the task is done. Keep your own messages short.";

/// What tells the `earlier` tool's process what it offers (mcp.rs, recall.rs): set for the conversation that has it, taken
/// out of an inherited environment everywhere else.
const EARLIER_VARS: [&str; 3] = ["LEAN_RECALL", "LEAN_HERE", "LEAN_EARLIER"];

/// `tazuna boss-hook`: denies the main agent every tool but delegation (subagent calls carry an `agent_id`).
pub fn boss_hook() -> Result<()> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input)?;
    let v: Value = serde_json::from_str(&input).unwrap_or(Value::Null);
    if let Some(reason) = boss_denies(&v) {
        println!("{}", json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason}}));
    }
    Ok(())
}

fn boss_denies(v: &Value) -> Option<&'static str> {
    // the picked earlier conversation's `earlier` tool too (recap.rs): the lead has its summary already, and a Haiku worker
    // sent to read it relayed it at a subagent's cost (bench/earlier smoke, 2026-12-21)
    const LEAD: [&str; 9] = ["Agent", "Task", "TaskOutput", "TaskStop", "TodoWrite", "ToolSearch", "ScheduleWakeup", "ExitPlanMode", "earlier"];
    let tool = crate::session::own_name(v["tool_name"].as_str().unwrap_or_default());
    (v.get("agent_id").is_none() && !LEAD.contains(&tool))
        .then_some("You are the lead: delegate this. Ask the explorer to read or search, the implementer to edit, the tester to run checks.")
}

/// The workers' half of test scope: the boss's implementer spent most of its 10 minutes a run in package-wide tests
/// while the lead waited (and lost its cache), 2026-11-03.
const WORKER_TEST_SCOPE: &str = " Run only the tests that cover the change (in Go: `go test -run 'TestA|TestB' ./pkg/`), not whole packages or the whole repository: tazuna runs the changed packages' tests at the end.";

/// More than one commit to read: a fresh repository or a benchmark's one-commit copy has no history worth a rule.
fn has_history(cwd: &Path) -> bool {
    Command::new("git").args(["rev-list", "--count", "--max-count=2", "HEAD"]).current_dir(cwd).output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u32>().is_ok_and(|n| n > 1))
}

/// The `--agents` JSON for the subagents that are on (`implementer` only in `--boss`). `effort`: theirs, else they run
/// at the session's (Claude Code's rule for a subagent without one: a session at xhigh ran its Haiku workers at xhigh).
/// `scope`: the workers that run tests are told to run only those covering the change (test scope).
fn subagents(explorer: Option<&str>, tester: Option<&str>, implementer: Option<&str>, effort: Option<&str>, strong: Option<&str>, scope: bool) -> String {
    let mut agents = serde_json::Map::new();
    if let Some(model) = strong {
        agents.insert("implementer-strong".into(), json!({
            "description": "A stronger, dearer implementer: makes a code change the lead engineer specifies (a hard one, or one the implementer got wrong) and reports what it did.",
            "prompt": "You implement a hard change for a lead engineer. Read the code you change and its callers first. Follow the instructions; if one is wrong in a concrete detail, adapt minimally and say so. Run the checks it names. Report briefly: files changed, what you did, anything you could not do or are unsure about.",
            "tools": ["Read", "Grep", "Glob", "Bash", "Edit", "Write"],
            "model": model,
        }));
    }
    if let Some(model) = implementer {
        agents.insert("implementer".into(), json!({
            "description": "Makes code changes exactly as the lead engineer specifies and reports what it did.",
            "prompt": "You implement changes for a lead engineer. Follow the instructions exactly; read the code you change first. If an instruction is wrong in a concrete detail (a name, a path, a signature), adapt minimally and say so. Run any quick check it names. Report briefly: files changed, what you did, anything you could not do or are unsure about.",
            "tools": ["Read", "Grep", "Glob", "Bash", "Edit", "Write"],
            "model": model,
        }));
    }
    if let Some(model) = explorer {
        agents.insert("explorer".into(), json!({
            "description": "Finds and reads code to answer a precise question about the repo; returns file paths, line ranges and the facts that matter, not whole files.",
            "prompt": "You explore a codebase for another agent. Answer its question with file paths, line numbers and short quotes of the lines that matter: complete, but brief. Do not edit anything.",
            "tools": ["Read", "Grep", "Glob", "Bash"],
            "model": model,
        }));
    }
    if let Some(model) = tester {
        agents.insert("tester".into(), json!({
            "description": "Runs tests, type checks, builds or linters and reports only the failures.",
            "prompt": "You run checks for another agent: the tests, type checks, builds or linters it names, using the repo's own commands. Report the command you ran, the pass and fail counts, and for each failure the test or file, the line, and the few error lines that explain it. Never paste full output. Do not edit anything.",
            "tools": ["Bash", "Read", "Grep", "Glob"],
            "model": model,
        }));
    }
    if let Some(e) = effort {
        for a in agents.values_mut() {
            a["effort"] = json!(e);
        }
    }
    if scope {
        for (_, a) in agents.iter_mut().filter(|(name, _)| name.as_str() != "explorer") {
            a["prompt"] = json!(format!("{}{WORKER_TEST_SCOPE}", a["prompt"].as_str().unwrap_or_default()));
        }
    }
    serde_json::Value::Object(agents).to_string()
}

/// `--self-review`: sent once when claude first says it is done and the run changed files. `{diff}`: `diff_of`.
const REVIEW: &str = "Before you finish, review your own change:
1. Run `{diff}` and read all of it.
2. Go through every requirement and acceptance criterion in the task. For each, name the code that meets it, or fix the gap.
3. Revert changes the task did not ask for.
4. Check names and assumptions you have not read in the code (columns, functions, fields, APIs): read them now.
5. If you changed anything, run the relevant tests again.
Then finish with a short summary of what changed.";

/// For what goes back to a run that committed its work: the fix belongs in a commit too.
const COMMIT_TOO: &str = "\n\nYou committed your work: commit what you change now as well.";

/// The command that shows a run's change: after its own commits, against what they stand on (runlog.rs `Run::base`).
fn diff_of(base: Option<&str>) -> String {
    base.map_or("git diff".into(), |b| format!("git diff {}", &b[..b.len().min(12)]))
}

/// The most an image may hold: a provider takes 5 MB, counted as sent, in base64, which is a third more than the file. (The
/// file's own size was held against it: one of 4 to 5 MB was refused, and ended the run.)
const MAX_IMAGE: u64 = 5 * 1024 * 1024 / 4 * 3;

/// The most pixels an image may have, whatever its file's size: GPT-6.3 Astra at Mortera answered one of 25 million and sent
/// nothing but keep-alive pings for 31 and 35 million, with every try, so a run hung on one 3.6 MB picture (2026-12-31).
const MAX_PIXELS: u64 = 25_000_000;

/// Images a message names (a pasted or dragged-in path, `@shot.png`) go along as image blocks; plain text otherwise. With it
/// what the user should know: an image that did not go was left out without a word (review 42).
fn user_content(text: &str, cwd: &Path) -> (Value, Vec<String>) {
    let (mut images, mut notes) = (vec![], vec![]);
    for (word, path) in named_pictures(text, cwd) {
        let w = word.trim_start_matches('@');
        let ext = w.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
        let name = path.file_name().map_or(w.into(), |n| n.to_string_lossy()).into_owned();
        match std::fs::metadata(&path) {
            Ok(m) if m.is_file() => match image_to_send(&path, &ext, m.len()) {
                Ok((media, data)) => images.push(json!({"type": "image", "source": {"type": "base64", "media_type": media, "data": base64(&data)}})),
                Err(why) => notes.push(format!("{name} went as its path, not as an image: {why}")),
            },
            // a name in the text that is no file is just text, unless it was meant as one
            Err(_) if word.starts_with('@') || Path::new(w).is_absolute() => notes.push(format!("{name} isn't there: it went as its path, not as an image")),
            _ => {}
        }
    }
    if images.is_empty() {
        return (json!(text), notes);
    }
    images.push(json!({"type": "text", "text": text}));
    (Value::Array(images), notes)
}

/// The words of a message that name a picture, each once, and where it would be.
fn named_pictures(text: &str, cwd: &Path) -> Vec<(String, PathBuf)> {
    let mut all: Vec<(String, PathBuf)> = vec![];
    for word in words(text) {
        let w = word.trim_start_matches('@');
        let ext = w.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
        if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "heic" | "heif" | "tif" | "tiff" | "bmp") && !all.iter().any(|a| a.0.trim_start_matches('@') == w) {
            all.push((word.to_string(), if Path::new(w).is_absolute() { PathBuf::from(w) } else { cwd.join(w) }));
        }
    }
    all
}

/// Those there are, by the paths they were given.
fn pictures_in(text: &str, cwd: &Path) -> Vec<String> {
    named_pictures(text, cwd).into_iter().filter(|p| p.1.is_file()).map(|p| p.0.trim_start_matches('@').to_string()).collect()
}

/// An image file as it goes along: its media type and bytes. One too large (its file or its pixels), or in a format no
/// provider takes, is made to fit
/// by the Mac's own `sips` (2,000 pixels are more than a model looks at); elsewhere, or where that fails: why it can't go.
pub(crate) fn image_to_send(path: &Path, ext: &str, size: u64) -> Result<(&'static str, Vec<u8>), String> {
    let media = match ext {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    };
    let read = |p: &Path| std::fs::read(p).map_err(|e| format!("it can't be read ({e})"));
    let huge = image_size(path).filter(|&(w, h)| w as u64 * h as u64 > MAX_PIXELS);
    let fits = size <= MAX_IMAGE && huge.is_none();
    if let Some(media) = media && fits {
        return Ok((media, read(path)?));
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::env::temp_dir().join(format!("tazuna-fit-{}.jpg", new_uuid()));
        let fit = |smaller: &[&str]| {
            let done = std::process::Command::new("/usr/bin/sips").args(["-s", "format", "jpeg", "-s", "formatOptions", "85"]).args(smaller).arg(path).arg("--out").arg(&out).output();
            let ok = done.is_ok_and(|d| d.status.success()) && std::fs::metadata(&out).is_ok_and(|m| m.len() > 0 && m.len() <= MAX_IMAGE);
            let data = ok.then(|| std::fs::read(&out).ok()).flatten();
            let _ = std::fs::remove_file(&out);
            data
        };
        // (its size kept where that is enough: a HEIC photo that is only the wrong format)
        if let Some(data) = fits.then(|| fit(&[])).flatten().or_else(|| fit(&["-Z", "2000"])) {
            return Ok(("image/jpeg", data));
        }
    }
    Err(if let Some((w, h)) = huge {
        format!("it is {w}x{h} pixels, and {} million pixels are the most a provider takes", MAX_PIXELS / 1_000_000)
    } else if media.is_some() {
        format!("it is {:.1} MB, and {:.1} MB is the most a provider takes", size as f64 / 1e6, MAX_IMAGE as f64 / 1e6)
    } else {
        "only PNG, JPEG, GIF and WebP can".into()
    })
}

/// A PNG's or a JPEG's width and height.
pub(crate) fn image_size(path: &Path) -> Option<(u32, u32)> {
    png_size(path).or_else(|| webp_size(path)).or_else(|| jpeg_size(std::io::BufReader::new(std::fs::File::open(path).ok()?)))
}

/// A WebP's, from its first chunk: each of the three kinds writes it in its own way.
fn webp_size(path: &Path) -> Option<(u32, u32)> {
    let mut b = [0u8; 30];
    std::io::Read::read_exact(&mut std::fs::File::open(path).ok()?, &mut b).ok()?;
    if !b.starts_with(b"RIFF") || &b[8..12] != b"WEBP" { return None }
    let le = |i: usize, n: usize| (0..n).fold(0u32, |v, k| v | u32::from(b[i + k]) << (8 * k));
    match &b[12..16] {
        b"VP8X" => Some((le(24, 3) + 1, le(27, 3) + 1)),
        b"VP8 " if b[23..26] == [0x9d, 0x01, 0x2a] => Some((le(26, 2) & 0x3fff, le(28, 2) & 0x3fff)),
        b"VP8L" if b[20] == 0x2f => Some(((le(21, 4) & 0x3fff) + 1, (le(21, 4) >> 14 & 0x3fff) + 1)),
        _ => None,
    }
}

/// A JPEG's width and height: in its frame header, past the segments before it (a photo's EXIF, its colour profile).
fn jpeg_size(mut f: impl std::io::BufRead) -> Option<(u32, u32)> {
    let mut b = [0u8; 2];
    f.read_exact(&mut b).ok()?;
    if b != [0xff, 0xd8] {
        return None;
    }
    loop {
        let mut head = [0u8; 4];
        f.read_exact(&mut head).ok()?;
        let (kind, len) = (head[1], u16::from_be_bytes([head[2], head[3]]) as u64);
        if head[0] != 0xff || len < 2 {
            return None;
        }
        if matches!(kind, 0xc0..=0xcf) && !matches!(kind, 0xc4 | 0xc8 | 0xcc) {
            let mut frame = [0u8; 5];
            f.read_exact(&mut frame).ok()?;
            return Some((u16::from_be_bytes([frame[3], frame[4]]) as u32, u16::from_be_bytes([frame[1], frame[2]]) as u32));
        }
        std::io::copy(&mut std::io::Read::take(&mut f, len - 2), &mut std::io::sink()).ok()?;
    }
}

/// A PNG's width and height, from its first bytes.
pub fn png_size(path: &Path) -> Option<(u32, u32)> {
    let mut head = [0u8; 24];
    std::io::Read::read_exact(&mut std::fs::File::open(path).ok()?, &mut head).ok()?;
    let at = |i: usize| u32::from_be_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    (head.starts_with(b"\x89PNG\r\n\x1a\n") && &head[12..16] == b"IHDR").then(|| (at(16), at(20)))
}

/// A message's words for finding the files it names: a quoted path ("Screenshot 2026-11-16 at 10.00.png", as the
/// desktop app inserts one) or a terminal's escaped one (Screenshot\ 2026...png, as a drag into the terminal gives) is one
/// word, spaces and all.
fn words(text: &str) -> Vec<String> {
    let (mut out, mut cur, mut quote, mut chars) = (vec![], String::new(), None, text.chars().peekable());
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, '"' | '\'') if cur.is_empty() || cur == "@" => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            // an escaped space only: a Windows path's backslashes stay
            (None, '\\') if chars.peek().is_some_and(|n| n.is_whitespace()) => cur.extend(chars.next()),
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            (_, c) => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            out.push(if i <= c.len() { T[(n >> shift & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// claude's slash commands by folder, as its last init there listed them (in the data directory).
const CLAUDE_COMMANDS: &str = "claude-commands.json";

/// The commands kept for `cwd` in `file`, if any.
fn claude_commands(file: &std::path::Path, cwd: &str) -> Option<Vec<String>> {
    let all: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    serde_json::from_value(all.get(cwd)?.clone()).ok()
}

/// Keeps `cmds` for `cwd` in `file`, beside the other folders' lists; unchanged lists are not written again.
fn save_claude_commands(file: &std::path::Path, cwd: &str, cmds: &[String]) {
    let mut all: Value = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
    if all[cwd] == json!(cmds) {
        return;
    }
    all[cwd] = json!(cmds);
    let _ = std::fs::write(file, all.to_string());
}

/// What a question is called outside this process (a window's and a phone's answer names it): never the same twice. The own
/// loop's request ids start again at perm-1 in every engine, and an answer held back on its way would fit a later question.
pub fn question_id(req: &Value) -> &Value {
    if req["asked"].is_string() { &req["asked"] } else { &req["request_id"] }
}

/// What "always" covers: one exact command for shells (a later command can be anything), the whole tool otherwise.
fn always_key(req: &Value) -> String {
    let tool = req["request"]["tool_name"].as_str().unwrap_or_default();
    match always_scope(tool) {
        "this command" => format!("{tool}\u{0}{}", req["request"]["input"]["command"].as_str().unwrap_or_default()),
        _ => tool.to_string(),
    }
}

/// How far "always" reaches for a tool, as the question shows it.
fn always_scope(tool: &str) -> &'static str {
    if matches!(tool, "Bash" | "Monitor" | "mcp__lean__bash" | "PowerShell" | "bash") { "this command" } else { "this tool" }
}

/// claude's own tools and the own loop's that change nothing of the user's by themselves; what an agent of theirs does is
/// asked about on its own.
const QUIET: [&str; 39] = ["Read", "Glob", "Grep", "LS", "NotebookRead", "LSP", "WebFetch", "WebSearch", "Agent", "Task", "TaskCreate", "TaskGet", "TaskList", "TaskUpdate", "TaskOutput", "TaskStop", "TodoWrite", "TodoRead",
    "BashOutput", "KillShell", "KillBash", "Skill", "ToolSearch", "ListMcpResourcesTool", "ReadMcpResourceTool", "ReadMcpResourceDirTool", "EnterPlanMode", "StructuredOutput", "PushNotification",
    "read", "search", "list", "grep", "glob", "fetch", "agent", "earlier", crate::team::PLAN, crate::team::HELPER];

/// Why an automation's run (automations.rs) may not make this call, with nobody there to ask: None where it may. A question
/// to the user never; the rest in "all". Else no destructive command and nothing outside its folder, and in "read" no
/// edit, no command that is not known to only read (risky.rs `alone`), and of another server only what says that it reads.
/// A tool of claude's that is not known here is left out: it may reach further than the folder.
fn alone_refuses(may: &str, tool: &str, input: &Value, cwd: &std::path::Path, added: &[PathBuf], start: Option<&std::path::Path>) -> Option<String> {
    if matches!(tool, "AskUserQuestion" | "ExitPlanMode") {
        return Some("nobody is there to answer".into());
    }
    if may == "all" {
        return None;
    }
    if always_scope(tool) == "this command" {
        // (Monitor also listens, without a command)
        return input["command"].as_str().and_then(|c| crate::risky::alone(may, c, cwd, added, start).0);
    }
    let name = own_tool(tool);
    if let Some(paths) = edited(tool, input) {
        return paths.into_iter().find_map(|path| match crate::engine::edits_alone(cwd, added, path) {
            Some(crate::engine::Place::Temporary) => None,
            _ if may == "read" => Some("it may only read".into()),
            Some(crate::engine::Place::Project) => None,
            None => Some(format!("{path} is outside its folder")),
        });
    }
    if name == tool || tool.starts_with("mcp__lean__") || (name == "earlier" && tool == format!("mcp__{HISTORY}__earlier")) || crate::team::TOOLS.split(',').any(|t| t == tool) {
        return (!QUIET.contains(&name)).then(|| format!("{name} is not for a run with nobody there"));
    }
    if may != "read" {
        return None;
    }
    // "slack_read_thread", "getJiraIssue"; a database's query by what it asks
    let words = crate::risky::words(name);
    let has = |those: &[&str]| words.iter().any(|w| those.contains(&w.as_str()));
    let starts = |q: &str| q.split_whitespace().next().is_some_and(|w| ["select", "with", "insert", "update", "delete", "drop", "create", "alter", "truncate"].iter().any(|k| w.eq_ignore_ascii_case(k)));
    let asked = ["sql", "statement"].iter().find_map(|k| input[*k].as_str()).or_else(|| input["query"].as_str().filter(|q| has(&["sql", "execute", "statement"]) || has(&["query"]) && starts(q)));
    let changes = has(&["create", "update", "delete", "send", "write", "add", "edit", "post", "remove", "move", "set", "transition", "merge", "run", "execute", "exec", "archive", "call", "invoke", "trigger", "close", "reopen",
        "approve", "reject", "assign", "cancel", "start", "stop", "restart", "deploy", "publish", "upload", "upsert", "insert", "drop", "put", "patch", "apply", "submit", "share", "invite", "mark", "react", "reply", "comment",
        "schedule", "book", "pay", "save", "rename", "duplicate", "copy", "import", "install", "enable", "disable", "reset", "clear", "click", "type", "fill", "press", "navigate", "evaluate", "sync", "subscribe", "join", "leave"]);
    let reads = has(&["get", "list", "search", "read", "find", "fetch", "query", "view", "show", "describe", "lookup", "count", "check", "status"]);
    let ok = match asked {
        Some(q) => crate::risky::sql(q),
        None => reads && !changes,
    };
    (!ok).then(|| "it may only read, and this tool does not say that it does".into())
}

/// The files a call of one of the edit tools names, claude's and the own loop's; None for any other tool. Each field that
/// may hold one counts, whichever the tool reads: a call can carry a harmless one beside it. None given: "".
fn edited<'a>(tool: &str, input: &'a Value) -> Option<Vec<&'a str>> {
    let name = own_tool(tool);
    if !matches!(name, "write" | "edit" | "Write" | "Edit" | "MultiEdit" | "NotebookEdit") || (name != tool && !tool.starts_with("mcp__lean__")) {
        return None;
    }
    let paths: Vec<&str> = ["file_path", "notebook_path", "path"].iter().filter_map(|k| input[*k].as_str()).collect();
    Some(if paths.is_empty() { vec![""] } else { paths })
}

/// A tool's name without its server ("mcp__lean__edit": edit).
fn own_tool(tool: &str) -> &str {
    tool.strip_prefix("mcp__").and_then(|t| t.split_once("__")).map_or(tool, |(_, n)| n)
}

/// The run-log prompt of a run claude started on its own.
const BACKGROUND_PROMPT: &str = "(claude continued on its own after a background command finished)";

/// How long a recording that ends inside a reply may be silent and still count as at work (`Live::cut_there`): a command
/// claude waits for ends after 10 minutes at the latest.
const CUT_THERE: Duration = Duration::from_secs(660);

/// The first event of a model turn.
fn starts_turn(e: &Value) -> bool {
    (e["type"] == "stream_event" && e["event"]["type"] == "message_start") || e["type"] == "assistant"
}

/// The cap on paid API spend (the own loop) in live sessions, in dollars per 24 hours: ~/.config/tazuna/spend-cap, "off"
/// for none, $1 when the file is missing or unreadable. Free models spend nothing against it.
pub fn spend_cap() -> Option<f64> {
    let text = crate::platform::home().and_then(|h| std::fs::read_to_string(h.join(".config/tazuna/spend-cap")).ok());
    match text.as_deref().map(str::trim) {
        Some("off") => None,
        Some(t) => Some(t.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(1.0)),
        None => Some(1.0),
    }
}

/// The auto-compact threshold, a percent (Settings: Auto-compact): ~/.config/tazuna/claude-autocompact (its name from when
/// only Claude read it, kept so a saved value stays), None (the default) when missing or not a whole number from 1 to 100.
/// Claude Code reads it as CLAUDE_AUTOCOMPACT_PCT_OVERRIDE, a percent of its auto-compact window (`autocompact_env`); the
/// own loop as its share of the model's window, 90 by default (engine.rs `compact_at`, 2026-11-27).
pub fn autocompact() -> Option<u8> {
    autocompact_in(&std::fs::read_to_string(autocompact_file()?).ok()?)
}

/// Where the auto-compact setting is kept (the app-server's `autocompact` op writes it).
pub fn autocompact_file() -> Option<PathBuf> {
    crate::platform::home().map(|h| h.join(".config/tazuna/claude-autocompact"))
}

/// The setting's text as a percent: a whole number from 1 to 100, anything else Claude's default.
fn autocompact_in(text: &str) -> Option<u8> {
    text.trim().parse().ok().filter(|p| (1..=100).contains(p))
}

/// Where the router's switch is kept (Settings: "Answer general questions as a chat"; the app-server's `route` op writes
/// it): "off", missing for on.
pub fn route_file() -> Option<PathBuf> {
    crate::platform::home().map(|h| h.join(".config/tazuna/route"))
}

/// Whether general questions inside a project may go to a chat: on until switched off in Settings. Read at each message by
/// the app's cores, so a change reaches every open conversation, and as a terminal session starts (its /route is that
/// session's alone).
pub fn route_on() -> bool {
    route_file().and_then(|f| std::fs::read_to_string(f).ok()).is_none_or(|t| t.trim() != "off")
}

/// Where the switch for keeping a paused conversation's cache warm is kept (Settings: "Keep Claude's cache warm", /keep-warm,
/// the app-server's `keep_warm` op): "off", missing for on.
pub fn keep_warm_file() -> Option<PathBuf> {
    crate::platform::home().map(|h| h.join(".config/tazuna/keep-warm"))
}

/// Whether a paused Claude conversation's cache is kept warm (`Live::keep_warm`): on until switched off, for the open
/// conversations too. TAZUNA_KEEP_WARM (0 or 1) goes before it.
pub fn keeps_warm() -> bool {
    keeps_warm_in(std::env::var("TAZUNA_KEEP_WARM").ok().as_deref(), keep_warm_file().and_then(|f| std::fs::read_to_string(f).ok()).as_deref())
}

fn keeps_warm_in(env: Option<&str>, file: Option<&str>) -> bool {
    !matches!(env.or(file).map(str::trim), Some("0" | "off"))
}

/// The total in claude's `get_session_cost` ("Estimated cost:        $0.0418"): the first amount in dollars.
fn cost_said(text: &str) -> Option<f64> {
    let n: String = text.split_once('$')?.1.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',')).filter(|c| *c != ',').collect();
    n.trim_end_matches('.').parse().ok()
}

/// Whether one of claude's settings `files` has a hook for the end of a subagent. A side question ends with it too (2.1.357).
fn hears_subagents(files: &[PathBuf]) -> bool {
    files.iter().any(|f| std::fs::read_to_string(f).is_ok_and(|t| t.contains("\"SubagentStop\"")))
}

/// Where the reasoning-as-text setting is kept (Settings: "Send earlier reasoning back as text"; the app-server's
/// `reasoning_as_text` op writes it): "off" or "on", missing for auto (engine.rs `AsText`).
pub fn reasoning_as_text_file() -> Option<PathBuf> {
    crate::platform::home().map(|h| h.join(".config/tazuna/reasoning-as-text"))
}

/// The reasoning-as-text setting: Some(false) off, Some(true) on everywhere, None auto (the default: on where the route
/// strips the reasoning fields). TAZUNA_REASONING_AS_TEXT forces it (0 off, any other value on; benchmarks).
pub fn reasoning_as_text() -> Option<bool> {
    let file = reasoning_as_text_file().and_then(|f| std::fs::read_to_string(f).ok());
    reasoning_as_text_in(std::env::var("TAZUNA_REASONING_AS_TEXT").ok().as_deref(), file.as_deref())
}

fn reasoning_as_text_in(env: Option<&str>, file: Option<&str>) -> Option<bool> {
    match (env.map(str::trim), file.map(str::trim)) {
        (Some(v), _) => Some(v != "0"),
        (None, Some("off")) => Some(false),
        (None, Some("on")) => Some(true),
        _ => None,
    }
}

/// Claude Code's auto-compact window by default on its 1M models since 2.1.334, a smaller model's own window capping it
/// (code.claude.com/docs/en/model-config, "Default auto-compact thresholds").
const AUTOCOMPACT_WINDOW: &str = "400000";

/// CLAUDE_AUTOCOMPACT_PCT_OVERRIDE for a claude process: the setting where there is one, read as each claude starts (a
/// change reaches a running conversation with its next claude start: a model or mode change, a resume, not at once).
/// The percentage alone makes claude's default window 1M again, so 50% summarized later than no setting at all (2.1.354:
/// after 400k, against 367k); its default window goes with it, but where the user chose one (`window_chosen`).
/// Without a setting, what claude inherits stays (the user's own variable wins, as the cache TTL's beside it); a headless
/// task or a boss run never takes it (benchmarks keep Claude's default, as the spend cap leaves headless runs alone).
fn autocompact_env(cmd: &mut Command, pct: Option<u8>, task: bool, window_chosen: impl FnOnce() -> bool) {
    if let Some(p) = pct.filter(|_| !task) {
        cmd.env("CLAUDE_AUTOCOMPACT_PCT_OVERRIDE", p.to_string());
        if !window_chosen() {
            cmd.env("CLAUDE_CODE_AUTO_COMPACT_WINDOW", AUTOCOMPACT_WINDOW);
        }
    }
}

/// The user set claude's auto-compact window: the variable, or a settings file claude reads in `cwd` (its /autocompact
/// command saves it per model there), which the variable would override.
fn window_chosen(model: &str, cwd: &std::path::Path) -> bool {
    let user = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(|| crate::platform::home().map(|h| h.join(".claude")));
    let project = cwd.join(".claude");
    std::env::var_os("CLAUDE_CODE_AUTO_COMPACT_WINDOW").is_some()
        || user.map(|d| d.join("settings.json")).into_iter().chain([project.join("settings.json"), project.join("settings.local.json")])
            .any(|f| std::fs::read_to_string(f).is_ok_and(|t| window_in(&t, model)))
}

/// A settings file's text sets the auto-compact window for `model`: its entry in `modelSettings` (under the model's name
/// without a date or "[1m]"), else `autoCompactWindow` for every model; "auto" is claude's default.
fn window_in(text: &str, model: &str) -> bool {
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    let entry = v["modelSettings"].as_object().and_then(|m| m.iter().find(|(k, _)| {
        model.strip_prefix(k.as_str()).is_some_and(|r| r.is_empty() || r.starts_with('[') || r.strip_prefix('-').is_some_and(|d| d.len() >= 8 && d.as_bytes()[..8].iter().all(u8::is_ascii_digit)))
    })).map(|(_, e)| &e["autoCompactWindow"]).filter(|w| !w.is_null());
    entry.unwrap_or(&v["autoCompactWindow"]).is_number()
}

/// Paid spend in the run log since `since` (seconds): the own loop's runs, whose log entry says claude_version null, but
/// those on a plan's key (`plan`: their cost is a reference price, the plan pays; the user, 2026-11-25).
pub fn paid_since(log: &Path, since: u64) -> f64 {
    runlog::rows_since(log, since).filter(|r| r.meta.own && !r.meta.plan).filter_map(|r| Some(r.cost_usd? - r.plan_cost_usd.unwrap_or(0.0))).sum()
}

/// A message the user sent, as a point /rewind can go back to.
#[derive(Clone)]
pub struct Checkpoint {
    /// The id tazuna gave the message (claude keeps it): what `rewind_files` takes.
    pub uuid: String,
    pub text: String,
    /// The last reply before the message: a conversation rewind resumes there (None: before the first message).
    pub before: Option<String>,
    /// The exchanges that went in front of it (the first message after a switch): a retry sends them again.
    pub carry: Vec<(String, String)>,
    /// Its images were read and sent (a typed message's; never tazuna's own text): a retry sends it the same way.
    pub attach: bool,
    /// The switches to a model that could not take the history before it (`switches`): one from before the last is not in
    /// the history of the session now.
    pub epoch: u64,
    /// The earlier conversation's summary that went in front of it (recap.rs): a retry or an edit sends it again.
    pub recap: Option<crate::recap::Recap>,
    /// The chats it names by their IDs that went with it (chats.rs): the conversation holds them from there on.
    pub chats: Vec<crate::chats::Chat>,
    /// Sent into a session that already had a history: `before` None then means a reply this window does not know (a
    /// reopened conversation), not the start of the conversation.
    pub continued: bool,
    /// From before this process opened the conversation (`reopened`): not sent from here.
    pub reopened: bool,
    /// Such a one's place among the typed messages, and among those with the same words: "go on" is said more than once.
    pub place: Option<(usize, usize)>,
}

/// A typed message of a conversation opened again, as its recordings have it.
struct Heard {
    text: String,
    /// The id claude keeps it by (what `rewind_files` takes), as claude said it back.
    uuid: String,
    /// Claude's reply before it, where the session it goes on in has that reply.
    before: Option<String>,
    images: bool,
    recap: Option<crate::recap::Recap>,
    chats: Vec<crate::chats::Chat>,
}

/// What a conversation opened again says of its typed messages (`heard_before`), until they are the points it can go back to
/// (`reopened`).
#[derive(Default)]
struct Reopening {
    heard: Vec<Heard>,
    /// The session claude's last reply was in, and that reply.
    session: Option<String>,
    reply: Option<String>,
    /// The next session holds what came before it (an edit, a retry: a fork). Any other new one starts without it (a switch).
    forks: bool,
    /// The message whose summaries come next: the one just sent, or one that waited and goes now.
    now: usize,
}

impl Reopening {
    fn take(&mut self, e: &Value) {
        let text = e["text"].as_str().unwrap_or_default();
        match e["type"].as_str().unwrap_or_default() {
            "harness_user" => {
                self.now = self.heard.len();
                self.heard.push(Heard { text: text.into(), uuid: String::new(), before: self.reply.clone(), images: e["images"] == true, recap: None, chats: vec![] });
            }
            "harness_held_start" => self.now = self.heard.iter().rposition(|h| h.text == text).unwrap_or(self.now),
            // taken back before it went
            "harness_unqueued" => {
                if let Some(i) = self.heard.iter().rposition(|h| h.text == text) {
                    self.heard.remove(i);
                }
            }
            "harness_earlier" => {
                if let Some(h) = self.heard.get_mut(self.now).filter(|_| e["handed"] != true) {
                    let r = crate::recap::Recap::of(e);
                    if r.chats.is_empty() { h.recap = Some(r) } else { h.chats = r.chats }
                }
            }
            "harness_notice" if text.starts_with("── rewound conversation") || text.starts_with("── rewound files and conversation") => {
                if let Some(i) = e["q"].as_str().and_then(|q| self.heard.iter().rposition(|h| h.text == q)) {
                    self.reply = self.heard[i].before.clone();
                    self.heard.truncate(i);
                }
                self.forks = true;
            }
            "harness_retry" => self.forks = true,
            "user" if e["isReplay"] == true => {
                let words = match &e["message"]["content"] {
                    Value::String(s) => s.clone(),
                    parts => parts.as_array().into_iter().flatten().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
                };
                let sent = |h: &&mut Heard| h.uuid.is_empty() && words.trim_end().ends_with(h.text.trim_end());
                if let (Some(h), Some(id)) = (self.heard.iter_mut().find(sent), e["uuid"].as_str()) {
                    h.uuid = id.into();
                }
            }
            "assistant" if e["parent_tool_use_id"].is_null() => {
                let (Some(id), Some(reply)) = (e["session_id"].as_str(), e["uuid"].as_str()) else { return };
                if self.session.as_deref() != Some(id) {
                    if self.session.is_some() && !self.forks {
                        self.heard.iter_mut().for_each(|h| (h.before, h.chats) = (None, vec![]));
                    }
                    (self.session, self.forks) = (Some(id.into()), false);
                }
                self.reply = Some(reply.into());
            }
            // a summary of a summary: a chat it was given goes again when it is named again
            "system" if e["subtype"] == "compact_boundary" => self.heard.iter_mut().for_each(|h| h.chats.clear()),
            _ => {}
        }
    }
}

/// Where the next process resumes after a retry or an edit (`back_before`, then `resume_before`).
#[derive(Debug, PartialEq)]
enum Back {
    /// A fresh session: back before the conversation's first message, or before a switch's.
    Fresh,
    /// At this reply (claude) or before this message (the own loop), in a fork.
    At(String),
    /// The session as it is, the failed try still in it: its last reply is unknown, and all of it beats none of it.
    Whole,
}

/// A random version-4 UUID (claude takes the message ids it is given, and they must be UUIDs).
pub(crate) fn new_uuid() -> String {
    let mut b = crate::platform::random::<16>();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// The wall clock in Unix ms, for the events whose time must outlive the Mac's sleep and a replay (a subagent's start and end).
fn wall_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// A background task claude runs (a shell command, a Monitor, a subagent), for the ctrl-b view.
#[derive(Clone)]
pub struct BgTask {
    pub id: String,
    /// claude's task_type: local_bash, local_agent, monitor, ...
    pub kind: String,
    pub description: String,
    /// running, completed, failed, killed, ...
    pub status: String,
    pub started: Instant,
    pub ended: Option<Instant>,
    /// The end of the output (at most 8 KiB) the last `get_task_output` returned.
    pub output: String,
    /// A background subagent's type ("explorer") and its progress as claude reports it: tokens, tool calls, what it is
    /// doing now ("Running Show Ledger tick workflow").
    pub agent: String,
    pub tokens: u64,
    pub tools: u64,
    pub doing: String,
    /// A subagent's calls (the first, then each SendMessage that continued it) and the prompt of each: its messages come
    /// under the call's id (`Session::sub_events`).
    pub calls: Vec<(String, String)>,
}

enum Msg {
    Line(String),
    /// stderr closed: the process is exiting.
    Exited(String),
    /// A verification finished.
    Verified(verify::Outcome),
    /// The independent reviewer finished.
    Reviewed(review::Review),
    /// The page in the window's work panel (browse.rs): a question to the user, one taken back, an answer to the agent. Never
    /// read from the agent's output, so nothing it writes can pose as one.
    Page(Value),
}

/// `Live::elsewhere`: nothing new, a reply on its way in another process, or so many messages that ended there.
pub enum Elsewhere {
    Nothing,
    AtWork,
    Turns(usize),
}

pub struct Live {
    pub model: String,
    pub effort: String,
    cwd: PathBuf,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    /// Messages carry the process generation, so output from a killed process is ignored.
    tx: Sender<(u64, Msg)>,
    rx: Receiver<(u64, Msg)>,
    session_id: Option<String>,
    /// From claude's init event: its built-in prompt changes between versions, which moves token counts.
    claude_version: Option<String>,
    /// From claude's init too: on the Claude plan, and who is paid when not (models::claude_payer), for the run log.
    claude_bill: (bool, Option<&'static str>),
    /// When this window started: a tazuna binary newer than this is a rebuild the window does not run yet.
    opened: std::time::SystemTime,
    generation: u64,
    /// When an interrupt was requested and its run has not ended yet.
    interrupting: Option<Instant>,
    /// The agent process is tazuna's own engine, not claude.
    own_engine: bool,
    /// When the window's Stop was clicked (Unix ms), taken by the next interrupt: its record says how long the click took
    /// to get here (`lag_ms`). A stop of 8.7 s (2026-12-12) left no trace of where the time went.
    pub clicked_w: Option<u64>,
    /// claude takes `cancel_queued` on an interrupt (its init's `interrupt_cancel_queued_v1`): the user's stop can give back
    /// the messages queued behind the run (`stop`). Older ones run them after the stop, as before.
    cancel_queued: bool,
    /// The prompt of the run in front when the user's stop went out with `cancel_queued`, until that stop has ended a run:
    /// one that ended on its own just then leaves the next one to be stopped instead (`poll`).
    stop_wait: Option<String>,
    interrupts_sent: u64,
    /// The front run's row on disk while it runs (`note_open`), for the lists after a crash.
    open_run: crate::runlog::OpenRun,
    /// How much of the run log this conversation knows (`elsewhere`): its length when it was last read here.
    log_seen: u64,
    /// The recording this conversation was read from, where that ends inside a reply: with another process still on the
    /// conversation, the reply is on its way there. ponytail: for tazunas before 0.18.0, which put no mark in `open/` for the
    /// replies claude starts by itself; goes once nobody runs those next to a newer one.
    pub cut_there: Option<PathBuf>,
    /// tazuna is closing (`leave`), and whether a run was at work then: its engine gets a moment to save its history.
    left: Option<bool>,
    /// How many messages behind the run it left unsent.
    pub unsent: usize,
    /// The last message of the conversation as it was opened, claude's reply before it, and whether images went with it
    /// (`retry`).
    last_heard: Option<(String, Option<String>, bool)>,
    /// A conversation being opened again.
    reopening: Reopening,
    /// The message it waited on with nothing of an answer yet (`leave`).
    pub unanswered: Option<String>,
    rec: File,
    /// Whether the last line did not reach the disk whole (`keep`); None: none ever failed.
    rec_cut: Option<bool>,
    pub rec_path: PathBuf,
    t0: Instant,
    /// Runs in flight, oldest first (one per message; claude answers them in order).
    runs: VecDeque<Run>,
    /// claude reports cost cumulatively per process; this is the last total seen.
    proc_cost: f64,
    /// The process was ended for another one (`respawn`: another effort, folder, MCP setting, a /build in a running chat),
    /// which counts its cost from $0: its first result says so (`tazuna_anew`), for the totals (session.rs).
    counts_anew: bool,
    /// Runs whose cost the own loop still asks SubRouter's account for (engine.rs `cost_settled`): its name for each, the
    /// run's id in the log once it is there, and the `generation` of the process that asks (None: a router's chat answer's own).
    settling: Vec<(String, Option<String>, Option<u64>)>,
    runs_log: PathBuf,
    /// "live" or "headless", recorded in the run log.
    pub mode: &'static str,
    /// Prompt cache lifetime for claude (`--cache-ttl`); None picks with `ttl()`.
    pub cache_ttl: Option<String>,
    /// Put a repo map in front of the session's first message (`--repo-map`); `mapped` once it went out.
    pub repo_map: bool,
    mapped: bool,
    /// Model of the explorer subagent (`--explorer sonnet`), repo profile only.
    pub explorer: Option<String>,
    /// `--explorer MODEL@URL`: (url, key env, model) of the explore tool's provider, instead of a subagent.
    pub explorer_provider: Option<(String, String, String)>,
    /// Where the explore tool writes the cost of each answer.
    explorer_costs: PathBuf,
    /// Model of the tester subagent (`--tester haiku`), repo profile only.
    pub tester: Option<String>,
    /// `--boss MODEL`: the main model only directs; explorer, implementer and tester subagents on MODEL do the work.
    pub boss: Option<String>,
    /// `--boss-effort LEVEL`: the boss's workers at LEVEL; unset, at BOSS_EFFORT (medium).
    pub boss_effort: Option<String>,
    /// `--boss-pick`: the lead picks each worker call's effort and, for a hard change, the stronger worker.
    pub boss_pick: bool,
    /// `--boss-escalate`: a stronger worker (Sonnet) that only redoes what the implementer got wrong. Under measurement.
    pub boss_escalate: bool,
    /// `--advisor MODEL`: Claude Code's advisor tool; the main model can ask MODEL for advice when it is stuck.
    pub advisor: Option<String>,
    pub verify: verify::Mode,
    /// Whether the project's own checks may run by themselves (trust.rs `checks`). False until the caller knows.
    pub checks_ok: bool,
    /// They may not, and these would have run or will (verify.rs `would`): shown with the way to allow them.
    pub checks_held: Option<String>,
    /// Passed to the tool server: shrink bash output above this many chars (0: off).
    pub bash_cap: usize,
    /// Type/compile errors after each edit (on by default, `--no-diagnostics`): the hook's state directory once started.
    pub diagnostics: bool,
    /// Finish rules in the prompt plus one self-review turn per run (`--self-review`).
    pub self_review: bool,
    /// The repo profile with Claude Code's coding tools only (`--repo-tools core`).
    pub repo_tools_core: bool,
    /// `--batch-calls`: claude is told to make independent tool calls in the same turn. Under measurement.
    pub batch_calls: bool,
    /// Claude told to run only the tests covering its change while it works (verify runs the rest); `--no-test-scope`: off.
    pub test_scope: bool,
    /// `--lessons`: the repo's review lessons (`tazuna lessons`, from tazuna's data folder) go into the instructions, marked
    /// as notes. Under measurement.
    pub lessons: bool,
    /// `--history`: claude is told to read the git history of the files it changes. Under measurement.
    pub history: bool,
    /// `--rtk`: claude's Bash commands go through rtk (`rtk hook claude`), which shortens their output. Under measurement.
    pub rtk: bool,
    /// Permission mode as claude names it: bypassPermissions (tazuna's "full"), default ("ask"), acceptEdits ("edits"),
    /// plan; and tazuna's own "auto": claude runs as acceptEdits and tazuna answers its questions itself, except for the
    /// destructive commands (risky.rs), which ask (`auto_allows`). Every mode but full routes claude's permission
    /// questions to tazuna (`--permission-prompt-tool stdio`); the own loop takes "auto" by name (engine.rs `permit`).
    pub permission_mode: String,
    /// Review mode (tazuna's "review"): acceptEdits underneath, and a reviewer model answers the agent's command requests
    /// in the user's place (main.rs review_pending); a command it allows runs in the sandbox (sandbox.rs).
    pub reviewer: bool,
    /// Questions waiting for the user's answer: claude's `can_use_tool` control requests. The UI shows the front one
    /// from here, so what is shown and what an answer applies to cannot drift apart.
    pub pending: VecDeque<Value>,
    /// Where claude's lean bash is: it keeps its folder between calls (mcp.rs), so a `cd ..` in one call and an rm in the
    /// next is read from there (risky.rs `scan`). None: somewhere tazuna cannot tell. A new process starts in `cwd`.
    shell_dir: Option<PathBuf>,
    /// Events produced outside `poll` (an interrupt answering questions, a dead process dropping them), handed out by
    /// the next `poll` so the screen hears about them.
    outbox: Vec<(f64, Value)>,
    /// What the user allowed for the rest of the session ("always"): `always_key` of each answer.
    allowed: std::collections::HashSet<String>,
    /// A side chat whose conversation runs in auto or full (the window says so in `fork`): it stays in plan, edits refused,
    /// but runs its commands as auto does, asking only before a destructive one (`auto_allows`). In plan alone it asked
    /// before every command, "over and over" (the user, 2026-12-05).
    pub side_trust: bool,
    /// An automation's run (automations.rs): nobody is there, so every question is answered here, by what the user let it do
    /// (`alone_may`: read, copy, folder or all), and what it could not do is kept for them (`left_out`).
    pub alone: Option<String>,
    /// What its instructions say of that ("" where it goes on with a conversation).
    pub alone_note: String,
    /// The conversation shows in the desktop app (`tazuna app-server`), whose answers draw pictures and diagrams: the agent is
    /// told so (`WINDOW_RULE`), or it names a file and leaves you to open it. Never in the terminal, nor in a benchmark's run.
    pub window: bool,
    /// The window has a page of the web in its work panel, the agent's too (browse.rs), and this conversation's side of it.
    pub page: bool,
    /// It was begun from the user's phone or another computer: no page here, and the agent is told so (`NO_PAGE_RULE`).
    pub from_afar: bool,
    /// Whether the process that runs was given a listener for recordings (hear.rs; `hears` when it was started).
    ears: bool,
    /// Whether it was given one that looks at pictures (see.rs; `looks` when it was started).
    eyes: bool,
    /// Whether it was given a model that makes pictures (make.rs; `makes` when it was started).
    maker: bool,
    /** and for what there was a model then: one picked since is told to the agent with the next message */ kinds: Vec<crate::make::Job>,
    /// This process's recording has a line in the run log, so its conversation finds it when it is opened again.
    in_log: bool,
    desk: std::sync::Arc<crate::browse::Desk>,
    pub left_out: Vec<String>,
    requests_sent: u64,
    /// The cache of this conversation being kept warm (`keep_warm`): the request that is out, since when (Unix ms), and what
    /// storing the conversation again would cost.
    warming: Option<(String, u64, Option<f64>)>,
    /// Not again in this process: the cache was gone all the same, or what it cost cannot be read.
    warm_off: bool,
    /// When it was last looked at whether to: the settings' files are not read ten times a second.
    warm_looked: Option<Instant>,
    /// Commands claude started that have not finished: claude wakes up again for background ones, so the session is
    /// not idle until they are done. Each with the subagent that started it, if one did: nobody wakes up for a shell
    /// that outlives its subagent, so it stops counting when the subagent ends (a search a subagent left running held a
    /// headless run 25 minutes after its final check passed, 2026-10-31).
    tasks: std::collections::HashMap<String, Option<String>>,
    /// Every background task of this session, oldest first: the ctrl-b view.
    pub bg: Vec<BgTask>,
    /// The messages the user sent in this process's conversation, oldest first: what /rewind offers.
    pub checkpoints: Vec<Checkpoint>,
    /// How many typed messages were there when this process opened the conversation: what it sends itself comes after them.
    pub before_here: usize,
    /// The tree at the last run's start and the type check baseline taken there (`start_run`).
    types_last: Option<(crate::runlog::Before, crate::runlog::SharedBaseline)>,
    /// The checks at work, for a stop to end.
    checks: verify::Checks,
    /// The uuid of claude's latest top-level reply.
    last_assistant: Option<String>,
    /// A conversation rewind waiting for the file rewind's answer: where to resume.
    pending_resume: Option<Back>,
    /// The next spawn resumes the session at this message, in a fork: claude's reply (`--resume-session-at`), or the own
    /// loop's typed message it goes back to before (`--resume-before`).
    resume_at: Option<String>,
    /// The next spawn continues `session_id` in a fork (a side chat: the original stays as it was).
    pub fork_next: bool,
    /// When the last of `tasks` finished.
    tasks_done: Option<Instant>,
    /// Independent reviewer: model and effort (`--review-model`, `--review-effort`).
    pub review_model: Option<(String, String)>,
    /// The reviewer's key when it runs on a provider's API (`--review-key-env`), read at start; the variable is out of the
    /// environment by then, so no process tazuna starts inherits it.
    pub review_key: Option<String>,
    /// Own loop instead of claude (`--provider`): base URL and the environment variable with the key.
    pub provider: Option<(String, String)>,
    /// The own loop's price ("in,cached,out" USD per M) for a route picked with /model (`--price` sets the whole process's).
    pub price: Option<String>,
    /// The effort the session last ran at on Claude, once it switched away (`switch`).
    pub claude_effort: Option<String>,
    /// The effort in use is where tazuna starts this Claude model (`models::claude_start`), nobody picked it: a switch to
    /// another of Claude's models goes to that one's own start. A picked level goes along (main.rs `picker_effort`).
    pub effort_unpicked: bool,
    /// The user's last message and whether the reviewer has seen it: wake-up runs get no review of their own.
    task: String,
    task_reviewed: bool,
    diag_dir: Option<PathBuf>,
    /// The pause at 99% of the plan (pause.rs): the conversation's folder its hook reads, what is full now (a test's own), the
    /// pause as it was last told, when it was looked at, and up to which window's end the user said to go on.
    pause_dir: Option<PathBuf>,
    plan_full: fn() -> Option<pause::Full>,
    paused: Option<pause::Full>,
    pause_looked: Option<Instant>,
    go_on_until: u64,
    /// Add the repo's CLAUDE.md / AGENTS.md to the system prompt (lean profile; the repo profile lets Claude Code load them).
    pub project_instructions: bool,
    /// The repo's nested instruction files, listed on a thread as the session opens: the first message started the agent
    /// and waited for `git ls-files` (24-32 ms at 100,000 files, 2026-12-16). ponytail: one added to git before that
    /// message is listed from its next start
    instruction_files: Option<std::thread::JoinHandle<Vec<String>>>,
    pub profile: Profile,
    /// The profile before the last `/profile` or `/chat` switch: where `/chat` goes back to.
    pub prev_profile: Option<Profile>,
    /// A plain chat's process (the window's chats outside a project) that goes on with a conversation an agent had: that
    /// agent's for as long as it is open (continuity.rs `as_it_ran`).
    pub was_chat: bool,
    /// A turn a chat handed to the agent runs (`hand_off`): the session's profile, conversation and last reply, back after it.
    handoff: Option<(Profile, Option<String>, Option<String>)>,
    /// A chat's exchanges, oldest first (question, answer: the chat's own, or the agent's in its place; `heard`), and how many
    /// of them its own conversation holds. The agent's answers after that go with the chat's next message (`start_run`); the
    /// router's next chat answer has the last (`handed`); a message handed to the agent carries the last few (`earlier`).
    said: Vec<(String, String)>,
    told: usize,
    /// This conversation's exchanges, oldest first (a message, its final answer or empty), in every profile (`track`); what
    /// a model that cannot read its history gets as text (`switch`).
    conv: Vec<(String, String)>,
    /// The exchanges the next new session's first message carries (`switch`, `start_run`).
    carry: Vec<(String, String)>,
    /// An earlier conversation's summary the next typed message takes in front of it (recap.rs: the window's `@` and
    /// "Continue from…", the terminal's `c` in /resume); once sent, kept for its notice (`recap_note`).
    pub recap: Option<crate::recap::Recap>,
    recap_sent: Vec<crate::recap::Recap>,
    /// The summaries the chat's conversation holds (those that went with its messages, by their cards: `heard`), until a new
    /// conversation or a rewind to before their message: a message handed to the agent, whose conversation is its own, takes
    /// them in front (`handed_text`).
    recap_kept: Vec<crate::recap::Recap>,
    /// TAZUNA_EARLIER_TOOL (recap.rs): the picked conversation's summary with the `earlier` tool (the default), alone
    /// (`off`), or a brief and the tool (`pointer`).
    pub lookup: crate::recap::Lookup,
    /// The setting "Look up earlier conversations" (recall.rs) as this conversation began: a change holds from the next one,
    /// so the tools its cached prompt starts with stay as they are.
    pub recall: bool,
    /// The picked conversation the agent is started with the `earlier` tool for (LEAN_EARLIER): set when a conversation's
    /// first message takes it, kept for the conversation (a respawn keeps the tool), cleared by `restart`.
    earlier_tool: Option<String>,
    /// The session this one continues (a switch to a model that could not take its history, a retry, an edit from an
    /// earlier message): the run log's `continues`, by which the conversation lists show the two as one (main.rs sessions_of).
    continues: Option<String>,
    /// Every earlier session this conversation continues from, oldest first: the view's `earlier_sessions`, so the window
    /// knows the conversation by any of its ids (its session id is null after a switch until the new one starts).
    earlier: Vec<String>,
    /// Switches to a model that could not take the history (a checkpoint's `epoch`).
    switches: u64,
    /// `--data any` or `/data any`: providers off the trusted list may see the code (the model picker allows them).
    pub data_any: bool,
    /// Also load the user's personal ~/.claude settings (repo profile).
    pub user_settings: bool,
    /// `--connectors`: the user's MCP servers and claude.ai connectors without the rest of ~/.claude (repo profile).
    pub connectors: bool,
    /// Per-session MCP config file (e.g. from ACP `session/new` `mcpServers`), private 0600, deleted on Drop.
    pub extra_mcp: Option<PathBuf>,
    /// Claude Code's Artifact tool (claude.ai artifacts: read, open), switched on by the CLI's own CLAUDE_CODE_ARTIFACT once
    /// the conversation holds an artifact link: its tools cost ~13.5k tokens a request, and print mode leaves them out, so
    /// a linked doc was out of reach and the docs connector refused it ("this kind of conversation cannot reach it",
    /// the user, 2026-11-23; their interactive Claude Code read the same link).
    artifacts: bool,
    /// (bytes included, source files) for the run log.
    instructions_used: (usize, Vec<String>),
    verifying: bool,
    /// Messages typed while tests or a handed-over turn run, and hand-offs waiting for the agent (Some: what it is sent, the
    /// line over its answer): sent in order once it is free (`send_held`).
    held: VecDeque<(String, bool, Option<(String, &'static str)>)>,
    /// claude's last result event and the last run-log line (headless mode reports them).
    pub last_result: Option<Value>,
    pub last_log: Option<Value>,
    /// The work tree as the last run's end read it (runlog `snapshot`), for the files panel: it read it again a moment
    /// later, 105 ms of `git status` at 100,000 files (2026-12-16)
    pub tree_at_end: Option<(Instant, std::collections::BTreeMap<String, String>)>,
    /// Every run logged this session (headless sums them: claude may continue on its own after the first).
    pub logs: Vec<Value>,
    /// Router decision: lane name and why.
    lane: (String, String),
    /// Id of the last run written to the run log (what `/good` and `/bad` label).
    pub last_run: Option<String>,
    /// Model and effort for fix rounds after failed verification, and whether the session already switched.
    escalate: Option<(String, String)>,
    escalated: bool,
    /// Folders the conversation may work in besides `cwd` (`/add-dir`, the desktop's Add folder…; `add_dir`): claude's
    /// `--add-dir`, the own loop's TAZUNA_ADD_DIRS (its permission checks count them as the project), the review sandbox's
    /// writable roots. Recorded (`harness_dirs`), so a resumed conversation keeps them (`heard_before`).
    pub add_dirs: Vec<PathBuf>,
    /// `/build` (team.rs): whether this conversation has helpers and the plan, and since its first message (`first`: claude
    /// has the tools in its first prompt; `auto`: the rule in the instructions too). Recorded (`harness_team`), so that a
    /// resumed conversation keeps its prompt.
    led: Option<Led>,
    /// Who they are now: made when first needed, again after a change of the model.
    team: Option<crate::team::Team>,
    plan: crate::team::Plan,
    crew: std::sync::Arc<crate::team::Crew>,
    /// Where its own loop says what the message at work has cost, for the others of a `/build` (team.rs `Crew::spends`).
    pub spent_file: Option<PathBuf>,
    /// What its helpers cost, for `--run`'s last line.
    pub helped: f64,
    /// This conversation is itself a helper's, by its id: in no list, its questions the lead's.
    helper: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Led {
    first: bool,
    auto: bool,
}

impl Live {
    pub fn new(model: &str, effort: &str) -> Result<Self> {
        Self::at(model, effort, "")
    }

    /// A session rooted in `cwd` (e.g. an ACP session) without changing the process working directory.
    pub fn in_cwd(cwd: PathBuf, model: &str, effort: &str) -> Result<Self> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let end = format!("-acp-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
        Self::at_in(cwd, model, effort, &end)
    }

    #[cfg(test)]
    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    /// A helper's conversation (team.rs) on `who`.
    pub fn helper(who: &crate::team::Who, id: &str) -> Result<Self> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let mut l = Self::at(&who.model, &who.effort, &format!("-{id}-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)))?;
        l.helper = Some(id.to_string());
        (l.provider, l.price) = who.route.clone().map_or((None, None), |(u, k, p)| (Some((u, k)), Some(p).filter(|p| !p.is_empty())));
        // (its calls follow each other: a longer life costs more to store and is never used)
        (l.profile, l.verify, l.recall, l.cache_ttl) = (Profile::Repo, verify::Mode::Off, false, Some("5m".into()));
        Ok(l)
    }

    /// `end`: the end of its recording's name, for one of several conversations of this process.
    fn at(model: &str, effort: &str, end: &str) -> Result<Self> {
        Self::at_in(std::env::current_dir()?, model, effort, end)
    }

    fn at_in(cwd: PathBuf, model: &str, effort: &str, end: &str) -> Result<Self> {
        let data = data_dir()?;
        let sessions = data.join("sessions");
        std::fs::create_dir_all(&sessions)?;
        let dir = cwd.file_name().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        // the pid keeps sessions started in the same second in same-named directories apart
        let rec_path = sessions.join(format!("{stamp}-{dir}-{}{end}.jsonl", std::process::id()));
        let mut rec = File::create(&rec_path).with_context(|| format!("creating {}", rec_path.display()))?;
        // same header as recordings/record.py, so a live session replays like any recording
        writeln!(rec, "{}", json!({"t": 0, "prompt": "", "effort": effort, "model": model, "cwd": cwd}))?;
        let (tx, rx) = channel();
        let listing = {
            let cwd = cwd.clone();
            std::thread::spawn(move || instruction_files(&cwd, &["*CLAUDE.md", "*AGENTS.md"]))
        };
        Ok(Live {
            model: model.into(),
            effort: effort.into(),
            cwd,
            child: None,
            stdin: None,
            tx,
            rx,
            session_id: None,
            claude_version: None,
            claude_bill: (true, None),
            opened: std::time::SystemTime::now(),
            generation: 0,
            interrupting: None,
            own_engine: false,
            clicked_w: None,
            cancel_queued: false,
            stop_wait: None,
            interrupts_sent: 0,
            open_run: Default::default(),
            log_seen: std::fs::metadata(data.join("runs.jsonl")).map_or(0, |m| m.len()),
            cut_there: None,
            left: None,
            unsent: 0,
            unanswered: None,
            last_heard: None,
            reopening: Reopening::default(),
            rec,
            rec_cut: None,
            rec_path,
            t0: Instant::now(),
            runs: VecDeque::new(),
            proc_cost: 0.0,
            counts_anew: false,
            settling: vec![],
            runs_log: data.join("runs.jsonl"),
            mode: "live",
            cache_ttl: None,
            repo_map: false,
            mapped: false,
            explorer: None,
            explorer_provider: None,
            explorer_costs: std::env::temp_dir().join(format!("tazuna-explorer-{}-{:x}.costs", std::process::id(),
                SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0))),
            tester: None,
            boss: None,
            boss_effort: None,
            boss_pick: false,
            boss_escalate: false,
            advisor: None,
            verify: verify::Mode::Auto,
            checks_ok: false,
            checks_held: None,
            bash_cap: crate::mcp::DEFAULT_BASH_CAP,
            diagnostics: false,
            self_review: false,
            repo_tools_core: false,
            rtk: false,
            batch_calls: false,
            test_scope: true,
            lessons: false,
            history: false,
            review_model: None,
            review_key: None,
            provider: None,
            price: None,
            claude_effort: None,
            effort_unpicked: false,
            task: String::new(),
            task_reviewed: false,
            tasks: Default::default(),
            bg: Vec::new(),
            checkpoints: Vec::new(),
            before_here: 0,
            types_last: None,
            checks: verify::Checks::stoppable(),
            last_assistant: None,
            pending_resume: None,
            resume_at: None,
            fork_next: false,
            permission_mode: "bypassPermissions".into(),
            pending: VecDeque::new(),
            shell_dir: None,
            reviewer: false,
            outbox: Vec::new(),
            allowed: Default::default(),
            side_trust: false,
            alone: None,
            alone_note: String::new(),
            window: false,
            page: false,
            from_afar: false,
            ears: false,
            eyes: false,
            maker: false,
            kinds: vec![],
            in_log: false,
            desk: Default::default(),
            left_out: vec![],
            requests_sent: 0,
            warming: None,
            warm_off: false,
            warm_looked: None,
            tasks_done: None,
            diag_dir: None,
            pause_dir: None,
            plan_full: if cfg!(test) { || None } else { pause::full },
            paused: None,
            pause_looked: None,
            go_on_until: 0,
            project_instructions: true,
            instruction_files: Some(listing),
            profile: Profile::Lean,
            prev_profile: None,
            was_chat: false,
            handoff: None,
            said: Vec::new(),
            told: 0,
            conv: Vec::new(),
            carry: Vec::new(),
            recap: None,
            recap_sent: vec![],
            recap_kept: vec![],
            lookup: crate::recap::Lookup::from_env(),
            recall: crate::recall::enabled(),
            earlier_tool: None,
            continues: None,
            earlier: Vec::new(),
            switches: 0,
            data_any: false,
            user_settings: false,
            connectors: false,
            extra_mcp: None,
            artifacts: std::env::var_os("CLAUDE_CODE_ARTIFACT").is_some(),
            instructions_used: (0, Vec::new()),
            verifying: false,
            held: VecDeque::new(),
            last_result: None,
            last_log: None,
            tree_at_end: None,
            logs: Vec::new(),
            lane: ("manual".into(), String::new()),
            last_run: None,
            escalate: None,
            escalated: false,
            add_dirs: Vec::new(),
            led: None,
            team: None,
            plan: Default::default(),
            crew: Default::default(),
            spent_file: None,
            helped: 0.0,
            helper: None,
        })
    }

    /// Nobody opens this conversation again: a headless run's, a helper's.
    fn quiet(&self) -> bool {
        self.mode == "headless" || self.helper.is_some()
    }

    pub fn elapsed_ms(&self) -> f64 {
        self.t0.elapsed().as_secs_f64() * 1000.0
    }

    /// The claude session this conversation is (None before claude's first reply, and on the own loop's engine). While a
    /// turn a chat handed over runs, the session's own one: that turn's conversation is thrown away after it, so neither the
    /// run log (`tazuna -c`, the conversation lists) nor the window may take it for the session's.
    pub fn session_id(&self) -> Option<&str> {
        self.handoff.as_ref().map_or(self.session_id.as_deref(), |h| h.1.as_deref())
    }

    /// The conversation this is, before its first message too: the session it resumed (a routed chat's `continues`).
    pub fn conversation_id(&self) -> Option<&str> {
        self.session_id().or(self.continues.as_deref())
    }

    /// The permission mode in tazuna's words, as the window's pill and the terminal's line have it.
    pub fn mode_shown(&self) -> &str {
        if self.reviewer { "review" } else { crate::session::mode_name(&self.permission_mode) }
    }

    /// Continue an earlier claude session (`--continue`, `--resume`): the first message resumes it instead of starting fresh.
    pub fn resume(&mut self, session_id: &str) {
        if Self::is_chat_session(session_id) {
            self.continue_from(session_id.to_string());
        } else {
            self.session_id = Some(session_id.to_string());
        }
    }

    pub fn is_chat_session(id: &str) -> bool {
        id.starts_with("chat-index-")
    }

    /// Sends a message, starting (or resuming) the claude process if needed. Returns the event to show. Image paths in
    /// it stay text: only `send_typed` attaches files.
    pub fn send(&mut self, text: &str) -> Result<(f64, Value)> {
        self.send_message(text, false)
    }

    /// A message the user typed: image files it names are read and sent as images. Never for text that came from
    /// claude, a command or a reviewer, which could name any file on the machine and bypass the permission mode.
    pub fn send_typed(&mut self, text: &str) -> Result<(f64, Value)> {
        // one of the user's commands (behave.rs): the own loop gets its text, claude its plugin's name for it
        if text.starts_with('/') {
            let mine = if self.claude_commands() { crate::behave::for_claude(text) } else { crate::behave::expand(&self.cwd, self.behave_scope(), text) };
            if let Some(t) = mine {
                return self.send_message(&t, true);
            }
        }
        self.send_message(text, true)
    }

    /// `/agent TEXT` and the window's "send to agent": the agent, in a chat-profile session too, where it is the lean agent
    /// in this folder for one turn (`hand_off`; until 2026-11-21 such a message went to the chat).
    #[inline(never)]
    pub fn send_agent(&mut self, text: &str) -> Result<(f64, Value)> {
        if self.profile != Profile::Chat {
            return self.send_typed(text);
        }
        // shown at once; the agent takes it now or once it is free (`hand_off`)
        self.within_cap()?;
        let e = self.record(json!({"type": "harness_user", "text": text}));
        // the chats it names itself, but those that go with it anyway
        let named = self.named(text, |h| self.recap_kept.iter().rev().flat_map(|r| &r.chats).find(|c| c.handle == h).map(|c| c.messages));
        let mut sent = self.handed_text(text);
        if let Some(r) = named {
            sent = crate::recap::with_recap(&r, &sent);
            let n = self.record({ let mut e = r.card(); e["handed"] = json!(true); e });
            self.outbox.push(n);
        }
        self.hand_off(text, &sent, HANDOFF_SENT)?;
        Ok(e)
    }

    /// A chat's message for the agent (the chat replied `[[agent]]`, or the user sent it there): one turn of this folder's
    /// lean agent, whatever the session's profile, in a fresh conversation, sent `sent` (the message with the chat's
    /// exchanges before it, which the chat saw, and the summary of a conversation picked in the chat: `handed_text`). One
    /// plain agent: no settings, hooks, skills, subagents, boss mode or project instructions, the web at hand (its fetch,
    /// claude's web search) and claude's own file tools left out (`spawn`). Only the web goes without a question, whatever
    /// the session's mode (`turn_mode`). It starts now when nothing runs, else it waits its turn (`held`); then `line` stands
    /// over its answer. After it the session's own conversation goes on (`hand_back`). Records nothing but its start: the
    /// message is the caller's.
    #[inline(never)]
    pub fn hand_off(&mut self, text: &str, sent: &str, line: &'static str) -> Result<()> {
        // a paid model's turn like any other: every path to the agent comes here (the router's skipped the cap)
        self.within_cap()?;
        self.held.push_back((text.to_string(), false, Some((sent.to_string(), line))));
        let out = self.send_held();
        self.outbox.extend(out);
        Ok(())
    }

    /// The last few of a chat's exchanges, for a message handed to the agent. ponytail: the last six; more if a hand-off's
    /// follow-ups need a longer past.
    fn earlier(&self) -> &[(String, String)] {
        &self.said[self.said.len().saturating_sub(6)..]
    }

    /// What a message handed to the agent is sent as: the chat's exchanges before it (`earlier`), and in front the summaries
    /// of earlier conversations the chat's conversation holds (`recap_kept`), which the agent's own conversation never had.
    /// ponytail: the last two; the exchanges name the chats before those, and the agent can look them up.
    fn handed_text(&self, text: &str) -> String {
        let kept = &self.recap_kept[self.recap_kept.len().saturating_sub(2)..];
        let sent = with_earlier(text, self.earlier());
        match kept {
            [] => sent,
            all => crate::recap::with_recap(&crate::recap::Recap { text: all.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n\n"), ..Default::default() }, &sent),
        }
    }

    /// The chats a typed message names by their IDs, as what goes in front of it (chats.rs): none it was given before (`held`:
    /// how many of a chat's messages), but what was said there since.
    fn named(&self, text: &str, held: impl Fn(&str) -> Option<usize>) -> Option<crate::recap::Recap> {
        let ids = crate::chats::named_in(text);
        if ids.is_empty() {
            return None;
        }
        let here: Vec<&str> = self.conversation_id().into_iter().chain(self.earlier.iter().map(String::as_str)).collect();
        let tool = self.lookup != crate::recap::Lookup::Off && self.recall_for_spawn().is_some();
        crate::chats::tell(self.runs_log.parent()?, &self.cwd, &ids, &here, held, self.profile == Profile::Chat, tool)
    }

    /// A turn a chat handed over runs: its questions are the user's (review mode's reviewer does not answer them).
    #[inline(never)]
    pub fn handing_off(&self) -> bool {
        self.handoff.is_some()
    }

    /// The handed-over turn is over: the session's profile and conversation again (its next message resumes it, with the
    /// agent's answer: `heard`), and the event that tells the screen the agent's process is gone (its cost count starts over
    /// with the next one).
    fn hand_back(&mut self) -> Option<(f64, Value)> {
        let (profile, id, last) = self.handoff.take()?;
        self.respawn(self.model.clone(), self.effort.clone());
        (self.profile, self.session_id, self.last_assistant) = (profile, id, last);
        Some(self.record(json!({"type": "harness_process_end", "tazuna_w": wall_now()})))
    }

    /// Keeps a chat's exchanges (`said`, `told`) by a recorded event: a chat's result or a handed-over turn's (`tazuna_q`, its
    /// question, set in `poll`), and the line that starts another conversation. A resumed chat's recordings give them back
    /// the same way (`heard_before`).
    fn heard(&mut self, e: &Value) {
        self.track(e);
        let line = e["text"].as_str().filter(|_| e["type"] == "harness_notice").unwrap_or_default();
        if line.starts_with("── rewound ") {
            // an edit goes back to before its message (`q`), not to a new conversation: the exchanges before it stay for the
            // next hand-off. Emptied, an edited message's agent said "It's the first message in our conversation" and went
            // looking for the wrong benchmark (the user, 2026-12-20)
            if let Some(i) = e["q"].as_str().and_then(|q| self.said.iter().rposition(|s| s.0 == q)) {
                self.said.truncate(i);
            }
            self.told = self.told.min(self.said.len());
            // back to before the messages these many summaries went with (`rewind`; until 0.26 `true`, for the one it kept)
            match &e["recap_gone"] {
                Value::Bool(true) => self.recap_kept.clear(),
                n => self.recap_kept.truncate(self.recap_kept.len().saturating_sub(n.as_u64().unwrap_or(0) as usize)),
            }
        } else if line.starts_with("── ") {
            (self.said, self.told, self.recap_kept) = (Vec::new(), 0, vec![]);
        }
        // the summary that went with a message (`recap_notes`): the chat's conversation holds it from now on
        if e["type"] == "harness_earlier" && e["handed"] != true {
            self.recap_kept.push(crate::recap::Recap::of(e));
        }
        let Some(q) = e["tazuna_q"].as_str() else { return };
        let a = e["result"].as_str().filter(|a| e["subtype"] == "success" && e["is_error"] != true && !a.trim().is_empty());
        match (a, e["tazuna_handoff"] == true) {
            // the agent's answer in the chat's place: not in the chat's conversation yet
            (Some(a), true) => self.said.push((q.to_string(), a.to_string())),
            // stopped (or failed) before its answer: kept with none, so a "please continue" after it carries the question
            // (`with_earlier`). Left out, the next hand-off's agent had "nothing from it carried over… I don't know what
            // the task was" (the user, 2026-11-24)
            (None, true) => self.said.push((q.to_string(), String::new())),
            // the chat's answer, or its [[agent]]: its conversation holds the message, and the answers that went with it
            (Some(a), false) => {
                if !hands_off(a) {
                    self.said.push((q.to_string(), a.to_string()));
                }
                self.told = self.said.len();
            }
            (None, _) => {}
        }
    }

    /// A resumed chat's recorded events, replayed (`tazuna -c`, /resume, the window's list): the agent's answers its
    /// conversation does not hold yet go with its next message, as they would have before.
    #[inline(never)]
    pub fn heard_before(&mut self, e: &Value) {
        self.reopening.take(e);
        // the folders it had added, as they were last
        if e["type"] == "harness_user" {
            self.last_heard = e["text"].as_str().map(|t| (t.to_string(), self.last_assistant.clone(), e["images"] == true));
        }
        if e["type"] == "harness_team" {
            self.led = (e["on"] == true).then(|| Led { first: e["first"] == true, auto: e["auto"] == true });
        }
        if e["type"] == "harness_plan" {
            self.plan = crate::team::Plan::read(&e["steps"]);
        }
        if e["subtype"] == "task_started" {
            self.crew.after(e["task_id"].as_str().unwrap_or_default());
        }
        if e["type"] == "harness_dirs" {
            self.add_dirs = e["dirs"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(PathBuf::from)).collect();
        }
        // the reply a retry or an edit of the first message from here goes back to, as `poll` keeps it; the resumed
        // session's own, not an earlier one's it continues
        if e["type"] == "assistant" && e["parent_tool_use_id"].is_null() && self.session_id.is_some() && e["session_id"].as_str() == self.session_id.as_deref()
            && let Some(u) = e["uuid"].as_str()
        {
            self.last_assistant = Some(u.to_string());
        }
        if self.profile == Profile::Chat {
            self.heard(e);
        } else {
            self.track(e);
        }
    }

    /// Keeps the conversation's exchanges (`conv`) by a recorded event: a message, a result (its answer, to the message it
    /// answered: `tazuna_prompt`), a new or resumed conversation.
    #[inline(never)]
    fn track(&mut self, e: &Value) {
        let text = e["text"].as_str().unwrap_or_default();
        match e["type"].as_str() {
            Some("harness_user") => self.conv.push((text.to_string(), String::new())),
            Some("harness_unqueued") => {
                if let Some(i) = self.conv.iter().rposition(|c| c.0 == text && c.1.is_empty()) {
                    self.conv.remove(i);
                }
            }
            Some("harness_notice") if text.starts_with("── new conversation") || text.starts_with("── resumed session") => self.conv.clear(),
            Some("result") => {
                let Some(a) = e["result"].as_str().filter(|a| e["subtype"] == "success" && e["is_error"] != true && !a.trim().is_empty() && !hands_off(a)) else { return };
                // to its message; claude's own turn after a background command, or a recording from before, to the first
                // message without an answer, else the last
                let q = e["tazuna_prompt"].as_str();
                let i = self.conv.iter().rposition(|c| Some(c.0.as_str()) == q).or_else(|| self.conv.iter().position(|c| c.1.is_empty()));
                if let Some(c) = i.or(self.conv.len().checked_sub(1)).and_then(|i| self.conv.get_mut(i)) {
                    c.1 = a.to_string();
                }
            }
            _ => {}
        }
    }

    /// The router's chat answers (main.rs): the question a chat handed over and the agent's answer, once that turn is over,
    /// for a follow-up's context. A chat-profile session's next message carries them itself (`start_run`).
    #[inline(never)]
    pub fn handed(&mut self) -> Option<(String, String)> {
        // the session's profile, not the lean one a turn handed over runs in (the main loops ask at the chat's [[agent]] too)
        if self.handoff.as_ref().map_or(self.profile, |h| h.0) == Profile::Chat {
            return None;
        }
        let last = self.said[self.told..].last().cloned();
        self.told = self.said.len();
        last
    }

    /// The permission mode a process starts in, and the tools claude may use without a question: the session's, or in a
    /// handed-over turn ask mode with the web alone allowed (the own loop's `handoff` mode, engine.rs `asks`). A file read
    /// asks there too: with reads and fetches both allowed, a fetched page could have the agent read ~/.ssh or .env and send
    /// it out in a URL (review, 2026-11-21).
    fn turn_mode(&self) -> (&str, &'static str) {
        let lean = "mcp__lean__read";
        match (self.handoff.is_some(), self.provider.is_some(), self.profile) {
            (true, true, _) => ("handoff", ""),
            (true, false, _) => ("default", "mcp__lean__fetch,WebSearch"),
            // reads pre-allowed only in full and auto: the other modes ask about them too. bash and edits are never
            // pre-allowed: they come to tazuna, which lets them run in full, and in auto unless risky.rs names them
            // (`auto_allows`); pre-allowed in full, bash stayed so after a switch to auto (review, 2026-11-23)
            (false, false, Profile::Lean) if self.permission_mode == "bypassPermissions" => (&self.permission_mode, lean),
            (false, false, Profile::Lean) if self.permission_mode == "auto" => ("acceptEdits", lean),
            (false, false, _) if self.permission_mode == "auto" => ("acceptEdits", ""),
            (false, ..) => (&self.permission_mode, ""),
        }
    }

    /// claude runs commands and skills itself here (the repo profiles; the lean ones turn its slash commands off, so tazuna
    /// expands them and lists the skills in its own prompt, as on the own loop).
    fn claude_commands(&self) -> bool {
        self.provider.is_none() && matches!(self.profile, Profile::Repo | Profile::RepoLean)
    }

    /// The user's commands (behave.rs) that count here: name and what each does.
    pub fn my_commands(&self) -> Vec<(String, String)> {
        crate::behave::commands(&self.cwd, self.behave_scope()).into_iter().map(|c| (c.name, c.description)).collect()
    }

    /// The slash commands for the menu: the session's (tazuna's own, and claude's once its init came), and on Claude
    /// before that init the ones claude's last init in this folder listed (claude-commands.json), else its common
    /// built-in ones. Without them the window's menu held only /create and /agent before a first turn (the user,
    /// 2026-11-20).
    pub fn commands(&self, session: &[String]) -> Vec<String> {
        let installed = crate::accounts::claude_installed();
        let kept = if self.provider.is_none() && installed && session.iter().all(|c| crate::session::OWN_COMMANDS.contains(&c.as_str()) || c == "compact") {
            crate::labels::dir().ok().and_then(|d| claude_commands(&d.join(CLAUDE_COMMANDS), &self.cwd.to_string_lossy()))
        } else {
            None
        };
        self.merged_commands(session, installed, kept)
    }

    /// `commands` with the machine's part in hand (whether the claude CLI is there, what the folder's file holds): a test
    /// says both instead of reading the user's own data directory, whose content follows the folders and the CLI's
    /// version of the machine it runs on (2026-12-02).
    fn merged_commands(&self, session: &[String], installed: bool, kept: Option<Vec<String>>) -> Vec<String> {
        // on another provider tazuna's own only: claude's list stayed after a switch until the own loop's first init (skills
        // under "Claude" on GLM, design review 14); /compact is the own loop's too (2026-11-27)
        let mut all: Vec<String> = session.iter().filter(|c| self.provider.is_none() || crate::session::OWN_COMMANDS.contains(&c.as_str()) || *c == "compact").cloned().collect();
        // (not without the claude CLI: nothing of Claude's runs then, design review 14)
        // (the own loop's init lists /compact: still tazuna's own list, so Claude's saved ones come after a switch to it)
        if self.provider.is_none() && installed && session.iter().all(|c| crate::session::OWN_COMMANDS.contains(&c.as_str()) || c == "compact") {
            // a saved list of /compact alone is the own loop's init written over claude's by error (2026-11-27 to
            // 0.1.257): absent instead, so the common built-ins stand in until a claude init writes the folder's
            let kept = kept.filter(|c| !(c.len() == 1 && c[0] == "compact"));
            all.extend(kept.unwrap_or_else(|| crate::editor::CLAUDE_COMMON.map(String::from).to_vec()));
        }
        all.sort();
        all.dedup();
        all
    }

    /// Whose commands and skills count (behave.rs), as claude's own settings sources would have them.
    pub fn behave_scope(&self) -> crate::behave::Scope {
        crate::behave::Scope { user: self.user_settings, project: matches!(self.profile, Profile::Repo | Profile::RepoLean) }
    }

    /// The own loop runs on a plan's key (Mistral Vibe): its price is only a reference (the user, 2026-11-25).
    fn on_plan(&self) -> bool {
        self.provider.as_ref().is_some_and(|(u, k)| crate::models::on_plan(u, k))
    }

    /// The own loop's model costs nothing: its price (the catalog's route, or --price) is 0 for input and output, or it runs
    /// on a plan's key.
    fn free(&self) -> bool {
        if self.on_plan() {
            return true;
        }
        let p = self.price.clone().or_else(|| std::env::var("TAZUNA_PRICE").ok()).unwrap_or_default();
        let v: Vec<f64> = p.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        v.len() == 3 && v[0] == 0.0 && v[2] == 0.0
    }

    /// A paid model (the own loop) in a live session stops at the user's cap; benchmarks have the usage guard instead.
    fn within_cap(&self) -> Result<()> {
        if self.provider.is_some() && self.mode != "headless" && !self.free() && let Some(cap) = spend_cap() {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let spent = paid_since(&self.runs_log, now.saturating_sub(86_400));
            if spent >= cap {
                bail!("API spend in the last 24 hours is ${spent:.2}, at your cap of ${cap:.2}: not sent. Raise the cap in the desktop's \
                    Settings or ~/.config/tazuna/spend-cap (\"off\" for none), or switch to a Claude model on your plan (/model)");
            }
        }
        Ok(())
    }

    #[inline(never)]
    fn send_message(&mut self, text: &str, attach: bool) -> Result<(f64, Value)> {
        self.within_cap()?;
        if let Some(what) = crate::team::job(text).filter(|_| !self.has_own("/build")) {
            self.lead(what)?;
        }
        // held while the tests run, and while a turn a chat handed over runs: it goes to the session's own conversation after
        // that turn (`hand_back`), not into the one thrown away; and behind anything held before it
        // behind a hand-off that waits only for background commands, it starts now (send_held lets it pass)
        let behind = self.held.iter().any(|h| h.2.is_none()) || (!self.held.is_empty() && !self.runs.is_empty());
        // and until the plan has room again (`hold`); one sent into a run at work goes with its next step, which waits itself
        let held = self.verifying || self.handoff.is_some() || behind || (self.runs.is_empty() && self.hold().is_some());
        // the agent takes it itself, into the running turn at its next step or once that ends (claude; the own loop since
        // 2026-12-26, engine.rs `take_in`): until it does it waits on screen (`taken`). It stood as sent at once, its answer
        // pages below it (review 43)
        let waits = !held && !self.runs.is_empty();
        if held {
            self.held.push_back((text.to_string(), attach, None));
            self.checks.give_way();
        } else {
            self.start_run(text, attach, None, attach)?;
            if let Some(run) = self.runs.back_mut().filter(|_| waits) {
                run.waiting = true;
                run.told = std::mem::take(&mut self.recap_sent); // their cards come when it goes (`taken`)
            }
        }
        // a held message is drawn as queued until it goes (`harness_held_start`, design review 14)
        let mut e = json!({"type": "harness_user", "text": text});
        if held || waits {
            e["queued"] = json!(true);
        }
        // images went with it: what a Retry in another process may attach again (`heard_before`), never a path that only
        // stands in a command's output
        if !held && attach && self.runs.back().is_some_and(|r| r.images) {
            e["images"] = json!(true);
        }
        let e = self.record(e);
        let notes = self.recap_notes();
        self.outbox.extend(notes);
        Ok(e)
    }

    /// claude has taken a message that waited in its queue: it stands in the transcript from here (`harness_held_start`), with
    /// the cards of what went with it.
    fn taken(&mut self, i: usize) -> Vec<(f64, Value)> {
        let Some(run) = self.runs.get_mut(i).filter(|r| r.waiting) else { return vec![] };
        run.waiting = false;
        (self.recap_sent, run.told) = (std::mem::take(&mut run.told), vec![]);
        let text = run.prompt.clone();
        let mut out = vec![self.record(json!({"type": "harness_held_start", "text": text}))];
        out.extend(self.recap_notes());
        out
    }

    /// The summaries that went with the message just started, recorded after it (its cards under the message, also when the
    /// conversation is opened again): a picked conversation's, and that of the chats it names.
    fn recap_notes(&mut self) -> Vec<(f64, Value)> {
        std::mem::take(&mut self.recap_sent).into_iter().map(|r| {
            let mut e = r.card();
            // with the `earlier` tool too (bench/earlier checks the arm it ran)
            if r.chats.is_empty() && self.lookup != crate::recap::Lookup::Off && self.earlier_tool.as_deref() == Some(r.id.as_str()) {
                e["tool"] = json!(true);
            }
            self.record(e)
        }).collect()
    }

    /// The picked conversation this agent process gets the `earlier` tool for: none in a handed-over turn or a chat.
    fn earlier_for_spawn(&self) -> Option<&str> {
        self.earlier_tool.as_deref().filter(|_| self.handoff.is_none() && self.profile != Profile::Chat)
    }

    /// Whether this agent process can look up the project's earlier conversations (recall.rs), as LEAN_RECALL says it: every
    /// live session but a chat, which has no tools, from its first message on (the tool list starts the cached prompt, so it
    /// never comes or goes later), and a turn a chat handed over. A headless run is a task, not a conversation: only where
    /// TAZUNA_RECALL asks for it (bench/earlier).
    fn recall_for_spawn(&self) -> Option<&'static str> {
        let task = self.mode == "headless" && std::env::var("TAZUNA_RECALL").is_ok_and(|v| v.trim() == "1");
        match (self.handoff.is_some(), self.profile) {
            _ if !self.recall || self.lookup == crate::recap::Lookup::Off || (self.mode == "headless" && !task) => None,
            (true, _) => Some("handoff"),
            (false, Profile::Chat) => None,
            (false, _) => Some("1"),
        }
    }

    /// The variables of the `earlier` tool's process: the looking up (with the recording being written, to leave this
    /// conversation out) and the picked conversation. Empty: no such tool.
    fn earlier_env(&self) -> Vec<(&'static str, String)> {
        let mut env = vec![];
        if let Some(how) = self.recall_for_spawn() {
            env.extend([("LEAN_RECALL", how.to_string()), ("LEAN_HERE", self.rec_path.to_string_lossy().into_owned())]);
        }
        env.extend(self.earlier_for_spawn().map(|id| ("LEAN_EARLIER", id.to_string())));
        env
    }

    /// `sent`: what the model gets instead of `text` (a handed-over turn's message with the chat's exchanges before it).
    /// `typed`: the user's own words, which may name chats by their IDs (chats.rs).
    fn start_run(&mut self, text: &str, attach: bool, sent: Option<&str>, typed: bool) -> Result<()> {
        // the first artifact link on the claude path: claude again with its Artifact tool, resuming the session (one cache
        // rebuild, as a model switch)
        if self.provider.is_none() && !self.artifacts && (artifact_link(text) || self.conv.iter().any(|(q, _)| artifact_link(q))) {
            self.artifacts = true;
            if self.child.is_some() {
                let (m, e) = (self.model.clone(), self.effort.clone());
                self.respawn(m, e);
            }
        }
        // somebody listens to recordings since (hear.rs), or makes pictures, music, voices or texts (make.rs): the agent has the
        // tool, in the words for what is on, from this message on, resuming the session. Switched off it stays until the next
        // process, and says so: its list begins the cached prompt
        let new_maker = || self.makes() && crate::make::on().iter().any(|j| !self.kinds.contains(j));
        if self.child.is_some() && self.tasks.is_empty() && (!self.ears && self.hears() || !self.eyes && self.looks() || new_maker()) {
            let (m, e) = (self.model.clone(), self.effort.clone());
            self.respawn(m, e);
        }
        let mut run = Run::new(text, self.elapsed_ms(), &self.cwd);
        // ponytail: taken while claude starts reading; an edit that lands first is counted as known, never as new. The
        // tree of the last run's start again (a question, not an edit): its baseline holds. One per message cost a
        // workspace repo 12 s and ~38 CPU-seconds each (2026-11-11). ponytail: the key is git's view of the tree, so an
        // `npm install` in between keeps the old baseline
        // the trees are compared on the check's thread: the one at this start is still being read
        run.types_before = verify::typecheck_command(&self.own_checks(), &self.cwd).map(|cmd| {
            let (cwd, tree, last, checks) = (self.cwd.clone(), run.git_before.clone(), self.types_last.clone(), self.checks());
            std::sync::Arc::new(std::sync::Mutex::new(crate::runlog::Baseline::Pending(std::thread::spawn(move || {
                let same = last.as_ref().is_some_and(|(was, _)| tree.with(|t| was.with(|w| w.zip(t).is_some_and(|(w, t)| w.same(t)))));
                if let Some((_, b)) = last.filter(|_| same) && let Some(out) = b.lock().unwrap_or_else(|e| e.into_inner()).get() {
                    return Some(out);
                }
                verify::known_types(&cwd, &cmd, &checks)
            }))))
        });
        self.types_last = run.types_before.clone().map(|b| (run.git_before.clone(), b));
        // a new session after a switch: the conversation so far in front of its first message (`switch`), kept with its
        // checkpoint for a retry of it; done with once it went out
        let carry = if sent.is_none() { self.carry.clone() } else { Vec::new() };
        // the map orients the first message of a session; the run log keeps the user's own words
        let first = if sent.is_some() {
            sent.map(String::from)
        } else if !carry.is_empty() {
            Some(with_earlier(text, &carry))
        } else if self.repo_map && !self.mapped && self.session_id.is_none() {
            self.mapped = true;
            crate::repomap::build(&self.cwd, text).map(|m| format!("{m}\n---\n\n{text}"))
        } else if self.profile == Profile::Chat && self.told < self.said.len() {
            // a chat after the agent answered in its place: the questions and those answers first, as its own
            Some(with_earlier(text, &self.said[self.told..]))
        } else {
            None
        };
        // an earlier conversation picked for a typed message: its summary first, once (a hand-off's `sent` has the one the
        // chat holds: `handed_text`)
        let recap = if sent.is_none() { self.recap.take() } else { None };
        // with the `earlier` tool (TAZUNA_EARLIER_TOOL) only where the conversation starts with it: no agent running and no
        // session to resume. A running one keeps its tools, which its cached prompt starts with
        if let Some(r) = &recap && self.lookup != crate::recap::Lookup::Off && self.child.is_none() && self.session_id.is_none()
            && self.profile != Profile::Chat
        {
            self.earlier_tool = Some(r.id.clone());
        }
        // what goes (the card shows it); the checkpoint keeps the pick itself, so a retry decides again
        // (a pick in a conversation under way: its tool is there already where it can look up any, and the hint names this one)
        let named = self.lookup != crate::recap::Lookup::Off && self.recall_for_spawn() == Some("1");
        let went = recap.as_ref().map(|r| match self.earlier_tool.as_deref() == Some(r.id.as_str()) {
            false if named => r.sent_named(),
            tool => r.sent(self.lookup, tool),
        });
        // the chats it names, found again on a retry or an edit: what the conversation holds of them is with its checkpoints
        let (held, switches) = (&self.checkpoints, self.switches);
        let told = (typed && sent.is_none()).then(|| self.named(text, |h| {
            held.iter().rev().filter(|c| c.epoch == switches).flat_map(|c| &c.chats).find(|c| c.handle == h).map(|c| c.messages)
        })).flatten();
        // `/build`: the user's words and how to work (team.rs)
        let brief = if sent.is_none() && !self.has_own("/build") && self.led.is_some() { crate::team::job(text).map(|what| {
            let open = crate::looprun::open_items(&std::fs::read_to_string(self.cwd.join("TODO.md")).unwrap_or_default()).len();
            let brief = self.team().brief(what, open);
            if carry.is_empty() { brief } else { with_earlier(&brief, &carry) }
        }) } else { None };
        let first = brief.or(first);
        let sent = first.as_deref().unwrap_or(text);
        let went: Vec<crate::recap::Recap> = went.into_iter().chain(told).collect();
        let sent = match &went[..] {
            [] => sent.to_string(),
            [r] => crate::recap::with_recap(r, sent),
            all => crate::recap::with_recap(&crate::recap::Recap { text: all.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n\n"), ..Default::default() }, sent),
        };
        // a typed message is a point /rewind can go back to (claude keeps the id we give it; the own loop marks where it
        // begins in its saved history); a handed-over turn is in a conversation of its own, not one to go back in
        let uuid = self.handoff.is_none().then(new_uuid);
        if let Some(u) = &uuid {
            self.checkpoints.push(Checkpoint { uuid: u.clone(), text: text.to_string(), before: self.last_assistant.clone(), carry: carry.clone(), attach, epoch: self.switches, recap: recap.clone(),
                chats: went.iter().flat_map(|r| r.chats.clone()).collect(), continued: self.session_id.is_some(), reopened: false, place: None });
        }
        // the images the user's own words name (not the earlier messages' or a repo map's), with all that is sent
        let (mut content, notes) = if attach { user_content(text, &self.cwd) } else { (Value::Null, vec![]) };
        run.images = content.is_array();
        // (for a model that takes none, by its provider's list: their paths, and who tells it what they show)
        let eyes = if self.child.is_some() { self.eyes } else { self.looks() };
        let blind = run.images && eyes && self.sees() == Some(false);
        if blind { content = Value::Null }
        run.names = went.iter().flat_map(|r| &r.chats).map(|c| (c.handle.clone(), c.title.clone())).collect();
        // (a recording among them, which no model here hears by itself: that it can be written down, for the model alone)
        let sent = match attach.then(|| self.makes().then(|| crate::make::stt::note(&words(text), &self.cwd)).flatten()).flatten() { Some(n) => format!("{sent}\n\n{n}"), None => sent };
        let sent = if blind { format!("{sent}\n\n[{} did not come along: you take no pictures. `see` tells you what one shows, by its path.]", pictures_in(text, &self.cwd).join(", ")) } else { sent };
        match content.as_array_mut().and_then(|parts| parts.last_mut()) {
            Some(t) => t["text"] = json!(sent),
            None => content = json!(sent),
        }
        for n in notes {
            let n = self.record(json!({"type": "harness_info", "text": n}));
            self.outbox.push(n);
        }
        self.write_content(content, false, uuid.as_deref())?;
        if !carry.is_empty() {
            self.carry.clear();
        }
        self.recap_sent = went;
        (self.task, self.task_reviewed) = (text.to_string(), false);
        self.runs.push_back(run);
        self.note_open();
        Ok(())
    }

    /// tazuna's own messages to claude (feedback, review): plain text, never attachments.
    fn write_user(&mut self, text: &str) -> Result<()> {
        self.write_content(json!(text), true, None)
    }

    /// `followup`: tazuna's own message about the current task, which the own loop counts against the task's time and
    /// dollar budget instead of starting a new one (claude never sees the field).
    fn write_content(&mut self, content: Value, followup: bool, uuid: Option<&str>) -> Result<()> {
        if self.child.is_none() {
            self.spawn()?;
        }
        let mut line = json!({"type": "user", "message": {"role": "user", "content": content}});
        if let Some(u) = uuid {
            line["uuid"] = json!(u);
        }
        if followup && self.provider.is_some() {
            line["tazuna_followup"] = json!(true);
        }
        // a hand-off's turn is tazuna's message to the agent, not one the user typed (Copilot's X-Initiator, engine.rs)
        if self.handoff.is_some() && self.provider.is_some() {
            line["tazuna_agent"] = json!(true);
        }
        let stdin = self.stdin.as_mut().context("claude stdin closed")?;
        writeln!(stdin, "{line}")?;
        stdin.flush()?;
        Ok(())
    }

    /// `effort_unpicked` where only the level is known (a start, a saved pick, a conversation opened again): the model's own
    /// start counts as picked by nobody. ponytail: a level picked by hand that is also that start is taken for it after a
    /// reopen; keep "picked" with the pick (continuity.rs `keep_pick`) if that ever bothers anyone
    pub fn guess_unpicked(&mut self) {
        self.effort_unpicked = self.provider.is_none() && self.effort == crate::models::claude_start(&self.model);
    }

    /// Applies the router's decision (before the first message) and returns the event that shows it.
    pub fn set_lane(&mut self, lane: Lane) -> (f64, Value) {
        (self.model, self.effort, self.escalate, self.profile) = (lane.model.clone(), lane.effort.clone(), lane.escalate.clone(), lane.profile);
        self.lane = (lane.name.to_string(), lane.reason.clone());
        self.record(json!({"type": "harness_route", "lane": lane.name, "model": lane.model, "effort": lane.effort, "reason": lane.reason,
            "profile": lane.profile.name(), "escalate": lane.escalate.map(|(m, e)| format!("{m} {e}"))}))
    }

    /// Switches model and effort for the rest of the session: ends the idle process; the next message resumes the session
    /// on the new model (one cache rebuild, since the prompt cache is per model).
    /// A `--tools` list with the Artifact tool in it once the conversation has an artifact link (`artifacts`).
    fn with_artifact(&self, tools: &str) -> String {
        match (self.artifacts, tools.is_empty()) {
            (false, _) => tools.to_string(),
            (true, true) => "Artifact".to_string(),
            (true, false) => format!("{tools},Artifact"),
        }
    }

    fn respawn(&mut self, model: String, effort: String) {
        self.end_child();
        (self.proc_cost, self.counts_anew) = (0.0, true);
        (self.model, self.effort) = (model, effort);
    }

    /// The process ends, another one follows. One that still asks SubRouter's account what its last run cost goes on with that
    /// alone, its input closed (engine.rs `serve`), and `poll` takes the figure.
    fn end_child(&mut self) {
        let asks = self.own_engine && self.settling.iter().any(|s| s.2 == Some(self.generation));
        self.stdin = None;
        if let Some(mut c) = self.child.take() {
            let until = Instant::now() + std::time::Duration::from_secs(if asks { 20 } else { 0 });
            let mut end = move || {
                while Instant::now() < until && matches!(c.try_wait(), Ok(None)) {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                let _ = c.kill();
                let _ = c.wait();
            };
            if asks { drop(std::thread::spawn(end)) } else { end() }
        }
        self.generation += 1;
        self.crew.tell_all(|| crate::team::Word::End); // (none is at work where this one rests)
    }

    /// `/model`: the rest of the session on another model. Between Claude models the conversation goes on, resumed on the
    /// new model; onto or within the own loop it starts afresh (the engine resumes no conversation). `route`: (provider URL,
    /// key variable, price) for the own loop, None for claude.
    pub fn switch(&mut self, model: String, effort: String, route: Option<(String, String, String)>) -> Result<(f64, Value)> {
        if !self.idle() {
            bail!("wait until the run has finished (or stop it with esc), then switch");
        }
        // claude resumes its session on the new model; the own loop starts its engine without one
        let goes_on = route.is_none() && self.provider.is_none();
        if self.provider.is_none() {
            // for a switch back to Claude (main.rs picker_effort)
            self.claude_effort = (!self.effort_unpicked).then(|| self.effort.clone());
        }
        // a picked level that goes along stays picked, also where it is the next model's own start
        let picked = self.claude_effort.as_ref() == Some(&effort);
        self.respawn(model.clone(), effort.clone());
        self.team = None; // (made for its lead)
        self.provider = route.as_ref().map(|(u, k, _)| (u.clone(), k.clone()));
        self.guess_unpicked();
        self.effort_unpicked &= !picked;
        // a model with no price listed runs on the list's price, else --price (TAZUNA_PRICE)
        self.price = route.map(|r| r.2).filter(|p| !p.is_empty());
        // an id that ends in its level (OmniRoute's agy/gemini-4-argon-high) is said without it: "… argon at high"
        let shown = model.strip_suffix(&format!("-{effort}")).unwrap_or(&model).to_string();
        // a model without effort levels runs at none (its effort is empty)
        let level = if effort.is_empty() { String::new() } else { format!(" ({effort})") };
        let short = crate::ui::model_short(&shown);
        let text = if goes_on {
            format!("model: {short}{level} from here on (the conversation goes on; its cache is rebuilt once)")
        } else {
            // neither can read the other's history (claude and the own loop, two providers of the own loop): the conversation
            // so far goes with the next message as text, and the new session continues this one (one conversation in the
            // lists). It started over with nothing until review 12
            if let Some(id) = self.session_id.take() {
                self.continue_from(id);
            }
            self.carry = carried(&self.conv);
            // the messages before it are not in the next session's history: going back to one starts afresh (`back_before`),
            // and nothing goes back into the old one
            self.switches += 1;
            (self.resume_at, self.pending_resume, self.mapped) = (None, None, false);
            if self.carry.is_empty() {
                format!("model: {short}{level} from here on")
            } else {
                format!("model: {short}{level}: the conversation continues on {short}")
            }
        };
        // `goes_on`: claude carries on with another Claude model, its cache written anew (session.rs marks it cold)
        Ok(self.record(json!({"type": "harness_switch", "model": model, "effort": effort, "text": text, "goes_on": goes_on})))
    }

    /// `/effort` (and `/model` on the model in use): the rest of the session at another effort, the conversation going on.
    /// claude resumes its session at the new level; the own loop's engine takes it for its next calls.
    pub fn set_effort(&mut self, effort: String) -> Result<(f64, Value)> {
        if !self.idle() {
            bail!("wait until the run has finished (or stop it with esc)");
        }
        let saved_server = self.provider.as_ref().filter(|p| crate::model_servers::is_key(&p.1));
        if let Some((url, var)) = saved_server {
            crate::model_servers::get(var).filter(|s| s.url == *url).context("This model server is not saved at that URL")?
                .check_effort(&self.model, &effort)?;
        }
        // an OmniRoute model with a level in its id (agy/gemini-4-argon-high): another level is that level's id, the
        // conversation going on
        let levelled = saved_server.is_none() && self.provider.as_ref().is_some_and(|p| p.0 == crate::models::OMNIROUTE)
            && crate::models::tier_of(&self.model).is_some_and(|(_, t)| t == self.effort);
        let model = if levelled { crate::models::tier_of(&self.model).map(|(b, _)| format!("{b}-{effort}")) } else { None };
        if self.provider.is_some() {
            if let Some(stdin) = self.stdin.as_mut() {
                writeln!(stdin, "{}", json!({"type": "tazuna_effort", "effort": effort, "model": model}))?;
                stdin.flush()?;
            }
            self.effort = effort.clone();
            if let Some(m) = &model {
                self.model = m.clone();
            }
        } else {
            self.respawn(self.model.clone(), effort.clone());
        }
        self.effort_unpicked = false;
        self.team = None;
        // a model without levels: "none", never "effort:  for the rest of the session" (design review 14)
        let level = if effort.is_empty() { "none" } else { effort.as_str() };
        // (claude's cache stays: measured on Opus 5.6 and 5.5, Sonnet 5.6, Haiku 5.5 and Fable 5.2, claude 2.1.358, 2026-12-31)
        let text = format!("effort: {level} for the rest of the session (the conversation goes on)");
        Ok(self.record(json!({"type": "harness_effort", "effort": effort, "model": model, "text": text})))
    }

    /// The model's price as its list has it now: the calls from here on, their receipts and the spend cap go by it. A
    /// conversation kept the price it was picked at, so one left open on a free promotion counted nothing after its end
    /// (review 33). `text`: what the transcript says of it.
    pub fn reprice(&mut self, price: String, text: Option<String>) -> Result<(f64, Value)> {
        if let Some(stdin) = self.stdin.as_mut() {
            writeln!(stdin, "{}", json!({"type": "tazuna_price", "price": price}))?;
            stdin.flush()?;
        }
        let per_m: Vec<f64> = price.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        self.price = Some(price);
        Ok(self.record(json!({"type": "harness_price", "price_per_m": per_m, "text": text})))
    }

    /// `/boss`: the rest of the session with boss mode on (Some: the workers' model) or off. claude restarts with the
    /// subagents and rules of the new mode; the conversation goes on.
    pub fn set_boss(&mut self, boss: Option<String>) -> Result<(f64, Value)> {
        if !self.idle() {
            bail!("wait until the run has finished (or stop it with esc)");
        }
        if self.provider.is_some() || self.profile != Profile::Repo {
            bail!("boss mode is for claude in the repo profile (this session: {})", if self.provider.is_some() { "the own loop" } else { "another profile" });
        }
        self.boss = boss;
        self.respawn(self.model.clone(), self.effort.clone());
        let text = match &self.boss {
            Some(m) => format!("boss mode on: {} directs, {m} subagents read, edit and run the checks{} (the conversation goes on)",
                self.model.trim_start_matches("claude-"), self.boss_effort.as_ref().map_or(String::new(), |e| format!(" at {e}"))),
            None => format!("boss mode off: {} works itself again (the conversation goes on)", self.model.trim_start_matches("claude-")),
        };
        // `cold`: claude starts with another prompt and tools, its cache written anew (session.rs)
        Ok(self.record(json!({"type": "harness_info", "text": text, "cold": true})))
    }

    /// `/explorer`, `/verify`, `/review`: a setting the caller changed, for the rest of the session as its flag at start.
    /// claude restarts with it and resumes the conversation (the own loop's engine resumes its history).
    pub fn restart_with(&mut self, text: String) -> Result<(f64, Value)> {
        if !self.idle() {
            bail!("wait until the run has finished (or stop it with esc)");
        }
        self.respawn(self.model.clone(), self.effort.clone());
        Ok(self.record(json!({"type": "harness_info", "text": format!("{text} (the conversation goes on)"), "cold": true})))
    }

    /// `/profile NAME` and `/chat`: the rest of the session in another profile (as `--profile` at start). Between the coding
    /// profiles the conversation goes on (claude resumes it with the new prompt and tools); the caller starts a fresh one
    /// when switching to or from chat, which shares no context with the repo.
    pub fn set_profile(&mut self, p: Profile) -> Result<(f64, Value)> {
        if !self.idle() {
            bail!("wait until the run has finished (or stop it with esc)");
        }
        if p == self.profile {
            return Ok(self.record(json!({"type": "harness_profile", "profile": p.name(), "text": format!("already in the {} profile", p.name())})));
        }
        let mut note = "";
        if self.boss.is_some() && p != Profile::Repo {
            self.boss = None;
            note = " (boss mode off: it needs the repo profile)";
        }
        // a chat keeps auto or full outside git (main.rs start_mode); a project there asks, so leaving the chat for one
        // drops to ask, as starting in it would have (security review, 2026-11-24)
        let in_git = Command::new("git").args(["rev-parse", "--is-inside-work-tree"]).current_dir(&self.cwd).output().is_ok_and(|o| o.status.success());
        if p != Profile::Chat && !in_git && matches!(self.permission_mode.as_str(), "auto" | "bypassPermissions") {
            // the screen hears of it at the next poll, with this switch's own line
            let ask = self.set_mode("default");
            self.outbox.push(ask);
            note = " (ask mode: this folder is not a git repo, so nothing changed here could be undone)";
        }
        self.prev_profile = Some(self.profile);
        (self.profile, self.was_chat) = (p, false);
        (self.said, self.told) = (Vec::new(), 0);
        self.respawn(self.model.clone(), self.effort.clone());
        let what = match p {
            Profile::Chat => "a plain chat for questions that are not about code: no tools, no repo context (/chat again goes back)",
            Profile::Repo => "Claude Code's prompt and tools with the repo's settings, hooks, skills and CLAUDE.md",
            Profile::RepoLean => "tazuna's lean prompt with Claude Code's tools and the repo's settings",
            Profile::Lean => "tazuna's lean prompt and tools, no settings",
        };
        let own = if self.provider.is_some() && p != Profile::Chat { " (on the own loop the coding profiles are one agent)" } else { "" };
        Ok(self.record(json!({"type": "harness_profile", "profile": p.name(), "text": format!("{} profile: {what}{own}{note}", p.name()), "cold": true})))
    }

    /// `/mcp on|off`: the user's MCP servers (tazuna's list, ~/.config/tazuna/mcp.json) for every model, and on claude
    /// the account's claude.ai connectors too, for the rest of the session (as `--mcp` at start). claude restarts with
    /// them and resumes the conversation; the own loop connects them in place. Either way the conversation goes on.
    pub fn set_connectors(&mut self, on: bool) -> Result<(f64, Value)> {
        if !self.idle() {
            bail!("wait until the run has finished (or stop it with esc)");
        }
        if self.provider.is_some() {
            if let Some(stdin) = self.stdin.as_mut() {
                writeln!(stdin, "{}", json!({"type": "tazuna_mcp", "on": on}))?;
                stdin.flush()?;
            }
            self.connectors = on;
        } else {
            self.connectors = on;
            self.respawn(self.model.clone(), self.effort.clone());
        }
        let names: Vec<String> = crate::mcpc::servers().into_iter().map(|s| s.0).collect();
        let text = match (on, names.is_empty(), self.provider.is_some()) {
            (false, ..) => "MCP off (the conversation goes on; remembered for the next sessions)".to_string(),
            (true, true, true) => "MCP on, but no server yet: /mcp add NAME URL (remembered for the next sessions)".to_string(),
            (true, true, false) => "MCP on: your claude.ai connectors; /mcp add NAME URL adds servers for every model (the conversation goes on; remembered for the next sessions)".to_string(),
            (true, false, own) => format!("MCP on: {}{} (the conversation goes on; remembered for the next sessions)", names.join(", "), if own { "" } else { ", and your claude.ai connectors" }),
        };
        // claude starts again with another tool list: its cache written anew (the own loop connects in place)
        Ok(self.record(json!({"type": "harness_info", "text": text, "cold": self.provider.is_none()})))
    }

    /// `/add-dir PATH` (`remove`: `/add-dir remove PATH`) and the desktop's folder menu: another folder for the rest of the
    /// conversation, or one taken off. claude starts again with its `--add-dir`s and resumes the conversation; the own
    /// loop's engine with TAZUNA_ADD_DIRS, resuming its history.
    pub fn add_dir(&mut self, path: &str, remove: bool) -> Result<(f64, Value)> {
        if !self.idle() {
            bail!("wait until the run has finished (or stop it with esc)");
        }
        let home = crate::platform::home();
        let shown = |p: &Path| home.as_ref().and_then(|h| p.strip_prefix(h).ok()).map_or(p.display().to_string(), |r| format!("~/{}", r.display()));
        let text = if remove {
            let p = expand_dir(path, &self.cwd)?;
            let real = p.canonicalize().unwrap_or_else(|_| p.clone());
            let Some(i) = self.add_dirs.iter().position(|d| *d == p || *d == real) else { bail!("{} is not an added folder", shown(&p)) };
            format!("folder removed: {}", shown(&self.add_dirs.remove(i)))
        } else {
            let p = checked_dir(path, &self.cwd)?;
            if self.add_dirs.contains(&p) {
                bail!("{} is added already", shown(&p));
            }
            let t = format!("folder added: {}", shown(&p));
            self.add_dirs.push(p);
            t
        };
        self.respawn(self.model.clone(), self.effort.clone());
        // claude's prompt names its folders: its cache written anew
        Ok(self.record(json!({"type": "harness_dirs", "dirs": self.add_dirs, "text": format!("{text} (the conversation goes on)"), "cold": self.provider.is_none()})))
    }

    /// `/new` (no id) and `/resume ID`: the next message starts a fresh conversation, or continues an earlier claude one,
    /// on the same model, effort and route. The conversation left behind stays resumable.
    pub fn restart(&mut self, resume: Option<String>) -> Result<(f64, Value)> {
        if !self.idle() {
            bail!("wait until the run has finished (or stop it with esc)");
        }
        // a conversation goes on where it ran: claude's on claude, the own loop's ("own-...") on the own loop
        match (&resume, &self.provider) {
            (Some(id), Some(_)) if !Self::is_chat_session(id) && !id.starts_with("own-") => bail!("this conversation ran on Claude: /model to a Claude model first"),
            (Some(id), None) if id.starts_with("own-") => bail!("this conversation ran on the own loop: /model to the model it used first"),
            _ => {}
        }
        self.respawn(self.model.clone(), self.effort.clone());
        self.checkpoints.clear();
        self.before_here = 0;
        self.reopening = Reopening::default();
        self.seen_elsewhere(); // the caller reads all of it now
        // a conversation's own: a resumed one gets its folders back from its recordings (`heard_before`)
        self.add_dirs.clear();
        (self.led, self.team, self.plan) = (None, None, Default::default());
        (self.crew, self.spent_file) = (Default::default(), None); // (`respawn` has ended them)
        (self.carry, self.continues, self.earlier, self.resume_at, self.pending_resume) = (Vec::new(), None, Vec::new(), None, None);
        (self.recap, self.recap_sent, self.earlier_tool) = (None, vec![], None);
        self.recall = crate::recall::enabled();
        self.mapped = resume.is_some(); // a new conversation's first message gets the map
        let text = match &resume {
            Some(id) => format!("── resumed session {} ──", id.chars().take(8).collect::<String>()),
            None => "── new conversation ──".to_string(),
        };
        // the conversation left behind's last reply too: a retry of the next one's first message went back to it (a resumed
        // one gets its own back from its recordings, `heard_before`)
        (self.session_id, self.last_assistant) = (None, None);
        if let Some(id) = resume {
            self.resume(&id);
        }
        // a notice also closes the old process's cost: the next one reports from $0
        Ok(self.record(json!({"type": "harness_notice", "text": text, "error": false})))
    }

    /// `--escalate MODEL[:EFFORT]`: fix rounds after failed tests run on MODEL (with `--provider`: on claude).
    pub fn set_escalate(&mut self, model: String, effort: String) {
        self.escalate = Some((model, effort));
    }

    /// A model the user picked (the /model picker, the app's): the lane's cascade to a stronger model no longer applies.
    /// Before 0.1.141 an own-loop model picked in a tiny repo (the "small" lane) had every reply that changed no file, an
    /// answer to a question too, done again on Opus.
    pub fn picked(&mut self) {
        self.escalate = None;
    }

    /// Where the run goes after a failed check or a cheap model giving up (None: nowhere).
    #[cfg(test)]
    pub fn escalation(&self) -> Option<&(String, String)> {
        self.escalate.as_ref()
    }

    /// Nothing in flight: every run has ended and no message is waiting.
    pub fn idle(&self) -> bool {
        // after the last background command ends, claude takes a moment to start the turn it wakes up for
        let settled = self.tasks_done.is_none_or(|t| t.elapsed().as_secs() >= 5);
        self.runs.is_empty() && !self.verifying && self.held.is_empty() && self.tasks.is_empty() && settled
    }

    /// Asks claude to stop the current run; the process stays up and keeps its cache.
    /// The user's answer to the oldest permission question. `always`: allow this tool for the rest of the session.
    pub fn answer(&mut self, allow: bool, always: bool) -> Option<(f64, Value)> {
        let req = self.pending.pop_front()?;
        let tool = req["request"]["tool_name"].as_str().unwrap_or_default().to_string();
        // a page's question: the page keeps what "always" covers there, a site or presses like this one (browse.rs)
        let page = !req["request"]["page"].is_null();
        if page && allow && always {
            self.desk.answered(req["request_id"].as_str().unwrap_or_default(), true, true);
        }
        let always = always && !page;
        // nor a destructive command (`risky` set in `poll`): always for a force push would have let every later one past
        // the question for the session (design review 13)
        let notice = req["request"]["notice"].is_string();
        let always = allow && always && !notice && req["request"]["from_text"] != true && req["request"]["outside"] != true && req["request"]["handoff"] != true
            && req["request"]["risky"].is_null();
        // Firecrawl: the user was told now, and their answer holds from here on, as the switch in Settings would
        let unsaved = if notice { crate::keep_setting(crate::firecrawl::file(), Some(if allow { "on" } else { "off" })).err() } else { None };
        if always {
            let key = always_key(&req);
            self.crew.tell_all(|| crate::team::Word::Allowed(key.clone()));
            self.allowed.insert(key);
        }
        // an approved plan leaves plan mode: edits go ahead, commands still ask
        let leave_plan = (allow && tool == "ExitPlanMode").then(|| json!([{"type": "setMode", "mode": "acceptEdits", "destination": "session"}]));
        if leave_plan.is_some() {
            self.permission_mode = "acceptEdits".into();
        }
        self.respond(&req, allow, leave_plan);
        // the questions that waited behind it and an "always" covers: answered with it, as the same call after it would be
        // (review 43: "a" on `go test`, and the next question was `go test`)
        let mut also = vec![];
        if always || notice {
            let covered: Vec<usize> = (0..self.pending.len()).filter(|i| {
                let r = &self.pending[*i];
                if notice || r["request"]["notice"].is_string() {
                    return notice && r["request"]["notice"].is_string();
                }
                self.allowed.contains(&always_key(r)) && ["from_text", "outside", "handoff"].iter().all(|k| r["request"][*k] != true) && r["request"]["risky"].is_null()
            }).collect();
            for i in covered.into_iter().rev() {
                if let Some(r) = self.pending.remove(i) {
                    self.respond(&r, allow, None);
                    also.insert(0, i + 1);
                }
            }
        }
        let mut e = json!({"type": "harness_permission_done", "tool": tool, "allow": allow, "always": always, "mode": self.permission_mode});
        if !also.is_empty() {
            e["also"] = json!(also);
        }
        if let Some(why) = unsaved {
            e["unsaved"] = json!(format!("{why:#}"));
        }
        Some(self.record(e))
    }

    /// The user's choice for each of the questions of the oldest request (AskUserQuestion), in their order: claude reads them
    /// from the call's input, each under its question's words. One not answered (an empty text) is left out.
    pub fn answer_choices(&mut self, said: &[String]) -> Option<(f64, Value)> {
        let r = &mut self.pending.front_mut().filter(|r| r["request"]["tool_name"] == "AskUserQuestion")?["request"]["input"];
        let answers: serde_json::Map<String, Value> = r["questions"].as_array()?.iter().zip(said)
            .filter_map(|(q, a)| Some((q["question"].as_str()?.to_string(), json!(a.trim())))).filter(|(_, a)| a != "").collect();
        r["answers"] = answers.into();
        self.answer(true, false)
    }

    /// A call an automation's run could not make, in the user's words: the command, the file, the question.
    fn leave_out(&mut self, req: &Value) {
        let (tool, input) = (req["request"]["tool_name"].as_str().unwrap_or_default(), &req["request"]["input"]);
        let text = |k: &str| input[k].as_str().map(|t| crate::session::shown(t, 200)).filter(|t| !t.is_empty());
        let what = text("command").or_else(|| text("file_path").or_else(|| text("path")).map(|p| format!("edit {p}")))
            .or_else(|| input["questions"][0]["question"].as_str().map(|q| crate::session::shown(q, 200))).unwrap_or_else(|| own_tool(tool).to_string());
        if tool != "ExitPlanMode" && !self.left_out.contains(&what) && self.left_out.len() < 20 {
            self.left_out.push(what);
        }
    }

    fn respond(&mut self, req: &Value, allow: bool, permissions: Option<Value>) {
        // the page's own question, not the agent's: its answer goes to the page
        if !req["request"]["page"].is_null() {
            return self.desk.answered(req["request_id"].as_str().unwrap_or_default(), allow, false);
        }
        // a helper's question (team.rs)
        if let Some(h) = req["request"]["helper"].as_str() {
            let id = req["request_id"].as_str().and_then(|i| i.strip_prefix(h)?.strip_prefix('/')).unwrap_or_default().to_string();
            self.crew.tell(h, crate::team::Word::Answer { id, allow, input: req["request"]["input"].clone() });
            return;
        }
        // an allowed lean bash command may move its shell (`cd`): the next question is read from where it went
        if allow && self.provider.is_none() && req["request"]["tool_name"] == "mcp__lean__bash" {
            self.shell_dir = self.risky(req).1;
        }
        let mut answer = if allow {
            json!({"behavior": "allow", "updatedInput": req["request"]["input"]})
        } else if self.alone.is_some() {
            json!({"behavior": "deny", "message": format!("The user did not let this automation do that, and nobody is here to approve it ({}). Do not work around it: leave it out and do the rest; tazuna lists it for the user.", req["request"]["why"].as_str().unwrap_or("not allowed"))})
        } else if self.mode == "headless" {
            json!({"behavior": "deny", "message": "No user is present in this run, so nobody can answer or approve this. Decide with your best judgment and continue."})
        } else {
            json!({"behavior": "deny", "message": "The user declined this. Ask what they want instead, or try another way."})
        };
        if let Some(p) = permissions {
            answer["updatedPermissions"] = p;
        }
        let line = json!({"type": "control_response", "response": {"subtype": "success", "request_id": req["request_id"], "response": answer}});
        if let Some(stdin) = self.stdin.as_mut() {
            let _ = writeln!(stdin, "{line}").and_then(|_| stdin.flush());
        }
    }

    /// Why a question is about something auto asks about too (risky.rs), a destructive command or a change to one of three
    /// places (`kept`), and where a command leaves claude's lean bash; (None, _) for other tools. claude's own Bash goes back to the project when a `cd` leaves it (its CLI),
    /// so it is read from there: within the project that only errs towards asking.
    fn risky(&self, req: &Value) -> (Option<String>, Option<PathBuf>) {
        let r = &req["request"];
        let tool = r["tool_name"].as_str().unwrap_or_default();
        if always_scope(tool) != "this command" {
            let why = edited(tool, &r["input"]).into_iter().flatten().find_map(|p| crate::risky::kept(&self.cwd.join(p)));
            return (why.map(String::from), self.shell_dir.clone());
        }
        let start = if tool == "mcp__lean__bash" { self.shell_dir.clone() } else { Some(self.cwd.clone()) };
        crate::risky::scan(r["input"]["command"].as_str().unwrap_or_default(), &self.cwd, &self.add_dirs, start.as_deref())
    }

    /// tazuna answers claude's question itself: in full anything, in auto anything but a destructive command (`safe`: not
    /// one); never the user's own questions (AskUserQuestion) or a plan to approve. The own loop asks only what it
    /// decided to (engine.rs `permit`, which knows where its shell is). The caller leaves out calls written as text and
    /// handed-over turns.
    fn auto_allows(&self, req: &Value, safe: bool) -> bool {
        let tool = req["request"]["tool_name"].as_str().unwrap_or_default();
        let mine = matches!(self.permission_mode.as_str(), "bypassPermissions") || (self.permission_mode == "auto" && safe);
        // a trusted side chat's commands, on either loop (`side_trust`)
        let side = self.side_trust && safe && self.permission_mode == "plan" && always_scope(tool) == "this command";
        (mine && self.provider.is_none() || side) && !matches!(tool, "AskUserQuestion" | "ExitPlanMode")
    }

    /// The questions waiting when the mode changes, answered where the new mode would not have asked them: in full each
    /// one, in auto each but a destructive command (risky.rs); the user's own questions, calls written as text and a plan
    /// to approve still wait. From the front, up to the first that still asks (the screen shows the front one). Switching
    /// to full left "allow bash?" on screen, waiting for a yes full would have given (the user, 2026-11-24).
    pub fn answer_for_mode(&mut self) -> Vec<(f64, Value)> {
        let mut out = vec![];
        while let Some(req) = self.pending.front() {
            let r = &req["request"];
            let tool = r["tool_name"].as_str().unwrap_or_default().to_string();
            let theirs = !matches!(tool.as_str(), "AskUserQuestion" | "ExitPlanMode") && r["from_text"] != true && r["notice"].is_null();
            // (a page's: full lets it work on any site; nobody but the user signs in)
            let page = r["page"]["kind"].as_str();
            let free = theirs && match self.permission_mode.as_str() {
                "bypassPermissions" => page != Some("login"),
                "auto" => page.is_none() && r["outside"] != true && self.risky(req).0.is_none(),
                _ => false,
            };
            if !free {
                break;
            }
            let req = self.pending.pop_front().expect("the front, read above");
            self.respond(&req, true, None);
            out.push(self.record(json!({"type": "harness_permission_done", "tool": tool, "allow": true, "always": false, "mode": self.permission_mode})));
        }
        out
    }

    /// Switches the permission mode (also mid-run). Before the process starts it only sets the starting mode.
    pub fn set_mode(&mut self, mode: &str) -> (f64, Value) {
        self.reviewer = mode == "review";
        let shown = mode;
        let mode = if self.reviewer { "acceptEdits" } else { mode };
        self.permission_mode = mode.to_string();
        self.crew.tell_all(|| crate::team::Word::Mode(mode.to_string()));
        // auto is tazuna's: claude runs as acceptEdits under it (`turn_mode`), the own loop knows it by name
        let mode = if mode == "auto" && self.provider.is_none() { "acceptEdits" } else { mode };
        // a handed-over turn keeps its own (`turn_mode`): the session's applies to the process `hand_back` starts anew
        if self.handoff.is_none() && let Some(stdin) = self.stdin.as_mut() {
            self.requests_sent += 1;
            let req = json!({"type": "control_request", "request_id": format!("mode-{}", self.requests_sent), "request": {"subtype": "set_permission_mode", "mode": mode}});
            let _ = writeln!(stdin, "{req}").and_then(|_| stdin.flush());
        }
        self.record(json!({"type": "harness_mode", "mode": shown}))
    }

    /// The reviewer's answer to the oldest question, if it is still request `id`: allowed with `input` (the command in its
    /// sandbox), or refused with `why`. None: the question was answered meanwhile.
    #[inline(never)]
    pub fn answer_reviewed(&mut self, id: &str, command: &str, allow: bool, input: Value, why: &str) -> Option<(f64, Value)> {
        // the own loop's request ids start again at perm-1 in every engine process: a verdict on an earlier process's
        // question must not answer a later one with the same id (a hand-off's, above all: review mode never answers there)
        let front = self.pending.front()?;
        if self.handing_off() || front["request_id"].as_str() != Some(id) || front["request"]["input"]["command"].as_str().unwrap_or_default() != command {
            return None;
        }
        let req = self.pending.pop_front()?;
        let answer = if allow {
            json!({"behavior": "allow", "updatedInput": input})
        } else {
            json!({"behavior": "deny", "message": format!("tazuna's reviewer refused this: {why}. Do it another way, or ask the user.")})
        };
        let line = json!({"type": "control_response", "response": {"subtype": "success", "request_id": req["request_id"], "response": answer}});
        if let Some(stdin) = self.stdin.as_mut() {
            let _ = writeln!(stdin, "{line}").and_then(|_| stdin.flush());
        }
        Some(self.record(json!({"type": "harness_permission_done", "tool": req["request"]["tool_name"], "allow": allow, "always": false, "mode": self.permission_mode})))
    }

    /// Rewinds to just before the user message `checkpoints[i]`: the file changes made since (`files`, claude's
    /// `rewind_files`) and/or the conversation from there on (`conversation`: claude resumes at the last reply before
    /// it, in a forked session). Only while idle and on claude; the own loop keeps no checkpoints.
    pub fn rewind(&mut self, i: usize, files: bool, conversation: bool) -> Result<(f64, Value)> {
        // the own loop keeps where each typed message begins in its saved history (the conversation goes back by that), but
        // no file checkpoints: the desktop puts files back from tazuna's own turn snapshots
        if self.provider.is_some() && files {
            bail!("the own loop (--provider) can rewind the conversation, not files: claude keeps the file checkpoints");
        }
        if !self.idle() {
            bail!("wait until the run has finished (or stop it with esc), then rewind");
        }
        let cp = self.checkpoints.get(i).cloned().context("no such message")?;
        if files && cp.uuid.is_empty() {
            bail!("this conversation's recordings lack what claude calls that message, so its files can't go back: c takes the conversation back alone");
        }
        if files {
            if self.child.is_none() {
                self.spawn()?;
            }
            let stdin = self.stdin.as_mut().context("claude stdin closed")?;
            // a dry run first: its answer names the files (the real rewind's answer does not)
            for (dry, tag) in [(true, "rewind-dry"), (false, "rewind")] {
                self.requests_sent += 1;
                let req = json!({"type": "control_request", "request_id": format!("{tag}-{}", self.requests_sent),
                    "request": {"subtype": "rewind_files", "user_message_id": cp.uuid, "dry_run": dry}});
                writeln!(stdin, "{req}")?;
                stdin.flush()?;
            }
        }
        // a message it goes back before carried a picked conversation's summary: the conversation holds it no more, so the
        // hand-offs leave it out (`heard`; the edited message takes it again, `back_before`)
        let gone = if conversation { self.checkpoints[i..].iter().map(|c| usize::from(c.recap.is_some()) + usize::from(!c.chats.is_empty())).sum() } else { 0 };
        if conversation {
            self.checkpoints.truncate(i);
            self.before_here = cp.place.map_or(self.before_here, |p| p.0);
            self.plan = Default::default();
            self.back_before(&cp);
            if let Some(j) = self.conv.iter().rposition(|c| c.0 == cp.text) {
                self.conv.truncate(j);
            }
            if !files {
                self.resume_before();
            } // with files: once claude has answered the file rewind (its checkpoints live in that process)
        }
        let what = match (files, conversation) {
            (true, true) => "files and conversation",
            (true, false) => "files",
            _ => "conversation",
        };
        // `q`: the message in full, which the chat's exchanges go back to before (`heard`)
        let q = if conversation { json!(cp.text) } else { Value::Null };
        let mut e = json!({"type": "harness_notice", "text": format!("── rewound {what} to before: {} ──", crate::session::shown(&cp.text, 60)), "error": false, "q": q});
        if gone > 0 {
            e["recap_gone"] = json!(gone);
        }
        Ok(self.record(e))
    }

    /// The window's Retry (main.rs app_retry): the last message, whose turn ended without an answer, sent again, its
    /// images too, with no second copy of it in the history or the transcript (it was there twice, the failed try between).
    /// The conversation goes back to before it as "edit from here" does (claude at the reply before it, in a fork; the own
    /// loop's history cut before it); the new session continues the old one, so the lists keep one conversation. Records
    /// `harness_retry`, which takes the failed try off the screen (Session::apply).
    #[inline(never)]
    pub fn retry(&mut self, text: &str) -> Result<(f64, Value)> {
        if !self.idle() {
            bail!("wait until the run has finished (or stop it), then retry");
        }
        // its checkpoint: a message this process sent to the model (one handed to the agent in a turn of its own has none: the
        // history could not go back before it). One from before the window opened the conversation is not it: the own loop's
        // last point may be an earlier message with the same words, answered since ("go on" twice, review 55)
        let cp = self.checkpoints.last().filter(|c| !c.reopened && c.text == text).cloned();
        // the conversation opened again after a crash or a quit: every message in it is from before (the button said "cannot be
        // sent again from here", review 46). Claude goes back to the reply before it; the own loop, whose history has no
        // unanswered message and names none of these, takes it after the steps of the first try
        let (before, images) = self.last_heard.clone().filter(|h| h.0 == text).map_or((None, false), |h| (h.1, h.2));
        let again = self.checkpoints.iter().all(|c| c.reopened) && self.session_id.is_some() && self.profile != Profile::Chat;
        let cp = cp.or_else(|| (again && self.provider.is_none()).then(|| Checkpoint { uuid: String::new(), text: text.to_string(), before, carry: vec![], attach: images, epoch: self.switches, recap: None, chats: vec![], continued: true, reopened: true, place: None }));
        if cp.is_none() && !again {
            bail!("that message cannot be sent again from here (it was handed to the agent): send it again");
        }
        self.within_cap()?;
        if again {
            // on screen since before, sent from here now
            self.before_here = self.before_here.saturating_sub(1);
        }
        if let Some(cp) = &cp {
            // (its own alone: one that claude's recordings give no reply before has none)
            self.checkpoints.pop_if(|c| c.text == text && (!c.reopened || c.before == cp.before));
            self.back_before(cp);
            self.resume_before();
        }
        let attach = cp.map_or(images, |c| c.attach);
        // its message stays in `conv`, unanswered, for this try's answer
        self.start_run(text, attach, None, true)?;
        let e = self.record(json!({"type": "harness_retry"}));
        let notes = self.recap_notes();
        self.outbox.extend(notes);
        Ok(e)
    }

    /// Back to before message `cp` (an edit from it, a retry of it), for the next spawn (`resume_before`). One of this
    /// session's: claude at the reply before it, the own loop's history cut before it, in a fork. One from before a switch to
    /// a model that could not take the history: that history is not this session's, so a fresh session, the conversation
    /// before it carried as text (a Claude reply's id went to the own loop as `--resume-before`, review 12). Either way the
    /// next session continues this one. A reopened conversation whose recordings lack the reply before it: the session as
    /// it is, said on screen, since a fresh one would lose the conversation to the model.
    #[inline(never)]
    fn back_before(&mut self, cp: &Checkpoint) {
        let fresh = cp.epoch != self.switches;
        let back = match (fresh, self.provider.is_some(), &cp.before) {
            (true, _, _) => Back::Fresh,
            (false, true, _) => Back::At(cp.uuid.clone()),
            (false, false, Some(at)) => Back::At(at.clone()),
            (false, false, None) if cp.continued => Back::Whole,
            (false, false, None) => Back::Fresh,
        };
        let whole = back == Back::Whole;
        self.pending_resume = Some(back);
        // back before a switch's first message: the next one carries the conversation before it again
        let upto = self.conv.iter().rposition(|c| c.0 == cp.text).unwrap_or(self.conv.len());
        self.carry = if fresh { carried(&self.conv[..upto]) } else { cp.carry.clone() };
        self.recap = cp.recap.clone();
        if whole {
            let n = self.record(json!({"type": "harness_info", "text": "this conversation's recordings lack the reply before that message: Claude goes on with all of it, the earlier try included"}));
            self.outbox.push(n);
        } else if let Some(id) = self.session_id.clone() {
            self.continue_from(id);
        }
    }

    /// The next session continues `id` (`continues`, `earlier`).
    fn continue_from(&mut self, id: String) {
        if self.earlier.last() != Some(&id) {
            self.earlier.push(id.clone());
        }
        self.continues = Some(id);
    }

    /// The points a conversation opened again can go back to (`/rewind`, the window's Edit and Fork): its typed messages as
    /// its recordings have them, once they were read back (`heard_before`). Until 0.17 only a message sent from this process
    /// had one, so looking at another conversation and coming back took Edit and Fork off every message, and a fork from an
    /// earlier message kept all that came after it (review 55).
    ///
    /// Claude goes back to the reply before a message, where the session it goes on in has that reply; the own loop's saved
    /// history says where each message begins. A message neither knows gets no point.
    pub fn reopened(&mut self) {
        let Reopening { heard, session, .. } = std::mem::take(&mut self.reopening);
        self.before_here = heard.len();
        let Some(id) = self.session_id.clone() else { return };
        let point = |i: usize, uuid: String, carry| {
            let h: &Heard = &heard[i];
            Checkpoint { uuid, text: h.text.clone(), before: h.before.clone(), carry, attach: h.images, epoch: self.switches, recap: h.recap.clone(), chats: h.chats.clone(), continued: true, reopened: true,
                place: Some((i, heard[..i].iter().filter(|x| x.text == h.text).count())) }
        };
        let mut points = vec![];
        if self.provider.is_some() {
            let mut next = 0;
            for p in crate::engine::points(&id) {
                // its words end what went to the model (a map of the repository or the exchanges before a switch went first)
                let Some(i) = (next..heard.len()).find(|&i| p.words.trim_end().ends_with(heard[i].text.trim_end())) else { continue };
                // the first of a session that a switch began: the exchanges before it go with it again
                let carry = if p.first && i > 0 { carried(&self.conv[..self.conv.iter().position(|c| c.0 == heard[i].text).unwrap_or(0)]) } else { vec![] };
                points.push(point(i, p.id, carry));
                next = i + 1;
            }
        } else {
            let here = session.is_some() && session == self.session_id;
            for (i, h) in heard.iter().enumerate() {
                if here && h.before.is_some() {
                    points.push(point(i, h.uuid.clone(), vec![]));
                } else if i == 0 {
                    // nothing before it: a fresh session
                    points.push(Checkpoint { before: None, continued: false, ..point(i, h.uuid.clone(), vec![]) });
                }
            }
        }
        self.checkpoints = points;
    }

    /// Every earlier session the conversation continues from, oldest first (the view's `earlier_sessions`).
    pub fn earlier_sessions(&self) -> &[String] {
        &self.earlier
    }

    /// A conversation resumed (main.rs restart_session): the sessions it continues from, oldest first.
    pub fn set_earlier(&mut self, ids: &[String]) {
        self.earlier = ids.to_vec();
    }

    /// Ends the process so the next message resumes the conversation where `pending_resume` says: at a reply, fresh, or
    /// the whole session again.
    fn resume_before(&mut self) {
        let Some(before) = self.pending_resume.take() else { return };
        self.end_child();
        match before {
            Back::At(at) => {
                // the reply it resumes at is the last one again: a message sent next goes back there (a second retry, an
                // edit of it); Fresh started the next session with nothing (review 12)
                self.last_assistant = self.provider.is_none().then(|| at.clone());
                self.resume_at = Some(at);
            }
            Back::Fresh => (self.session_id, self.last_assistant, self.mapped) = (None, None, false),
            Back::Whole => {} // the next spawn resumes `session_id` as it is
        }
    }

    /// What the explore tool's answers cost so far (`--explorer MODEL@URL`; claude's own figure does not include them).
    pub fn explorer_cost(&self) -> f64 {
        std::fs::read_to_string(&self.explorer_costs).unwrap_or_default().lines().filter_map(|l| l.trim().parse::<f64>().ok()).sum()
    }

    /// Asks claude for the latest output of shell and Monitor tasks still running, and once more right after one ends
    /// (subagents have no output to read). The answers arrive through `poll`.
    pub fn read_task_outputs(&mut self) {
        let ids: Vec<String> = self.bg.iter()
            .filter(|t| t.kind != "local_agent" && t.ended.map_or(true, |e| e.elapsed() < Duration::from_secs(3)))
            .map(|t| t.id.clone()).collect();
        let Some(stdin) = self.stdin.as_mut() else { return };
        for id in ids {
            self.requests_sent += 1;
            let req = json!({"type": "control_request", "request_id": format!("out-{}-{id}", self.requests_sent), "request": {"subtype": "get_task_output", "task_id": id}});
            let _ = writeln!(stdin, "{req}").and_then(|_| stdin.flush());
        }
    }

    /// Stops one background task (claude's `stop_task`); the run and other tasks go on.
    pub fn stop_task(&mut self, id: &str) -> Option<(f64, Value)> {
        // (one tazuna runs: team.rs)
        if self.crew.tell(id, crate::team::Word::Stop) {
            return Some(self.record(json!({"type": "harness_task_stop", "task": id})));
        }
        let stdin = self.stdin.as_mut()?;
        self.requests_sent += 1;
        // the task's id in the request's, for claude's answer (a refusal is said: `poll`)
        let req = json!({"type": "control_request", "request_id": format!("stop-{}-{id}", self.requests_sent), "request": {"subtype": "stop_task", "task_id": id}});
        writeln!(stdin, "{req}").and_then(|_| stdin.flush()).ok()?;
        // the subagent says "stopped by you" once claude reports it stopped (subagents.rs)
        Some(self.record(json!({"type": "harness_task_stop", "task": id})))
    }

    /// Ends a helper that is over (team.rs), and with it what it still runs in the background, a server or a watcher: an agent
    /// that is killed leaves that on its port with nobody who knows of it. claude says a command is stopped before it is, and
    /// the own loop ends what it started as it ends itself, so both get a moment to end by themselves.
    pub fn finish(&mut self) {
        let running: Vec<String> = self.tasks.keys().cloned().collect();
        if running.is_empty() && !self.own_engine {
            return;
        }
        for id in &running {
            self.stop_task(id);
        }
        let begun = Instant::now();
        let within = |ms| begun.elapsed() < std::time::Duration::from_millis(ms);
        while !self.tasks.is_empty() && self.child.is_some() && within(1000) {
            self.poll();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        self.stdin = None;
        // (shorter than the lead waits for it as it goes itself: `drop`)
        while self.child.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None))) && within(1800) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// The user's stop (esc, ctrl-c in the terminal): `interrupt`, and the messages typed behind the run that the agent has
    /// not taken yet come back (`harness_unqueued`, into the box) instead of each starting a turn once the stop ends the
    /// run, as the window's Stop gives back its queue (design review 13). They are in the agent's queue (claude's and the own
    /// loop's), cancelled with the stop (`cancel_queued`) and given back by its answer (`poll`); what waits here meanwhile (a
    /// check runs, a hand-off is under way) at once. One the agent has folded into the running turn already (`isReplay`) is no
    /// longer queued: it stays with that turn.
    pub fn stop(&mut self) -> Option<(f64, Value)> {
        // the messages waiting here, and the hand-offs the user typed (/agent); one a chat asked for stays
        // (the messages were drawn as queued: `queued`, so the screen takes them from there and from nowhere else)
        self.give_back_held();
        // a second stop kills the process (`interrupt`), and claude's queue goes with it
        if self.interrupting.is_some() {
            for t in self.drop_queued() {
                self.give_back(&t, t.clone(), false);
            }
        }
        // claude without cancel_queued runs its queue after the stop, as before (nothing is said to come back)
        let cancel = self.cancel_queued;
        if cancel && self.interrupting.is_none() {
            self.stop_wait = self.runs.front().map(|r| r.prompt.clone());
        }
        self.interrupt_with(cancel)
    }

    /// The messages waiting here that the user typed go back to the box.
    fn give_back_held(&mut self) {
        let mut back: Vec<(String, String, bool)> = vec![];
        self.held.retain(|h| match &h.2 {
            None => !{ back.push((h.0.clone(), h.0.clone(), true)); true },
            Some((_, line)) if *line == HANDOFF_SENT => !{ back.push((h.0.clone(), format!("/agent {}", h.0), false)); true },
            Some(_) => true,
        });
        for (text, draft, queued) in back {
            self.give_back(&text, draft, queued);
        }
    }

    /// tazuna closes: the run at work is stopped and logged (its conversation was in no list when this was its first, and
    /// its cost in no total), and what was not sent is recorded for when the conversation is opened again (session.rs
    /// `unsent`): the messages behind the run, then `draft`, the box's text.
    pub fn leave(&mut self, draft: &str) {
        if self.left.is_some() {
            return;
        }
        self.left = Some(!self.runs.is_empty());
        // a check or a type check's first reading at work does not outlive the conversation
        self.checks.stop();
        self.checks.may_run();
        let mut unsent: Vec<String> = vec![];
        self.unanswered = self.runs.front().filter(|r| r.unanswered() && !is_command(&r.prompt)).map(|r| r.prompt.clone());
        if !self.runs.is_empty() || !self.held.is_empty() {
            let logged = self.logs.len();
            // (one stopped just before is on its way to say what it cost: a second stop would kill it first)
            if self.interrupting.is_none() {
                let _ = self.stop();
            }
            self.held.clear(); // a chat's hand-off: nothing starts now
            // its result, for the cost
            let until = Instant::now() + std::time::Duration::from_millis(500);
            loop {
                unsent.extend(self.poll().iter().filter(|(_, e)| e["type"] == "harness_unqueued")
                    .filter_map(|(_, e)| e["draft"].as_str().or(e["text"].as_str()).map(String::from)));
                if self.runs.is_empty() || self.logs.len() > logged || Instant::now() >= until {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            if self.logs.len() == logged && let Some(mut run) = self.runs.pop_front() {
                run.interrupted();
                let line = run.cut(self.elapsed_ms(), &self.meta());
                self.log(line);
            }
            // claude's own queue, where it did not give it back
            unsent.extend(self.runs.drain(..).map(|r| r.prompt));
            self.note_open();
        }
        self.unsent = unsent.len();
        unsent.extend(Some(draft).filter(|d| !d.trim().is_empty()).map(String::from));
        if !unsent.is_empty() || self.unanswered.is_some() {
            self.record(json!({"type": "harness_left", "unsent": unsent, "unanswered": self.unanswered}));
        }
    }

    /// The front run's row in `open/` (runlog.rs `OpenRun`), once the conversation has an id to be found by.
    fn note_open(&mut self) {
        if self.quiet() {
            return;
        }
        let line = self.runs.front().filter(|r| !is_command(&r.prompt) && self.session_id().is_some()).map(|r| r.cut(self.elapsed_ms(), &self.meta()));
        // the conversation in the name (its session, and the one it continues): another process reads it there (`at_work`)
        let ids = self.session_id().into_iter().chain(self.continues.as_deref()).map(|id| format!("@{id}")).collect::<String>();
        self.open_run.set(&self.runs_log.with_file_name("open").join(format!("{}{ids}.json", self.stem())), line);
    }

    /// The recording's name, this process's own.
    fn stem(&self) -> String {
        self.rec_path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// What became of this conversation in another tazuna process, looked up while nothing runs here (continuity.rs): the
    /// run log's length and the names in `open/`, and the log's new lines only where there are some.
    pub fn elsewhere(&mut self) -> Elsewhere {
        if !self.idle() || self.fork_next || self.quiet() {
            return Elsewhere::Nothing;
        }
        let Some(id) = self.conversation_id().map(String::from) else { return Elsewhere::Nothing };
        if self.cut_there.is_some() && crate::runlog::newer(&self.runs_log, self.log_seen, &id, &self.rec_path).0 > 0 {
            self.cut_there = None; // that reply has ended
        }
        if self.at_work_elsewhere() {
            return Elsewhere::AtWork;
        }
        match crate::runlog::newer(&self.runs_log, self.log_seen, &id, &self.rec_path) {
            (0, end) => {
                self.log_seen = end;
                Elsewhere::Nothing
            }
            (n, _) => Elsewhere::Turns(n),
        }
    }

    /// Another tazuna process works on this conversation right now.
    pub fn at_work_elsewhere(&self) -> bool {
        let open = self.runs_log.with_file_name("open");
        self.conversation_id().is_some_and(|id| crate::runlog::at_work(&open, id, &self.stem())
            || self.cut_there.as_ref().is_some_and(|rec| {
                std::fs::metadata(rec).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().map_or(true, |d| d < CUT_THERE))
                    && crate::runlog::held(&open, id, &self.stem())
            }))
    }

    /// tazuna's data folder as this conversation has it (its run log's), and the folder it works in.
    pub fn places(&self) -> (&Path, &Path) {
        (self.runs_log.parent().unwrap_or(Path::new("")), &self.cwd)
    }

    /// The conversation here knows all the run log has of it now.
    pub fn seen_elsewhere(&mut self) {
        self.log_seen = std::fs::metadata(&self.runs_log).map_or(0, |m| m.len());
    }

    /// The messages queued behind the run in front, taken out before a restart drops claude's queue: never run, so not
    /// logged as runs, and not points to go back to.
    fn drop_queued(&mut self) -> Vec<String> {
        let gone: Vec<String> = self.runs.drain(1.min(self.runs.len())..).map(|r| r.prompt).collect();
        for text in &gone {
            if let Some(i) = self.checkpoints.iter().rposition(|c| c.text == *text) {
                self.checkpoints.remove(i);
            }
        }
        gone
    }

    /// The messages claude has not taken yet, out of the runs (`drop_queued` for those alone).
    fn drop_waiting(&mut self) -> Vec<String> {
        let mut gone = if self.runs.iter().any(|r| r.waiting) { self.drop_queued() } else { return vec![] };
        // the one whose turn was about to begin
        if let Some(run) = self.runs.pop_front_if(|r| r.waiting) {
            if let Some(i) = self.checkpoints.iter().rposition(|c| c.text == run.prompt) {
                self.checkpoints.remove(i);
            }
            gone.insert(0, run.prompt);
        }
        gone
    }

    /// A queued message that will not run goes back to the box: `text` as the screen shows it, `draft` as the box takes it
    /// ("/agent …" for a hand-off).
    fn give_back(&mut self, text: &str, draft: String, queued: bool) {
        let mut e = json!({"type": "harness_unqueued", "text": text});
        if draft != text {
            e["draft"] = json!(draft);
        }
        if queued {
            e["queued"] = json!(true);
        }
        let e = self.record(e);
        self.outbox.push(e);
    }

    pub fn interrupt(&mut self) -> Option<(f64, Value)> {
        self.interrupt_with(false)
    }

    fn interrupt_with(&mut self, cancel_queued: bool) -> Option<(f64, Value)> {
        let lag = self.clicked_w.take().map(|c| wall_now().saturating_sub(c));
        // a message that waits for the plan's next window, with nothing at work, is not sent: back in the box
        if self.runs.is_empty() && !self.verifying && self.paused.is_some() {
            self.give_back_held();
            return None;
        }
        // nothing runs: nothing to stop. A stop sent then stayed marked as waiting for its answer, and the next run was
        // killed as "the model did not respond" a moment after it began (review 16: a Retry after a model change)
        if self.idle() && self.pending.is_empty() {
            return None;
        }
        self.desk.over();
        self.crew.tell_all(|| crate::team::Word::Stop);
        // a stop also answers open questions: no
        while let Some(req) = self.pending.pop_front() {
            self.respond(&req, false, None);
            let e = self.record(json!({"type": "harness_permission_done", "tool": req["request"]["tool_name"], "allow": false, "stop": true, "mode": self.permission_mode}));
            self.outbox.push(e);
        }
        if self.verifying {
            // claude is idle while the checks run: they are what stops
            self.runs.front_mut()?.interrupted();
            self.checks.stop();
            return Some(self.record(json!({"type": "harness_verify_cancel"})));
        }
        // a second esc or ctrl-c while the first waits for an answer: stop now. Each press sent the stop again and started
        // the 3 s wait over, so pressing on kept everything waiting (about 10 s on a free model, 2026-11-11)
        if self.interrupting.is_some() {
            return Some(self.kill_timed("stopped", lag));
        }
        let stdin = self.stdin.as_mut()?;
        self.interrupts_sent += 1;
        let mut req = json!({"type": "control_request", "request_id": format!("interrupt-{}", self.interrupts_sent), "request": {"subtype": "interrupt"}});
        if cancel_queued {
            req["request"]["cancel_queued"] = json!(true);
        }
        let sent = Instant::now();
        if writeln!(stdin, "{req}").and_then(|_| stdin.flush()).is_err() {
            return Some(self.kill_timed("stopped", lag));
        }
        let write_ms = sent.elapsed().as_millis() as u64;
        self.interrupting = Some(Instant::now());
        if let Some(run) = self.runs.front_mut() {
            run.interrupted();
        }
        let mut e = json!({"type": "harness_interrupt", "tazuna_stop": {"write_ms": write_ms}});
        if let Some(lag) = lag {
            e["tazuna_stop"]["lag_ms"] = json!(lag);
        }
        Some(self.record(e))
    }

    /// Last resort: kill the process (the next message resumes the session).
    #[inline(never)]
    fn kill(&mut self, why: &str) -> (f64, Value) {
        self.kill_timed(why, None)
    }

    /// `kill`, its notice timed (`tazuna_stop`): since the first stop went out, the click's way here (`lag_ms`, the
    /// window's Stop), killing the process and waiting for it to go, and tazuna's own part after that (`rest_ms`).
    fn kill_timed(&mut self, why: &str, lag: Option<u64>) -> (f64, Value) {
        let mut times = json!({});
        if let Some(t) = self.interrupting {
            times["since_ms"] = json!(t.elapsed().as_millis() as u64);
        }
        if let Some(lag) = lag {
            times["lag_ms"] = json!(lag);
        }
        self.crew.tell_all(|| crate::team::Word::End);
        let start = Instant::now();
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            times["kill_ms"] = json!(start.elapsed().as_millis() as u64);
            let _ = child.wait();
            times["wait_ms"] = json!(start.elapsed().as_millis() as u64);
        }
        let rest = Instant::now();
        self.stdin = None;
        let gone = Some(self.generation);
        self.settling.retain(|s| s.2 != gone);
        self.generation += 1;
        (self.interrupting, self.stop_wait) = (None, None);
        // its background commands went with it, and their end will never be reported (the old generation's messages are
        // dropped): a held hand-off waiting for them would wait forever
        self.tasks.clear();
        self.tasks_done = None;
        self.end_runs();
        // its subagents went too (the Session's list says so, `poll` sends it on)
        let end = self.record(json!({"type": "harness_tasks_end", "tazuna_w": wall_now()}));
        self.outbox.push(end);
        times["rest_ms"] = json!(rest.elapsed().as_millis() as u64);
        self.record(json!({"type": "harness_notice", "text": format!("{why}, send a message to continue"), "error": false, "tazuna_stop": times}))
    }

    /// A question taken back (its call is gone, or what it asked for is done): off the list.
    fn take_back(&mut self, id: &Value) -> Option<(f64, Value)> {
        let at = self.pending.iter().position(|p| p["request_id"] == *id && !id.is_null())?;
        self.pending.remove(at);
        Some(self.record(json!({"type": "harness_permission_gone", "at": at})))
    }

    /// Whether the agent has the page in the window's work panel: an agent in the window's own conversation, with the user
    /// there to answer.
    fn browses(&self) -> bool {
        self.page && self.alone.is_none() && self.mode != "headless" && self.profile != Profile::Chat
    }

    /// Whether the agent can have recordings listened to: the user picked who does (hear.rs). Not where nobody is there, nor
    /// in a turn a chat handed over.
    fn hears(&self) -> bool {
        self.alone.is_none() && self.handoff.is_none() && self.mode != "headless" && self.profile != Profile::Chat && crate::hear::chosen().is_some()
    }

    /// Whether it can have pictures looked at (see.rs): the user picked who does, and the model it runs on takes none or may not.
    /// Every Claude sees. A chat has it too: pictures are what is asked about there.
    fn looks(&self) -> bool {
        self.provider.is_some() && self.alone.is_none() && self.handoff.is_none() && self.mode != "headless" && crate::see::chosen().is_some() && self.sees() != Some(true)
    }

    /// Whether its model takes pictures (None: nobody says).
    fn sees(&self) -> Option<bool> {
        crate::see::sees(self.provider.as_ref().map(|p| (p.0.as_str(), p.1.as_str())), &self.model)
    }

    /// Its model sent a picture back while this tazuna ran: the window says so at the next one.
    pub fn sent_back(&self) -> bool {
        self.provider.as_ref().is_some_and(|p| crate::see::refused(&p.0, &self.model))
    }

    /// The engine's variables for that: the tool, and that no picture is to go to the model itself.
    fn eyes_env(&mut self, cmd: &mut Command) {
        for k in ["TAZUNA_EYES", "TAZUNA_BLIND"] { cmd.env_remove(k); }
        self.eyes = self.looks();
        if self.eyes {
            cmd.env("TAZUNA_EYES", "1");
            if self.sees() == Some(false) { cmd.env("TAZUNA_BLIND", "1"); }
        }
    }

    /// Whether it can have pictures, music or voices made: the user picked a model that does (make.rs). Where `hears` is, for the same reasons;
    /// not a helper of a `/build` (team.rs), whose cards nobody would see: its lead has them made.
    fn makes(&self) -> bool {
        self.helper.is_none() && self.alone.is_none() && self.handoff.is_none() && self.mode != "headless" && self.profile != Profile::Chat && !crate::make::on().is_empty()
    }

    /// Where the user's own pictures go, and how what becomes of them comes back here (`Msg::Page`). A conversation without a
    /// session gets a name of its own, as one with only a chat's answer does, so that it is listed and can be opened again.
    fn for_making(&mut self) -> (crate::make::Place, crate::make::Say) {
        if self.conversation_id().is_none() {
            self.continue_from(format!("chat-index-{}", new_uuid()));
        }
        let place = crate::make::Place { cwd: self.cwd.clone(), base: self.places().0.to_path_buf(), chat: self.conversation_id().unwrap_or_default().into() };
        let (tx, g) = (self.tx.clone(), self.generation);
        (place, std::sync::Arc::new(move |v| drop(tx.send((g, Msg::Page(v))))))
    }

    /// A line in the run log for what the user did without the agent, so that this process's recording is found again: at no
    /// cost (that has a line of its own, by who was paid).
    fn note_own(&mut self, said: &str, t: f64) {
        let Some(id) = self.conversation_id().map(String::from) else { return };
        let mut meta = self.meta();
        (meta["session_id"], meta["mode"], meta["verify"]) = (json!(id), json!("make"), json!("off"));
        let line = Run::chat(said, t).finish(Some(&json!({"type": "result", "subtype": "success", "is_error": false, "total_cost_usd": 0.0, "duration_ms": 0})), t, &meta, &self.cwd);
        self.append_log(&line);
        self.in_log = true;
        // (no agent has run on the model that was picked: without this, opened again it went on on another one)
        crate::continuity::keep_pick(self);
    }

    /// Pictures the user asks for at the message box (make.rs `own`): the message, their card, and the work begun.
    pub fn make_own(&mut self, cmd: &Value) -> Result<(f64, Value), String> {
        let (place, say) = self.for_making();
        let (made, work) = crate::make::own(cmd, place, say)?;
        let said = cmd["said"].as_str().or(cmd["words"].as_str()).unwrap_or_default();
        // (named, so that this part of the recording is known to be this conversation's)
        let e = json!({"type": "harness_make", "text": said, "made": made, "tazuna_session_id": self.conversation_id()});
        let (t, e) = self.record(e);
        self.note_own(said, t);
        std::thread::spawn(work);
        Ok((t, e))
    }

    /// Another round on a card, or what the user did with it: recorded, and in the run log if this process has no line there.
    pub fn make_again(&mut self, made: &Value, cmd: &Value) -> Result<(), String> {
        let (place, say) = self.for_making();
        std::thread::spawn(crate::make::again(made, cmd, place, say)?);
        self.keep_card(made);
        Ok(())
    }

    pub fn note_card(&mut self, made: &Value) -> (f64, Value) {
        self.keep_card(made);
        self.record_card(made)
    }

    fn record_card(&mut self, made: &Value) -> (f64, Value) {
        let e = json!({"type": "harness_made", "made": made, "tazuna_session_id": self.conversation_id()});
        self.record(e)
    }

    fn keep_card(&mut self, made: &Value) {
        if !self.in_log {
            let t = self.elapsed_ms();
            self.note_own(made["title"].as_str().unwrap_or("Pictures"), t);
        }
    }

    /// A task's event into the list the terminal shows (ctrl-b): claude's, or a helper's that tazuna runs (team.rs).
    fn task_said(&mut self, e: &Value) {
        let (Some("system"), Some(what), Some(id)) = (e["type"].as_str(), e["subtype"].as_str(), e["task_id"].as_str()) else { return };
        let at = self.bg.iter().position(|t| t.id == id);
        match (what, at.map(|i| &mut self.bg[i])) {
            ("task_started", t) => {
                // an agent continued with SendMessage starts again under its id: running again, not the ended
                // row it left (a resumed implementation agent worked for minutes with no sign of it, 2026-11-10)
                let call = e["tool_use_id"].as_str().map(|c| (c.to_string(), e["prompt"].as_str().unwrap_or_default().to_string()));
                if let Some(t) = t {
                    (t.status, t.started, t.ended, t.doing) = ("running".into(), Instant::now(), None, String::new());
                    if let Some(d) = e["description"].as_str().filter(|d| !d.is_empty()) {
                        t.description = d.to_string();
                    }
                    if let Some(c) = call.filter(|c| !t.calls.iter().any(|(id, _)| *id == c.0)) {
                        t.calls.push(c);
                    }
                } else {
                    self.bg.push(BgTask { id: id.to_string(), kind: e["task_type"].as_str().unwrap_or("task").to_string(),
                        description: e["description"].as_str().unwrap_or_default().to_string(), status: "running".into(),
                        started: Instant::now(), ended: None, output: String::new(),
                        agent: e["subagent_type"].as_str().unwrap_or_default().to_string(), tokens: 0, tools: 0, doing: String::new(),
                        calls: call.into_iter().collect() });
                }
            }
            ("task_progress", Some(t)) => {
                t.tokens = e["usage"]["total_tokens"].as_u64().unwrap_or(t.tokens);
                t.tools = e["usage"]["tool_uses"].as_u64().unwrap_or(t.tools);
                // (a helper's sums alone say no step)
                if let Some(d) = e["description"].as_str().filter(|d| !d.is_empty()) {
                    t.doing = d.to_string();
                }
            }
            ("task_updated", Some(t)) => if let Some(st) = e["patch"]["status"].as_str() {
                t.status = st.to_string();
                if st != "running" {
                    t.ended.get_or_insert_with(Instant::now);
                }
            },
            ("task_notification", Some(t)) => {
                t.status = e["status"].as_str().unwrap_or("ended").to_string();
                t.ended.get_or_insert_with(Instant::now);
            }
            _ => {}
        }
    }

    /// Whether this conversation has the plan and helpers now (not in a turn a chat handed over, which is another agent's).
    fn leads(&self) -> bool {
        self.led.is_some() && self.handoff.is_none() && self.profile != Profile::Chat && self.helper.is_none()
    }

    /// The project's or the user's own command by that name ("/build"): theirs goes first.
    pub fn has_own(&self, command: &str) -> bool {
        crate::behave::expand(&self.cwd, self.behave_scope(), command).is_some()
    }

    /// The helpers by the settings, for the model that leads now.
    fn made(&self) -> (crate::team::Team, Vec<String>) {
        let lead = crate::team::Who { model: self.model.clone(), effort: self.effort.clone(), name: crate::ui::model_short(&self.model).to_string(),
            route: self.provider.clone().map(|(u, k)| (u, k, self.price.clone().unwrap_or_default())) };
        let (all, any) = (std::cell::OnceCell::new(), self.data_any);
        crate::team::Team::new(&crate::team::Settings::read(), &lead, crate::team::native(self.profile, self.provider.is_none()), |model, route| {
            let cs = all.get_or_init(|| crate::app_catalog().unwrap_or_default());
            let c = match route {
                None => crate::models::claude_row(cs, model),
                Some((url, var)) => crate::app_model_choice(cs, &json!({"model": model, "url": url, "key_env": var})),
            };
            use crate::models::State;
            match c {
                Some(c) if matches!(c.state, State::Ready | State::Unchecked) || c.state == State::Untrusted && any => Ok((c.route.clone(), c.efforts.clone())),
                Some(c) if c.state == State::Untrusted => Err("may not see your code: its provider is not on your trusted list"),
                _ => Err("can't run now"),
            }
        })
    }

    fn team(&mut self) -> &crate::team::Team {
        if self.team.is_none() {
            self.team = Some(self.made().0);
        }
        self.team.as_ref().expect("set above")
    }

    /// `/build`: this conversation gets the plan and its helpers, by the settings as they are now. Its agent starts again
    /// with them where it runs without (the conversation goes on).
    fn lead(&mut self, what: &str) -> Result<()> {
        if self.profile == Profile::Chat {
            bail!("/build works on a project's files: this is a chat without any. Open the project's folder first");
        }
        if self.boss.is_some() {
            bail!("/build has subagents of its own: turn /boss off first");
        }
        if self.handoff.is_some() {
            bail!("wait until the run has finished (or stop it with esc), then /build");
        }
        if what.is_empty() && self.conv.is_empty() && self.session_id().is_none() && crate::looprun::open_items(&std::fs::read_to_string(self.cwd.join("TODO.md")).unwrap_or_default()).is_empty() {
            bail!("What to build? /build and what you want, or a TODO.md with open items (\"- [ ] item\") in this folder");
        }
        let (team, missing) = self.made();
        if self.led.is_some() && self.team.as_ref().is_none_or(|t| *t == team) {
            self.team = Some(team);
            return Ok(());
        }
        // (a message into the reply at work goes by the helpers it has)
        if !self.idle() {
            if self.led.is_some() { return Ok(()) }
            bail!("wait until the run has finished (or stop it with esc), then /build");
        }
        let led = self.led.unwrap_or(Led { first: self.session_id.is_none(), auto: false });
        (self.led, self.team) = (Some(led), Some(team));
        if self.child.is_some() {
            self.respawn(self.model.clone(), self.effort.clone());
        }
        let e = self.record(json!({"type": "harness_team", "on": true, "first": led.first, "auto": led.auto}));
        self.outbox.push(e);
        for m in missing {
            let e = self.record(json!({"type": "harness_info", "text": format!("{m}: the lead does its part itself (/subagents, or Settings > Subagents)")}));
            self.outbox.push(e);
        }
        Ok(())
    }

    /// A new conversation with helpers from its start ("Auto" in the settings), decided as its first agent starts.
    fn lead_by_itself(&mut self) {
        let fresh = self.led.is_none() && self.session_id.is_none() && self.continues.is_none() && self.handoff.is_none() && self.helper.is_none();
        if !fresh || self.mode == "headless" || self.alone.is_some() || self.boss.is_some() || self.profile == Profile::Chat || cfg!(test) || !crate::team::Settings::read().auto() {
            return;
        }
        self.led = Some(Led { first: true, auto: true });
        let e = self.record(json!({"type": "harness_team", "on": true, "first": true, "auto": true}));
        self.outbox.push(e);
    }

    /// A call of the plan or for a helper: answered here, or by the helper once it is done. None: another tool's.
    fn team_call(&mut self, e: &Value) -> Option<Option<(f64, Value)>> {
        let (p, now) = (&e["request"]["message"]["params"], |t: String, bad: bool| crate::browse::answer_to(e, json!({"content": [{"type": "text", "text": t}], "isError": bad})));
        match p["name"].as_str()? {
            crate::team::PLAN => {
                let was = self.plan.clone();
                let r = self.plan.call(&p["arguments"]);
                let line = now(r.clone().unwrap_or_else(|e| e), r.is_err());
                self.page_says(line);
                let steps = self.plan.json();
                Some((self.plan != was).then(|| self.record(json!({"type": "harness_plan", "steps": steps}))))
            }
            crate::team::HELPER => {
                if self.interrupting.is_some() {
                    self.page_says(now("The user stopped this.".into(), true));
                    return Some(None);
                }
                let team = self.team().clone();
                let (cwd, dirs, alone, note, mode, cap) = (self.cwd.clone(), self.add_dirs.clone(), self.alone.clone(), self.alone_note.clone(), self.mode, self.bash_cap);
                let (user_settings, instructions, any, pauses) = (self.user_settings, self.project_instructions, self.data_any, self.plan_full);
                let (log, spent) = (self.runs_log.clone(), self.crew.spends("helper"));
                let step = p["arguments"]["description"].as_str().and_then(crate::team::step_of).filter(|n| (1..=self.plan.0.len()).contains(n));
                let from = crate::team::From { team, step, mode: self.permission_mode.clone(), allowed: self.allowed.clone(), settings: Box::new(move |l: &mut Live| {
                    (l.cwd, l.add_dirs, l.alone, l.alone_note, l.mode, l.bash_cap) = (cwd, dirs, alone, note, mode, cap);
                    (l.user_settings, l.project_instructions, l.data_any, l.plan_full) = (user_settings, instructions, any, pauses);
                    (l.runs_log, l.spent_file) = (log, spent);
                }) };
                let (tx, g, e2) = (self.tx.clone(), self.generation, e.clone());
                let say = move |v: Value| {
                    let v = match v.get("report") {
                        Some(r) => crate::browse::answer_to(&e2, json!({"content": [{"type": "text", "text": r[0]}], "isError": r[1]})),
                        None => v,
                    };
                    let _ = tx.send((g, Msg::Page(v)));
                };
                let call = p["_meta"]["claudecode/toolUseId"].as_str().unwrap_or_default();
                if let Err(why) = crate::team::begin(&self.crew, from, call, &p["arguments"], say) {
                    self.page_says(now(why, true));
                    return Some(None);
                }
                Some(self.begun(p["arguments"]["description"].as_str().unwrap_or_default()))
            }
            _ => None,
        }
    }

    /// A subagent with this title begins: the step it works on is at work, whether the lead ticks it or not.
    fn begun(&mut self, title: &str) -> Option<(f64, Value)> {
        let step = self.plan.0.get_mut(crate::team::step_of(title)?.checked_sub(1)?).filter(|s| s.1 == "todo")?;
        step.1 = "doing";
        let steps = self.plan.json();
        Some(self.record(json!({"type": "harness_plan", "steps": steps})))
    }

    // ── what a helper's thread needs of its conversation (team.rs) ──

    pub fn allow_all(&mut self, keys: std::collections::HashSet<String>) {
        self.allowed.extend(keys);
    }

    /// The question it waits with.
    pub fn asks_now(&self) -> Option<&Value> {
        self.pending.front()
    }

    /// The user's answer to that question, with their choices in its input.
    pub fn answer_with(&mut self, allow: bool, input: Value) -> Option<(f64, Value)> {
        self.pending.front_mut()?["request"]["input"] = input;
        self.answer(allow, false)
    }

    /// "Always", said elsewhere in this conversation: the questions it covers are answered.
    pub fn allowed_now(&mut self, key: &str) -> Vec<(f64, Value)> {
        self.allowed.insert(key.to_string());
        let mut out = vec![];
        while self.pending.front().is_some_and(|r| self.allowed.contains(&always_key(r)) && ["from_text", "outside", "handoff"].iter().all(|k| r["request"][*k] != true) && r["request"]["risky"].is_null()) {
            out.extend(self.answer(true, false));
        }
        out
    }

    pub fn at_work(&self) -> bool {
        !self.runs.is_empty()
    }

    /// Its turn is over, and all that is left is commands it started in the background.
    pub fn only_commands(&self) -> bool {
        self.runs.is_empty() && !self.verifying && self.held.is_empty() && self.pending.is_empty() && !self.tasks.is_empty()
            && self.tasks.keys().all(|id| self.bg.iter().any(|t| t.id == *id && t.kind != "local_agent"))
    }

    /// Nothing of it is billed: Claude on the plan, or a provider's plan.
    pub fn is_on_plan(&self) -> bool {
        if self.provider.is_some() { self.on_plan() } else { self.claude_bill.0 }
    }

    /// Who is paid for it.
    pub fn paid_to(&self) -> String {
        self.provider.as_ref().map(|(u, k)| crate::models::provider_name(u, k)).or_else(|| self.claude_bill.1.map(String::from)).unwrap_or_else(|| "Claude".into())
    }

    /// What the page has to say (`Msg::Page`). Its questions wait with the others; full answers them itself, but for a
    /// sign-in, which only the user can do.
    fn page_says(&mut self, v: Value) -> Option<(f64, Value)> {
        if let (Some(line), Some(stdin)) = (v.get("answer"), self.stdin.as_mut()) {
            let _ = writeln!(stdin, "{line}").and_then(|_| stdin.flush());
        }
        // (what a listener cost: into the conversation's sum, as real money)
        if let Some(p) = v.get("heard") {
            let mut e = json!({"type": "harness_heard", "cost": p["cost"], "model": p["model"], "via": p["via"]});
            // (what for, where that was no listening: a receipt said "for listening" of a picture made on a plan)
            if let Some(w) = p["mode"].as_str().filter(|w| *w != "hear") { e["what"] = json!(w); }
            // (the user's own pictures: in the conversation's sum, not in what a reply cost)
            if p["own"] == true {
                e["own"] = json!(true);
            }
            return Some(self.record(e));
        }
        if let Some(m) = v.get("made") {
            return Some(self.record_card(m));
        }
        // (a helper's: its start, steps and end, its own messages, what it cost)
        if let Some(mut e) = v.get("task").cloned() {
            e["tazuna_w"] = json!(wall_now());
            self.task_said(&e);
            return Some(self.record(e));
        }
        if let Some(e) = v.get("sub") {
            return Some(self.record(e.clone()));
        }
        if let Some(h) = v.get("helped") {
            self.helped += h["cost"].as_f64().unwrap_or(0.0);
            let mut e = h.clone();
            e["type"] = json!("harness_helped");
            return Some(self.record(e));
        }
        if let Some(id) = v.get("gone") {
            return self.take_back(id);
        }
        if v["ask"]["request"]["helper"].is_string() {
            let mut e = v["ask"].clone();
            if self.interrupting.is_some() {
                self.respond(&e, false, None);
                return None;
            }
            e["asked"] = json!(format!("{}-{:x}", e["request_id"].as_str().unwrap_or_default(), SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
            let tool = e["request"]["tool_name"].as_str().unwrap_or_default().to_string();
            let scope = if e["request"]["outside"] == true { "once only: outside the project" } else if e["request"]["from_text"] == true { "once only: the model wrote this call as text" } else if e["request"]["risky"].is_null() { always_scope(&tool) } else { RISKY_ONCE };
            let q = json!({"type": "harness_permission", "tool": tool, "input": e["request"]["input"], "scope": scope});
            self.pending.push_back(e);
            return Some(self.record(q));
        }
        let mut e = v.get("ask")?.clone();
        let full = self.permission_mode == "bypassPermissions" && !matches!(e["request"]["page"]["kind"].as_str(), Some("login" | "price"));
        if full || self.interrupting.is_some() {
            self.respond(&e, full && self.interrupting.is_none(), None);
            return None;
        }
        e["asked"] = json!(format!("{}-{:x}", e["request_id"].as_str().unwrap_or_default(), SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
        let price = e["request"]["page"]["kind"] == "price";
        let q = json!({"type": "harness_permission", "tool": e["request"]["tool_name"], "input": e["request"]["input"], "scope": if price { "once only" } else { "this site" }});
        self.pending.push_back(e);
        Some(self.record(q))
    }

    /// Events that arrived since the last call, timestamped and recorded.
    pub fn poll(&mut self) -> Vec<(f64, Value)> {
        let mut out = std::mem::take(&mut self.outbox);
        while let Ok((generation, msg)) = self.rx.try_recv() {
            if generation != self.generation {
                // a process that was left with that alone (`end_child`)
                if let Msg::Line(l) = &msg && let Ok(e) = serde_json::from_str::<Value>(l) && e["type"] == "system" && e["subtype"] == "cost_settled" {
                    self.settled(&e);
                    out.push(self.record(e));
                }
                // what a helper of the agent that was left had cost (`kill`): money, whoever hears of it
                if let Msg::Page(v) = &msg && v.get("helped").is_some() {
                    out.extend(self.page_says(v.clone()));
                }
                // pictures under way outlive the process that asked for them (make.rs)
                if let Msg::Page(v) = msg && (v.get("made").is_some() || v.get("heard").is_some()) {
                    out.extend(self.page_says(v));
                }
                continue;
            }
            match msg {
                Msg::Line(l) => {
                    let Ok(mut e) = serde_json::from_str::<Value>(&l) else { continue };
                    if e["type"] == "rate_limit_event" && self.provider.is_none() && !cfg!(test) {
                        pause::note(&e); // for every tazuna here
                    }
                    if e["type"] == "system" && e["subtype"] == "init" {
                        // who pays claude's runs (models::claude_payer): its key's source, and the billing variables set in
                        // the environment it runs in (this one), written into the init by name for the session and its replays
                        if self.provider.is_none() {
                            let set: Vec<&str> = crate::models::CLAUDE_BILLING_ENV.into_iter().filter(|k| std::env::var(k).is_ok_and(|v| !v.is_empty() && v != "0")).collect();
                            self.claude_bill = crate::models::claude_payer(e["apiKeySource"].as_str(), |k| set.contains(&k));
                            e["tazuna_env"] = json!(set);
                        }
                        self.session_id = e["session_id"].as_str().map(String::from);
                        self.note_open();
                        // the worktree claude keeps this session in, as its ~/.claude.json says (read only; nothing where
                        // it cannot be read): the window's "Worktree only" (session.rs)
                        if self.provider.is_none() && !self.quiet()
                            && let Some(w) = self.session_id.as_deref().zip(claude_config()).and_then(|(id, f)| claude_worktree(&f, id))
                        {
                            e["tazuna_worktree"] = json!(w);
                        }
                        self.claude_version = e["claude_code_version"].as_str().map(String::from);
                        self.cancel_queued = e["capabilities"].as_array().is_some_and(|c| c.iter().any(|x| x == "interrupt_cancel_queued_v1"));
                        if !self.quiet() {
                            // claude's commands and skills here, for the menu of the next conversation in this folder before
                            // its first turn. Only where claude runs its own commands: the own loop's init lists /compact
                            // alone since it compacts (2026-11-27), and saving it erased the folder's claude list (2026-12-02)
                            let cmds: Vec<String> = e["slash_commands"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(String::from)).collect();
                            if self.claude_commands() && !cmds.is_empty() && let Ok(d) = crate::labels::dir() {
                                save_claude_commands(&d.join(CLAUDE_COMMANDS), &self.cwd.to_string_lossy(), &cmds);
                            }
                            let state = crate::labels::dir().map(|d| d.join("claude-version")).unwrap_or_default();
                            // "not in tazuna's model list" is for the subscription's Claude: a provider's Claude (Mortera's
                            // claude-fable-5-1) runs on the own loop, its levels from that provider's row
                            let model = e["model"].as_str().filter(|_| self.provider.is_none());
                            for text in crate::versions::notices(self.claude_version.as_deref(), model, &state, self.opened) {
                                out.push(self.record(json!({"type": "harness_info", "text": text})));
                            }
                        }
                    }
                    // claude's echo of a message as it takes it (`--replay-user-messages`). Taken while a turn runs, claude
                    // folds it into that turn at its next tool call, and the turn ends with one result for both: its run
                    // joins the one running. Counted as its own run, it waited for a result that never came: the run log
                    // put later costs on the wrong message and the session never went idle (tried on Haiku 5.5, 2026-11-24).
                    // Taken after the result, it is its own turn, and already the front run. Only counted, never shown.
                    if e["type"] == "user" && e["isReplay"] == true {
                        let c = &e["message"]["content"];
                        let said = c.as_str().map(String::from).unwrap_or_else(|| c.as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"));
                        let is = |r: &Run| !r.prompt.trim().is_empty() && said.contains(r.prompt.trim());
                        if let Some(i) = self.runs.iter().position(|r| r.waiting && is(r)) {
                            out.extend(self.taken(i));
                        }
                        if let Some(i) = self.runs.iter().skip(1).position(is) {
                            let later = self.runs.remove(i + 1).expect("found above");
                            self.runs.front_mut().expect("a run before it").join(later);
                        }
                        continue;
                    }
                    // its model sent a picture back, whatever its provider's list says: known for the next message (see.rs)
                    if e["subtype"] == "images_dropped" && let Some((url, _)) = &self.provider { crate::see::has_refused(url, &self.model); }
                    // claude takes a question back: a hook answered it, or the call it was about is gone. It stayed open here,
                    // and the answer went to nothing
                    if e["type"] == "control_cancel_request" {
                        out.extend(self.take_back(&e["request_id"]));
                        continue;
                    }
                    // a call of the browser tool, over the agent's own channel (browse.rs)
                    if e["type"] == "control_request" && e["request"]["subtype"] == "mcp_message" {
                        let (tx, g) = (self.tx.clone(), self.generation);
                        if self.leads() && e["request"]["message"]["method"] == "tools/call" && let Some(ev) = self.team_call(&e) {
                            out.extend(ev);
                            continue;
                        }
                        let team = if self.leads() { let first = self.led.is_some_and(|l| l.first); self.team().tools(first) } else { vec![] };
                        let has = crate::browse::Offers { page: self.browses(), ears: self.ears, eyes: self.eyes, makes: self.maker, base: Some(self.places().0.to_path_buf()), chat: self.conversation_id().unwrap_or_default().into(), team };
                        crate::browse::message(&self.desk, &e, &self.permission_mode, &self.cwd, self.interrupting.is_some(), has, move |v| drop(tx.send((g, Msg::Page(v)))));
                        continue;
                    }
                    if e["subtype"] == "compact_boundary" {
                        self.desk.forget(false);
                        // (a summary of a summary: a chat it was given goes again when it is named again)
                        self.checkpoints.iter_mut().for_each(|c| c.chats.clear());
                    }
                    if e["type"] == "control_request" && e["request"]["subtype"] == "can_use_tool" && self.interrupting.is_some() {
                        // asked as the user's stop was on its way: the answer is no, and nobody is asked under "Stopped"
                        self.respond(&e, false, None);
                        continue;
                    }
                    // Firecrawl is about to be asked for the first time: the user is told in every mode, full too. Where nobody is
                    // there to read it, it is not asked, and nothing is kept: the next one who is there is told
                    let notice = e["type"] == "control_request" && e["request"]["notice"].is_string();
                    if notice && let Some(said) = crate::firecrawl::answered().or((self.alone.is_some() || self.mode == "headless").then_some(false)) {
                        self.respond(&e, said, None);
                        continue;
                    }
                    if e["type"] == "control_request" && e["request"]["subtype"] == "can_use_tool" {
                        // a tool call the own loop recovered from the model's text is asked every time: no "always"
                        // covers it (a page could hold such text, security review 2026-11-12)
                        let from_text = e["request"]["from_text"] == true;
                        // nor an edits-mode write outside the project (engine.rs `edits_freely`): each one could run
                        // something later (a shell profile, a hook)
                        let outside = e["request"]["outside"] == true;
                        // nor in a turn a chat handed over, where none is given either (`answer`): the session's "always"
                        // answers were given to its own work, not to what a fetched page may ask for
                        if self.handoff.is_some() {
                            e["request"]["handoff"] = json!(true);
                        }
                        let risky = self.risky(&e).0;
                        // a turn a chat handed over runs as every turn does in full and auto: full never asks (0.1.216: "i
                        // thought full access means basically near if not full access to everything"), auto only before a
                        // destructive command (0.1.219: a chat in ask got 17 questions; the user chose this over the
                        // 2026-11-21 rule that it asked before everything but the web, whatever the mode). The other modes
                        // keep its once-only questions.
                        // A trusted side chat's (`side_trust`) as auto's, but for edits: it changes no files. Its home
                        // conversations are chats, whose messages reach the agent as handed-over turns (the user, 2026-12-05)
                        let tool_name = e["request"]["tool_name"].as_str();
                        let handoff_free = self.handoff.is_some() && !matches!(tool_name, Some("AskUserQuestion" | "ExitPlanMode"))
                            && match self.permission_mode.as_str() {
                                "bypassPermissions" => true,
                                "auto" => risky.is_none(),
                                "plan" => self.side_trust && risky.is_none()
                                    && !matches!(tool_name, Some("write" | "edit" | "Write" | "Edit" | "MultiEdit" | "NotebookEdit")),
                                _ => false,
                            };
                        if let Some(may) = &self.alone {
                            // where its shell is: the own loop says it, claude's lean one is followed
                            let told = e["request"]["dir"].as_str().map(PathBuf::from);
                            let start = told.or_else(|| if tool_name == Some("mcp__lean__bash") { self.shell_dir.clone() } else { Some(self.cwd.clone()) });
                            let why = if from_text { Some("the model wrote this call as text".to_string()) } else {
                                alone_refuses(may, tool_name.unwrap_or_default(), &e["request"]["input"], &self.cwd, &self.add_dirs, start.as_deref())
                            };
                            let ok = why.is_none();
                            if let Some(why) = why {
                                self.leave_out(&e);
                                e["request"]["why"] = json!(why);
                            }
                            self.respond(&e, ok, None);
                        } else if !notice && !from_text && !outside && (handoff_free || self.handoff.is_none() && (self.allowed.contains(&always_key(&e)) || self.auto_allows(&e, risky.is_none()))) {
                            self.respond(&e, true, None);
                        } else if self.mode == "headless" {
                            // nobody is there to answer: a question (AskUserQuestion, or any tool in ask mode) would wait forever
                            self.respond(&e, false, None);
                        } else {
                            let tool = e["request"]["tool_name"].as_str().unwrap_or_default().to_string();
                            // a destructive command, with the rule it met for the question ("git push --force: rewrites the
                            // remote's history"), and asked once only (`answer`): in every mode that asks. Until 0.20.0 only
                            // auto said so, and in ask a force push looked like any other command, with a filled Allow and an
                            // "Allow for session" (review 56)
                            if let Some(why) = &risky {
                                e["request"]["risky"] = json!(why);
                            }
                            let scope = if notice {
                                "once only"
                            } else if from_text {
                                "once only: the model wrote this call as text"
                            } else if outside {
                                "once only: outside the project"
                            } else if self.handoff.is_some() {
                                HANDOFF_ONCE
                            } else if risky.is_some() {
                                RISKY_ONCE
                            } else {
                                always_scope(&tool)
                            };
                            // whose call it is, where an agent asks: the own loop says its task (engine.rs `agents`), claude its id
                            if e["request"]["agent"].is_null() && let Some(id) = e["request"]["agent_id"].as_str() {
                                e["request"]["agent"] = json!(self.bg.iter().find(|t| t.id == id).map_or("", |t| crate::team::plain(&t.description)));
                            }
                            out.push(self.record(json!({"type": "harness_permission", "tool": tool, "input": e["request"]["input"], "scope": scope})));
                            e["asked"] = json!(format!("{}-{:x}", e["request_id"].as_str().unwrap_or_default(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
                            self.pending.push_back(e);
                        }
                        continue;
                    }
                    if e["type"] == "assistant" && e["parent_tool_use_id"].is_null() {
                        if let Some(u) = e["uuid"].as_str() {
                            self.last_assistant = Some(u.to_string()); // where a conversation rewind resumes
                        }
                    }
                    // claude has begun the side question that keeps the cache warm: nothing to show
                    if e["subtype"] == "control_request_progress" && e["request_id"].as_str().is_some_and(|r| r.starts_with("warm-")) {
                        continue;
                    }
                    if e["type"] == "control_response" && e["response"]["request_id"].as_str().is_some_and(|r| r.starts_with("warm-") || r.starts_with("warmed-")) {
                        out.extend(self.warm_answer(&e["response"]));
                        continue;
                    }
                    // answers to /rewind's file requests
                    if e["type"] == "control_response" {
                        let rid = e["response"]["request_id"].as_str().unwrap_or_default();
                        let r = &e["response"]["response"];
                        // the user's stop cancelled the messages queued behind the run (`stop`; claude 2.1.330 and later,
                        // older ones leave them queued): each back to the box and its run gone, as no result comes for it.
                        // The stopped run itself stays until its result, or the restart 3 s on, ends it.
                        if rid.starts_with("interrupt-") {
                            let cancelled: Vec<String> = r["cancelled"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
                            for u in cancelled {
                                let Some(c) = self.checkpoints.iter().position(|c| c.uuid == u) else { continue };
                                let text = self.checkpoints.remove(c).text;
                                let stopped = usize::from(self.interrupting.is_some());
                                if let Some(i) = self.runs.iter().skip(stopped).rposition(|r| r.prompt == text) {
                                    self.runs.remove(i + stopped);
                                }
                                self.give_back(&text, text.clone(), false);
                            }
                            // no run behind the stopped one (or none at all): nothing else it may stop
                            if self.runs.len() < 2 && self.runs.front().is_none_or(|r| self.stop_wait.as_ref() == Some(&r.prompt)) {
                                self.stop_wait = None;
                            }
                            out.append(&mut self.outbox);
                            continue;
                        }
                        // claude's answer to a Stop of one task: a refusal (it ended already, an unknown id) is said
                        if let Some(task) = rid.strip_prefix("stop-").and_then(|r| r.split_once('-')).map(|(_, id)| id.to_string()) {
                            if e["response"]["subtype"] == "error" {
                                let why = e["response"]["error"].as_str().unwrap_or("claude refused it").to_string();
                                out.push(self.record(json!({"type": "harness_task_stop_failed", "task": task, "error": why})));
                            }
                            continue;
                        }
                        if rid.starts_with("rewind-dry-") {
                            let files: Vec<String> = r["filesChanged"].as_array().into_iter().flatten()
                                .filter_map(|f| f.as_str()).map(|f| f.rsplit('/').next().unwrap_or(f).to_string()).collect();
                            let text = if r["canRewind"] == true && files.is_empty() {
                                "no file changes recorded since that message (claude checkpoints only its own edit tools; the lean profile edits through tazuna's)".to_string()
                            } else if r["canRewind"] == true {
                                format!("restoring {} file(s): {} (+{} −{})", files.len(), files.join(", "), r["insertions"].as_i64().unwrap_or(0), r["deletions"].as_i64().unwrap_or(0))
                            } else {
                                format!("files cannot be rewound: {}", r["error"].as_str().or(e["response"]["error"].as_str()).unwrap_or("no checkpoint"))
                            };
                            out.push(self.record(json!({"type": "harness_info", "text": text})));
                            continue;
                        }
                        if rid.starts_with("rewind-") {
                            let ok = e["response"]["subtype"] == "success" && r["canRewind"] == true;
                            // (claude keeps what its own agents changed: a helper tazuna runs has none of its checkpoints)
                            let text = if ok && self.crew.has_worked() { "files restored, except what subagents on other models changed: claude has no copies of those".to_string() } else if ok { "files restored".to_string() } else { format!("file rewind failed: {}", r["error"].as_str().or(e["response"]["error"].as_str()).unwrap_or("unknown")) };
                            out.push(self.record(json!({"type": "harness_info", "text": text})));
                            self.resume_before();
                            continue;
                        }
                    }
                    // a background task's output, asked for by the ctrl-b view: no event of its own
                    if e["type"] == "control_response" {
                        let id = e["response"]["request_id"].as_str().and_then(|r| r.strip_prefix("out-")).and_then(|r| r.split_once('-')).map(|(_, id)| id);
                        if let Some(t) = id.and_then(|id| self.bg.iter_mut().find(|t| t.id == id)) {
                            t.output = e["response"]["response"]["output"].as_str().unwrap_or_default().to_string();
                            continue;
                        }
                    }
                    // a task's events carry the wall clock (the Session's subagents: when one started and ended, its age);
                    // the recording's own times stand still while the Mac sleeps
                    if e["type"] == "system" && e["subtype"].as_str().is_some_and(|t| t.starts_with("task_")) {
                        e["tazuna_w"] = json!(wall_now());
                    }
                    match (e["type"].as_str(), e["subtype"].as_str(), e["task_id"].as_str()) {
                        (Some("system"), Some("task_started"), Some(id)) => {
                            let owner = e["parent_task_id"].as_str().filter(|_| e["owned_by_subagent"] == true).map(String::from);
                            self.tasks.insert(id.to_string(), owner);
                        }
                        (Some("system"), Some("task_notification"), Some(id)) => {
                            let before = self.tasks.len();
                            self.tasks.retain(|t, owner| t != id && owner.as_deref() != Some(id));
                            if self.tasks.len() < before && self.tasks.is_empty() {
                                self.tasks_done = Some(Instant::now());
                            }
                        }
                        _ => {}
                    }
                    self.task_said(&e);
                    // (a subagent claude starts itself: its step is at work)
                    if e["subtype"] == "task_started" && self.leads() && let Some(p) = e["description"].as_str().and_then(|d| self.begun(d)) {
                        out.push(p);
                    }
                    // what SubRouter booked for a run that ended seconds ago: no part of what runs now
                    if e["subtype"] == "cost_settled" {
                        self.settled(&e);
                        out.push(self.record(e));
                        continue;
                    }
                    if self.runs.is_empty() && !self.verifying && starts_turn(&e) {
                        // claude woke up without a message from us (a background command it started has finished):
                        // its turns and cost get a run of their own instead of going unlogged
                        let run = Run::new(BACKGROUND_PROMPT, self.elapsed_ms(), &self.cwd);
                        self.runs.push_back(run);
                        self.tasks_done = None;
                        self.note_open();
                    }
                    // its turn has begun, whether claude's echo of it came or not
                    if (starts_turn(&e) || e["type"] == "result") && e["parent_tool_use_id"].is_null() {
                        out.extend(self.taken(0));
                    }
                    if let Some(run) = self.runs.front_mut() {
                        run.observe(&e);
                    }
                    crate::beside::tell(&self.cwd, &e);
                    let is_result = e["type"] == "result";
                    if is_result && self.provider.is_some() {
                        e["tazuna_paid"] = json!(true); // the own loop spends money; claude's cost is on the plan
                    }
                    // the user's stop (`stop_wait`) ends the run it was sent to; that run ending on its own just then, claude
                    // stops the next one instead, already taken from its queue: that one comes back to the box too
                    if is_result && let Some(stopped) = self.stop_wait.clone() {
                        let front = self.runs.front().map(|r| r.prompt.clone());
                        let cut = e["subtype"] == "error_during_execution";
                        if front.as_deref() != Some(stopped.as_str()) && cut && let Some(text) = front.clone() {
                            if let Some(i) = self.checkpoints.iter().rposition(|c| c.text == text) {
                                self.checkpoints.remove(i);
                            }
                            self.give_back(&text, text.clone(), false);
                            out.append(&mut self.outbox);
                        }
                        if front.as_deref() != Some(stopped.as_str()) || cut || self.runs.len() < 2 {
                            self.stop_wait = None;
                        }
                    }
                    if is_result {
                        // how long the stop took to end the run, for the recording (a slow one left no trace)
                        if let Some(t) = self.interrupting.take() {
                            e["tazuna_stop"] = json!({"since_ms": t.elapsed().as_millis() as u64});
                        }
                        let total = e["total_cost_usd"].as_f64().unwrap_or(self.proc_cost);
                        if let Some(run) = self.runs.front_mut() {
                            // a process that started over (/clear, /new) reports from $0: its total is all new (the run
                            // log had -$16.26 for a /clear, 2026-11-12)
                            run.add_cost(if total >= self.proc_cost { total - self.proc_cost } else { total });
                        }
                        self.proc_cost = total;
                        if std::mem::take(&mut self.counts_anew) {
                            e["tazuna_anew"] = json!(true);
                        }
                        if let Some(id) = e["tazuna_settling"].as_str() {
                            self.settling.push((id.into(), None, Some(self.generation)));
                        }
                        if self.profile == Profile::Chat && self.handoff.is_none() && self.mode != "headless" && e["subtype"] == "success" && e["is_error"] != true
                            && handoff_on() && let Some(r) = e["result"].as_str().and_then(missed_hand_off) {
                            e["result"] = json!(r);
                        }
                        // the message it answers, for the conversation's exchanges (`track`)
                        if let Some(run) = self.runs.front().filter(|r| r.prompt != BACKGROUND_PROMPT) {
                            e["tazuna_prompt"] = json!(run.prompt);
                        }
                        // a chat's answer or the agent's in its place, with its question (`heard`)
                        if let Some(run) = self.runs.front().filter(|_| self.profile == Profile::Chat || self.handoff.is_some()) {
                            e["tazuna_q"] = json!(run.prompt);
                            if self.handoff.is_some() {
                                e["tazuna_handoff"] = json!(true);
                            }
                        }
                        self.last_result = Some(e.clone());
                        // a background task that finished during this turn wakes claude after its result: settle from here
                        if self.tasks_done.is_some() {
                            self.tasks_done = Some(Instant::now());
                        }
                    }
                    out.push(self.record(e));
                    if is_result {
                        self.desk.over();
                        out.extend(self.after_result());
                    }
                }
                Msg::Verified(o) => out.extend(self.after_verify(o)),
                Msg::Reviewed(r) => out.extend(self.after_review(r)),
                Msg::Page(v) => out.extend(self.page_says(v)),
                Msg::Exited(stderr) => {
                    // the process and its commands are gone; its helpers have nobody to report to
                    self.crew.tell_all(|| crate::team::Word::End);
                    self.tasks.clear();
                    for t in self.bg.iter_mut().filter(|t| t.ended.is_none()) {
                        (t.status, t.ended) = ("lost".into(), Some(Instant::now())); // the process that ran it is gone
                    }
                    let code = self.child.take().and_then(|mut c| c.wait().ok()).and_then(|st| st.code());
                    self.stdin = None;
                    if code != Some(0) && self.provider.is_some() {
                        // the own loop was killed, by the system for its memory or by hand: the command it was running goes on
                        std::thread::spawn(crate::mcp::reap_left);
                    }
                    if code != Some(0) {
                        self.give_back_held(); // the next one would meet what ended this process
                    }
                    // what waited in claude's queue went with it: back to the box
                    for text in self.drop_waiting() {
                        self.give_back(&text, text.clone(), true);
                    }
                    self.end_runs();
                    out.push(self.record(json!({"type": "harness_tasks_end", "tazuna_w": wall_now()})));
                    let tail: Vec<&str> = stderr.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
                    // tazuna's own loop says why it stopped in one line ("Error: 127.0.0.1:8768 lists mock-model without a
                    // price. …"): that line alone, not "claude exited (code 1): Error: …"
                    let said = stderr.lines().find_map(|l| l.strip_prefix("Error: ")).filter(|_| self.provider.is_some());
                    let text = match said {
                        Some(why) => why.to_string(),
                        None => format!("{} exited ({}){}", if self.provider.is_some() { "the model's process" } else { "claude" },
                            code.map_or("signal".into(), |c| format!("code {c}")),
                            if tail.is_empty() { String::new() } else { format!(": {}", tail.join("; ")) }),
                    };
                    out.push(self.record(json!({"type": "harness_notice", "text": text, "error": code != Some(0), "exited": true})));
                }
            }
        }
        self.warm_late();
        if self.interrupting.is_some_and(|t| t.elapsed().as_secs() >= 3) {
            // the restart drops claude's queue: what waited in it comes back to the box first (design review 13)
            for text in self.drop_queued() {
                self.give_back(&text, text.clone(), false);
            }
            out.append(&mut self.outbox);
            let who = if self.provider.is_some() { "the model" } else { "claude" };
            out.push(self.kill(&format!("stopped ({who} did not respond, process restarted)")));
            out.append(&mut self.outbox);
        }
        // a hand-off that waited for the agent's background commands to end, a message for the plan's next window (`send_held`)
        out.extend(self.watch_pause());
        if self.runs.is_empty() && !self.verifying && !self.held.is_empty() {
            out.extend(self.send_held());
        }
        out
    }

    /// Whether this conversation pauses when the plan is full: claude's own, on the plan. An automation waits for the window
    /// before it starts (automations.rs), and its runs have a time limit.
    fn pauses(&self) -> bool {
        self.provider.is_none() && !self.own_engine && self.alone.is_none()
    }

    /// The full window this conversation waits for (pause.rs), unless the user said to go on.
    fn hold(&self) -> Option<pause::Full> {
        self.pauses().then(|| (self.plan_full)()).flatten().filter(|f| f.until > self.go_on_until)
    }

    /// Whether what is sent now waits for the plan's next window: no general question goes to a chat meanwhile, which is
    /// Claude on the same plan.
    pub fn waits_for_plan(&self) -> bool {
        self.hold().is_some()
    }

    /// The hook that holds a run between two steps, with the folder it looks in.
    fn pause_hook(&mut self) -> Result<Option<Value>> {
        let dir = match &self.pause_dir {
            Some(d) => d.clone(),
            None => {
                let d = std::env::temp_dir().join(format!("tazuna-pause-{}-{}", std::process::id(), new_uuid()));
                crate::platform::private_dir(&d, false)?;
                if self.go_on_until > 0 {
                    pause::go_on(&d, self.go_on_until)?;
                }
                self.pause_dir.insert(d).clone()
            }
        };
        Ok(pause::settings(&std::env::current_exe().context("locating the tazuna binary")?, &dir))
    }

    /// The pause as it begins and ends, for the screen and the recording: a step held by the hook, or a message that waits
    /// here. Looked at twice a second.
    fn watch_pause(&mut self) -> Option<(f64, Value)> {
        if self.pause_looked.is_some_and(|t| t.elapsed().as_millis() < 500) {
            return None;
        }
        self.pause_looked = Some(Instant::now());
        let now = self.hold().filter(|_| match self.runs.is_empty() {
            true => !self.held.is_empty() && !self.verifying,
            false => self.pause_dir.as_deref().is_some_and(pause::waits),
        });
        if now == self.paused {
            return None;
        }
        self.paused = now;
        let e = match &self.paused {
            Some(f) => json!({"type": "harness_paused", "window": f.window, "until": f.until}),
            None => json!({"type": "harness_resumed"}),
        };
        Some(self.record(e))
    }

    /// The user goes on in this conversation although the plan is nearly used up: up to the end of the window it waits for.
    pub fn go_on(&mut self) -> Result<()> {
        let Some(f) = self.hold() else { return Ok(()) };
        if let Some(d) = &self.pause_dir {
            pause::go_on(d, f.until)?;
        }
        self.go_on_until = f.until;
        self.pause_looked = None;
        self.crew.tell_all(|| crate::team::Word::GoOn);
        Ok(())
    }

    /// Keeps the cache of a conversation at rest for another hour, where the session says it is time (session.rs `warm_due`;
    /// `store`: what storing it all again would cost; `wanted`: the setting). A side question (claude's /btw) on the running
    /// process: its request begins with the conversation as it is cached, so it reads the cache and thereby renews it; it has
    /// no tools, and neither the conversation nor its transcript has it (tried on 2.1.357, 2026-12-29).
    pub fn keep_warm(&mut self, store: Option<f64>, wanted: impl FnOnce() -> bool) {
        // (not `idle`: a server left running in the background is no reason to let the cache go)
        let at_rest = self.runs.is_empty() && !self.verifying && self.held.is_empty() && self.pending.is_empty() && self.handoff.is_none();
        if self.warming.is_some() || self.warm_off || !at_rest || self.provider.is_some() || self.own_engine || self.quiet() || self.alone.is_some()
            || self.warm_looked.is_some_and(|t| t.elapsed().as_secs() < 20)
        {
            return;
        }
        self.warm_looked = Some(Instant::now());
        // nor where someone's hook would tell of a subagent that ended, with nobody at work
        if !wanted() || hears_subagents(&self.claude_settings()) {
            return;
        }
        self.ask_warm("warm", json!({"subtype": "side_question", "question": "Reply only: ok"}), store);
    }

    /// One of `keep_warm`'s two requests to claude over its control channel; `warming` until it is answered.
    fn ask_warm(&mut self, tag: &str, request: Value, store: Option<f64>) {
        self.requests_sent += 1;
        let id = format!("{tag}-{}", self.requests_sent);
        let req = json!({"type": "control_request", "request_id": id, "request": request});
        let went = self.stdin.as_mut().is_some_and(|i| writeln!(i, "{req}").and_then(|()| i.flush()).is_ok());
        self.warming = went.then(|| (id, wall_now(), store));
    }

    /// No answer within a minute (offline, a Mac that fell asleep on it): the request is taken back. claude would go on
    /// trying, and once the cache is gone that stores all of it again with nobody there. By the wall clock: right as the Mac
    /// wakes. While there is time left it is asked anew.
    fn warm_late(&mut self) {
        if let Some((id, ..)) = self.warming.take_if(|w| wall_now().saturating_sub(w.1) > 60_000) && let Some(i) = self.stdin.as_mut() {
            let _ = writeln!(i, "{}", json!({"type": "control_cancel_request", "request_id": id})).and_then(|()| i.flush());
        }
    }

    /// The settings files claude reads here (`setting_sources`).
    fn claude_settings(&self) -> Vec<PathBuf> {
        let from = self.setting_sources();
        let user = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(|| crate::platform::home().map(|h| h.join(".claude")));
        let user = user.filter(|_| from.contains("user")).map(|d| d.join("settings.json"));
        let here = from.contains("project").then(|| ["settings.json", "settings.local.json"].map(|f| self.cwd.join(".claude").join(f)));
        user.into_iter().chain(here.into_iter().flatten()).collect()
    }

    /// claude's answers to `keep_warm`: to the side question, then to what the process has cost by now, which says whether
    /// the cache was read. One that was gone was stored again at some forty times the price: never twice.
    fn warm_answer(&mut self, answer: &Value) -> Option<(f64, Value)> {
        let r = &answer["response"];
        // (none, or another one: it was taken back)
        let (id, _, store) = self.warming.take_if(|w| answer["request_id"] == w.0.as_str())?;
        if id.starts_with("warm-") {
            // (`synthetic`: claude's own words in place of an answer, such as a limit that is reached)
            if answer["subtype"] == "success" && r["synthetic"] != true {
                self.ask_warm("warmed", json!({"subtype": "get_session_cost"}), store);
                return None;
            }
            // (it counts as one of a pause's two: session.rs)
            let why = answer["error"].as_str().or(r["response"].as_str()).unwrap_or("claude did not answer");
            return Some(self.record(json!({"type": "harness_warm", "kept": false, "why": why})));
        }
        // a message sent meanwhile: what it costs is in the total too, and its own call renews the cache
        if !self.runs.is_empty() {
            return Some(self.record(json!({"type": "harness_warm", "kept": true})));
        }
        let usd = r["text"].as_str().and_then(cost_said).map(|c| (c - self.proc_cost).max(0.0));
        // (claude gives the total in cents once it is over half a dollar: a cent off is no miss)
        let read = usd.is_some_and(|u| store.is_none_or(|s| u < s / 4.0 + 0.01));
        self.warm_off = !read; // (no amount to go by: not again either)
        if let Some(u) = usd {
            // on the run whose cache it keeps: no run of its own in the lists, and the next one does not count it
            self.proc_cost += u;
            if let Some(id) = self.last_run.clone() {
                self.book(&id, u);
            }
        }
        Some(self.record(json!({"type": "harness_warm", "kept": read || usd.is_none(), "usd": usd, "store_usd": store})))
    }

    /// claude says the front run is done: verify it, or end it.
    fn after_result(&mut self) -> Vec<(f64, Value)> {
        let success = self.last_result.as_ref().is_some_and(|r| r["subtype"] == "success" && r["is_error"] != true);
        // the chat replied [[agent]]: its message goes to the agent (main.rs does the same for the router's chat answers)
        let reply = self.last_result.as_ref().and_then(|r| r["result"].as_str()).unwrap_or_default();
        if self.profile == Profile::Chat && self.handoff.is_none() && self.mode != "headless" && success && hands_off(reply) {
            // its question, read before `finish_front` starts the next message: the agent takes it with the exchanges the
            // chat saw, before the messages sent after it (and after any hand-off waiting before it). The chat's conversation
            // goes on as it is, the marker in it; its next message carries the agent's answer (`start_run`)
            let q = self.runs.front().map_or_else(|| self.task.clone(), |r| r.prompt.clone());
            let sent = self.handed_text(&q);
            let mut out = vec![];
            match self.within_cap() {
                Ok(()) => {
                    let at = self.held.iter().take_while(|h| h.2.is_some()).count();
                    self.held.insert(at, (q, false, Some((sent, HANDOFF_NEEDS))));
                }
                Err(e) => out.push(self.record(json!({"type": "harness_info", "text": format!("{e:#}"), "error": true, "ended": true}))),
            }
            out.extend(self.finish_front());
            return out;
        }
        // a turn a chat handed over is a lookup, not a coding task: no review, tests or stronger model after it
        if self.handoff.is_some() {
            return self.finish_front();
        }
        // cascade: the cheap model on the own loop stopped with an error or changed nothing, so there is nothing to test. Not
        // for a chat's answer: a question changes nothing (each went on to Opus, 2026-11-21)
        if let (Some(_), Some((m, e)), false, false) = (&self.provider, self.escalate.clone(), self.escalated, self.profile == Profile::Chat) {
            let gave_up = self.runs.front().is_some_and(|r| !r.is_interrupted() && (!success || r.changed_files(&self.cwd).is_empty()));
            if gave_up {
                self.escalated = true;
                let (plan, lane) = (self.on_plan(), self.provider.as_ref().map(|(u, k)| (crate::models::provider_name(u, k), k.clone())));
                if let Some(run) = self.runs.front_mut() {
                    run.escalated(plan, lane);
                }
                let mut out = vec![self.record(json!({"type": "harness_escalate", "model": m, "effort": e}))];
                self.respawn(m, e);
                (self.provider, self.session_id) = (None, None);
                let why = if success { "changed no files" } else { "stopped with an error" };
                let msg = format!("{}\n\n---\nA cheaper model tried this task first and {why}; any changes it made are in the working tree (`git diff`). Do the task.", self.task);
                if let Err(e) = self.write_user(&msg) {
                    out.push(self.record(json!({"type": "harness_notice", "text": format!("could not hand the task over: {e:#}"), "error": true})));
                    out.extend(self.finish_front());
                }
                return out;
            }
        }
        let Some(run) = self.runs.front_mut() else { return vec![] };
        if !success || run.is_interrupted() {
            return self.finish_front();
        }
        let changed = run.changed_files(&self.cwd);
        if std::env::var_os("TAZUNA_ANSWER_REVIEW").is_some() && !run.reviewed && changed.is_empty() && self.profile != Profile::Chat {
            run.reviewed = true;
            return match self.write_user(ANSWER_REVIEW) {
                Ok(()) => vec![self.record(json!({"type": "harness_review"}))],
                Err(e) => {
                    let mut out = vec![self.record(json!({"type": "harness_notice", "text": format!("could not send the answer review: {e:#}"), "error": true}))];
                    out.extend(self.finish_front());
                    out
                }
            };
        }
        if self.self_review && !run.reviewed && !changed.is_empty() {
            // review before verification: its fixes get tested too
            run.reviewed = true;
            let base = run.base(&self.cwd);
            let text = REVIEW.replace("{diff}", &diff_of(base.as_deref()));
            return match self.write_user(&(text + base.map_or("", |_| COMMIT_TOO))) {
                Ok(()) => vec![self.record(json!({"type": "harness_review"}))],
                Err(e) => {
                    let mut out = vec![self.record(json!({"type": "harness_notice", "text": format!("could not send the self-review: {e:#}"), "error": true}))];
                    out.extend(self.finish_front());
                    out
                }
            };
        }
        // not while background tasks still run (boss mode's subagents): claude reports a result each time it waits for
        // them, and a review then sees half a change; the result after the last task ends triggers it instead
        if let Some((model, effort)) = self.review_model.clone().filter(|_| !self.task_reviewed && !changed.is_empty() && self.tasks.is_empty()) {
            // the reviewer gets the task and the diff in a fresh context; verification waits for its verdict
            self.task_reviewed = true;
            self.verifying = true;
            let (tx, g, cwd, base) = (self.tx.clone(), self.generation, self.cwd.clone(), self.runs.front().and_then(|r| r.base(&self.cwd)));
            // with --lessons the reviewer checks against the repo's list too
            let task = match self.lessons.then(|| crate::lessons::load(&self.cwd)).flatten() {
                Some(l) => format!("{}\n\n{l}", self.task),
                None => self.task.clone(),
            };
            let (m, e, k) = (model.clone(), effort.clone(), self.review_key.clone());
            std::thread::spawn(move || {
                let _ = tx.send((g, Msg::Reviewed(review::run(&cwd, &task, &m, &e, k.as_deref(), base.as_deref()))));
            });
            return vec![self.record(json!({"type": "harness_review_start", "model": model, "effort": effort}))];
        }
        let Some(run) = self.runs.front_mut() else { return vec![] };
        let base = run.base(&self.cwd);
        // debugging leftovers go back once each before the tests run, so a fix round's prints are caught before the last one
        let found = if matches!(self.verify, verify::Mode::Off) { vec![] } else { verify::leftovers(&self.cwd, &changed, base.as_deref()) };
        if found.iter().any(|f| !run.leftovers.contains(f)) {
            let text = format!("debugging leftovers sent back: {}", found.len());
            run.leftovers.extend(found.iter().cloned());
            return match self.write_user(&(verify::leftovers_note(&found) + base.map_or("", |_| COMMIT_TOO))) {
                Ok(()) => vec![self.record(json!({"type": "harness_info", "text": text}))],
                Err(e) => {
                    let mut out = vec![self.record(json!({"type": "harness_notice", "text": format!("could not send the leftovers: {e:#}"), "error": true}))];
                    out.extend(self.finish_front());
                    out
                }
            };
        }
        let mode = self.own_checks();
        let Some(run) = self.runs.front_mut() else { return vec![] };
        let tests = verify::command(&mode, &self.cwd, &changed);
        // the baseline stays with the run, so fix rounds compare against the state before the run too. Waited for on
        // verification's thread: here it froze the screen until the type check ended, after every reply (2026-11-11)
        let types = verify::typecheck_command(&mode, &self.cwd).filter(|_| verify::touches_typecheck(&self.cwd, &changed)).zip(run.types_before.clone());
        if tests.is_none() && types.is_none() {
            // (what was not there at the start: said once)
            let held = if self.checks_held.is_none() && !matches!(self.verify, verify::Mode::Off) && matches!(mode, verify::Mode::Off) { verify::would(&self.verify, &self.cwd, Some(&changed)) } else { None };
            let mut out: Vec<(f64, Value)> = held.map(|w| { let e = held_line(&w, self.window); self.checks_held = Some(w); self.record(e) }).into_iter().collect();
            out.extend(self.finish_front());
            return out;
        }
        self.verifying = true;
        self.checks.may_run();
        if !self.held.is_empty() {
            self.checks.give_way();
        }
        let round = run.failed_rounds() + 1;
        let checks = self.checks().since(base);
        let cmd = [tests.clone(), types.as_ref().map(|t| t.0.clone())].into_iter().flatten().collect::<Vec<_>>().join(" + ");
        let (tx, g, cwd) = (self.tx.clone(), self.generation, self.cwd.clone());
        let users = verify::checks_users(&self.verify, self.provider.is_some());
        std::thread::spawn(move || {
            let types = types.and_then(|(cmd, b)| Some((cmd, b.lock().ok()?.get()?)));
            let mut o = verify::check(&cwd, tests.clone(), types, &checks);
            if users {
                o = verify::check_users(&cwd, tests.as_deref(), o, &checks);
            }
            let _ = tx.send((g, Msg::Verified(o)));
        });
        vec![self.record(json!({"type": "harness_verify_start", "cmd": cmd, "round": round}))]
    }

    /// The reviewer is back: findings go to claude once; otherwise the run moves on to verification.
    fn after_review(&mut self, r: review::Review) -> Vec<(f64, Value)> {
        self.verifying = false;
        let Some(run) = self.runs.front_mut() else { return vec![] };
        run.add_cost(r.cost);
        run.review = Some(json!({"ok": r.ok, "issues": r.issues.len(), "cost_usd": (r.cost * 1e6).round() / 1e6, "secs": (r.secs * 10.0).round() / 10.0, "error": r.error}));
        let interrupted = run.is_interrupted();
        let commit = run.base(&self.cwd).map_or("", |_| COMMIT_TOO);
        let mut out = vec![self.record(json!({"type": "harness_review_done", "ok": r.ok, "issues": r.issues, "cost": r.cost, "secs": r.secs, "error": r.error}))];
        if r.ok || interrupted {
            out.extend(self.after_result());
            return out;
        }
        match self.write_user(&(review::feedback(&r) + commit)) {
            Ok(()) => {}
            Err(e) => {
                out.push(self.record(json!({"type": "harness_notice", "text": format!("could not send the review: {e:#}"), "error": true})));
                out.extend(self.finish_front());
            }
        }
        out
    }

    /// The checks as they may run here: not the project's own by themselves in a folder nobody has allowed that in. In full
    /// access every command runs unasked, and a command the user gave is theirs.
    fn own_checks(&self) -> verify::Mode {
        if matches!(self.verify, verify::Mode::Auto) && !self.checks_ok && self.permission_mode != "bypassPermissions" { verify::Mode::Off } else { self.verify.clone() }
    }

    /// Where a check that starts now is noted: a headless run's are not for anyone to stop.
    fn checks(&self) -> verify::Checks {
        if self.mode == "headless" { verify::Checks::default() } else { self.checks.clone() }
    }

    /// Tests are back: pass ends the run; a failure goes back to claude while rounds remain.
    fn after_verify(&mut self, o: verify::Outcome) -> Vec<(f64, Value)> {
        self.verifying = false;
        self.checks.may_run();
        if !o.ok && self.runs.front().is_some_and(|r| r.is_interrupted()) {
            // stopped: no result, neither verified nor failed
            let mut out = vec![self.record(json!({"type": "harness_verify_done", "cmd": o.cmd, "ok": false, "stopped": true, "secs": o.secs, "output": "", "final": true}))];
            out.extend(self.finish_front());
            return out;
        }
        if o.no_tests || o.timed_out || o.cannot_run {
            // the runner found nothing to run, the tests outran the time limit, or the command is not on this machine: not
            // verified, not failed
            let mut out = vec![self.record(json!({"type": "harness_verify_done", "cmd": o.cmd, "ok": o.no_tests, "no_tests": o.no_tests,
                "timed_out": o.timed_out, "cannot_run": o.cannot_run, "secs": o.secs, "output": "", "final": true}))];
            // the run log and a headless result say which (they read "claimed", as if nothing testable had changed)
            if let (Some(run), false) = (self.runs.front_mut(), o.no_tests) {
                run.no_verify(&o.cmd, if o.cannot_run { "could_not_run" } else { "timed_out" });
            }
            out.extend(self.finish_front());
            return out;
        }
        let Some(run) = self.runs.front_mut() else { return vec![] };
        run.add_verify(&o.cmd, o.ok, o.secs);
        // a round that fails on the same tests as the round before ends the rounds; a different failure still gets its
        // round. Round ms (Mistral Small, 2026-12-02): the check and its fix rounds took 123 s a run, and 11 of the 13 runs
        // that got failures sent back still failed after both rounds, often on the identical test
        let key = (!o.ok).then(|| verify::failure_key(&o));
        let repeated = key.is_some() && key == run.last_failure;
        run.last_failure = key;
        let more = !o.ok && !run.is_interrupted() && run.failed_rounds() <= verify::MAX_ROUNDS;
        let retry = more && !repeated;
        let mut out = vec![self.record(json!({
            "type": "harness_verify_done", "cmd": o.cmd, "ok": o.ok, "code": o.code, "secs": o.secs, "output": o.output, "final": !retry,
        }))];
        if !o.preexisting.is_empty() {
            let text = format!("tests: {} fail without this change too: not counted against it", verify::listed(&o.preexisting));
            out.push(self.record(json!({"type": "harness_info", "text": text})));
        }
        if more && repeated {
            out.push(self.record(json!({"type": "harness_info", "text": "the same failure as the round before: no more fix rounds"})));
        }
        if retry {
            let round = self.runs.front().map_or(1, |r| r.failed_rounds());
            if let Some((m, e)) = self.escalate.clone().filter(|_| !self.escalated) {
                // the cheap lane failed its tests: fix rounds run on the stronger model
                self.escalated = true;
                let (plan, lane) = (self.on_plan(), self.provider.as_ref().map(|(u, k)| (crate::models::provider_name(u, k), k.clone())));
                if let Some(run) = self.runs.front_mut() {
                    run.escalated(plan, lane);
                }
                out.push(self.record(json!({"type": "harness_escalate", "model": m, "effort": e})));
                self.respawn(m, e);
            }
            // own loop -> claude: a fresh claude session, which needs the task and what the cheap model left behind
            let cross = self.escalated && self.provider.take().is_some();
            if cross {
                self.session_id = None;
            }
            let committed = self.runs.front().and_then(|r| r.base(&self.cwd));
            let feedback = verify::feedback(&o) + committed.map_or("", |_| COMMIT_TOO);
            let msg = if cross {
                format!("{}\n\n---\nA cheaper model already worked on this task; its changes are in the working tree (`git diff` shows them). Its result does not pass yet. Continue from there: fix what is wrong, or redo it.\n\n{feedback}", self.task)
            } else {
                feedback
            };
            match self.write_user(&msg) {
                Ok(()) => out.push(self.record(json!({"type": "harness_verify_feedback", "round": round, "max": verify::MAX_ROUNDS}))),
                Err(e) => {
                    out.push(self.record(json!({"type": "harness_notice", "text": format!("could not send test failures: {e:#}"), "error": true})));
                    out.extend(self.finish_front());
                }
            }
        } else {
            out.extend(self.finish_front());
        }
        out
    }

    /// Logs the front run, then sends any message typed while it was busy.
    fn finish_front(&mut self) -> Vec<(f64, Value)> {
        let mut out = vec![];
        if let Some(run) = self.runs.pop_front() {
            // what all of it changed, its fix rounds and its commands' files included (session.rs `report`)
            let wrote = if self.mode == "headless" { vec![] } else { run.written(&self.cwd) };
            if !wrote.is_empty() {
                out.push(self.record(json!({"type": "harness_files", "files": wrote})));
            }
            // read here, so the log's line below takes it from the run's cache
            self.tree_at_end = run.git_before.with(|b| b.is_some()).then(|| run.snapshot(&self.cwd)).flatten().map(|t| (Instant::now(), t));
            let line = run.finish(self.last_result.as_ref(), self.elapsed_ms(), &self.meta(), &self.cwd);
            // the provider failed it (out of credit, down): what waited would fail the same way, one message after another
            // (2026-12-22). Back to the box, as after a stop; a run that met its turn or budget limit lets it go on
            if line["stop"] == "error" {
                self.give_back_held();
            }
            self.log(line);
            self.note_open();
        }
        // nothing left for a stop to have stopped instead: a later run's failure is no stop's
        if self.runs.is_empty() {
            self.stop_wait = None;
        }
        out.extend(self.send_held());
        out
    }

    /// Nothing runs: the session's own conversation again after a turn a chat handed over, then what was held meanwhile, in
    /// order: a message, or a hand-off (`hand_off`).
    #[inline(never)]
    fn send_held(&mut self) -> Vec<(f64, Value)> {
        let mut out: Vec<(f64, Value)> = (self.runs.is_empty() && !self.verifying).then(|| self.hand_back()).flatten().into_iter().collect();
        while self.runs.is_empty() && !self.verifying && self.hold().is_none() {
            // a hand-off replaces the agent's process: not while its background commands run or may still wake it (`poll`
            // comes back for it)
            let busy = !self.tasks.is_empty() || self.tasks_done.is_some_and(|t| t.elapsed().as_secs() < 5);
            // a hand-off waits for them; a message behind it does not (with a dev server running in the background, every
            // later message waited until tazuna was restarted)
            let next = if busy { self.held.iter().position(|h| h.2.is_none()) } else { Some(0) };
            let Some((text, attach, agent)) = next.and_then(|i| self.held.remove(i)) else { break };
            let typed = agent.is_none();
            let started = match agent {
                // the chat's question under its line; its process gives way to the agent's
                Some((sent, line)) => self.start_handoff(&text, &sent).map(|()| json!({"type": "harness_handoff", "text": line, "q": text})),
                // its message was shown when it was sent; its work begins now
                None => self.start_run(&text, attach, None, attach).map(|()| json!({"type": "harness_held_start", "text": &text})),
            };
            match started {
                Ok(e) => {
                    out.push(self.record(e));
                    out.extend(self.recap_notes());
                }
                Err(e) => {
                    out.extend(self.hand_back());
                    // a typed one that could not start goes back to the box, not left queued
                    if typed {
                        out.push(self.record(json!({"type": "harness_unqueued", "text": text, "queued": true})));
                    }
                    out.push(self.record(json!({"type": "harness_notice", "text": format!("{e:#}"), "error": true})));
                }
            }
        }
        out
    }

    /// A hand-off's turn begins (`hand_off`): the lean agent in a process and conversation of its own.
    fn start_handoff(&mut self, text: &str, sent: &str) -> Result<()> {
        self.handoff = Some((self.profile, self.session_id.take(), self.last_assistant.take()));
        self.profile = Profile::Lean;
        self.respawn(self.model.clone(), self.effort.clone());
        self.start_run(text, false, Some(sent), false)
    }

    /// The process is gone: runs without a result end here (stopped if the user asked, otherwise crashed).
    fn end_runs(&mut self) {
        // questions from a process that is gone can no longer be answered
        if !self.pending.is_empty() {
            self.pending.clear();
            let e = self.record(json!({"type": "harness_permission_cleared"}));
            self.outbox.push(e);
        }
        // ponytail: a dead process reports no cost, so these runs log $0; the session's estimate is in the recording
        while let Some(run) = self.runs.pop_front() {
            let line = run.finish(None, self.elapsed_ms(), &self.meta(), &self.cwd);
            self.log(line);
        }
        self.note_open();
        self.desk.over();
        let gone = Some(self.generation);
        self.settling.retain(|s| s.2 != gone);
        self.proc_cost = 0.0;
        self.verifying = false;
        let out = self.send_held();
        self.outbox.extend(out);
    }

    fn meta(&self) -> Value {
        let mut m = self.meta_all();
        // a helper's runs count where they were paid, and stand in no list: its session is not one to open
        if let Some(h) = &self.helper {
            (m["helper"], m["helper_session"], m["session_id"]) = (json!(h), m["session_id"].take(), Value::Null);
        }
        m
    }

    fn meta_all(&self) -> Value {
        json!({
            "model": self.model, "effort": self.effort, "profile": "cc-mid", "version": env!("CARGO_PKG_VERSION"), "mode": self.mode,
            "verify": match &self.verify { verify::Mode::Auto if self.checks_held.is_some() => "held", verify::Mode::Auto => "auto", verify::Mode::Command(_) => "command", verify::Mode::Off => "off" },
            "bash_cap": self.bash_cap, "diagnostics": self.diagnostics, "repo_map": self.repo_map, "explorer": self.explorer, "tester": self.tester, "cache_ttl": self.ttl(), "self_review": self.self_review, "repo_tools": if self.repo_tools_core { "core" } else { "all" }, "rtk": self.rtk, "batch_calls": self.batch_calls, "test_scope": self.test_scope, "lessons": self.lessons, "history": self.history, "boss_effort": self.boss_effort, "boss_pick": self.boss_pick, "boss_escalate": self.boss_escalate, "review_model": self.review_model.as_ref().map(|(m, e)| format!("{m} {e}")),
            "profile": self.profile.name(), "setting_sources": self.setting_sources(),
            // a chat's turn by the agent: the conversation stays a chat (main.rs `SessionList`)
            "handed": self.handoff.is_some(),
            "project_instructions": {"bytes": self.instructions_used.0, "files": self.instructions_used.1},
            "lane": self.lane.0, "lane_reason": self.lane.1, "escalated": self.escalated,
            "claude_version": self.claude_version, "cwd": self.cwd, "session_id": self.session_id(), "recording": self.rec_path,
            "host": host(), "machine": machine(),
            // which API the own loop ran on, or who billed claude (none on the plan): the usage page names it. `plan`: the
            // run log called every claude run plan, so the start page counted an API key's runs as nothing paid; the own
            // loop on a plan's key is plan too, its cost a reference price (the user, 2026-11-25)
            "provider": self.provider.as_ref().map(|(u, k)| crate::models::provider_name(u, k)).or_else(|| self.claude_bill.1.filter(|_| !self.claude_bill.0).map(String::from)),
            // the key's variable: two providers can share an API (Mistral and Mistral Vibe), and a resume goes on on the same
            "key_env": self.provider.as_ref().map(|(_, k)| k),
            "plan": if self.provider.is_some() { self.on_plan() } else { self.claude_bill.0 },
            // the session this one continues: the lists show them as one conversation (main.rs sessions_of)
            "continues": self.continues,
            // the permission mode it ended in, for where the conversation opens next (continuity.rs `mode_left`); none of a run
            // nobody sat at (`--run`, an automation's), whose mode is not the user's choice for the conversation
            "permission": (self.mode != "headless" && self.alone.is_none()).then(|| self.mode_shown()),
        })
    }

    /// The figure for a run that has ended (engine.rs `cost_settled`): on top of what it counted, in the run at work (its
    /// checks go on) or in its line of the log.
    pub fn settled(&mut self, e: &Value) {
        let Some(i) = self.settling.iter().position(|s| Some(s.0.as_str()) == e["of"].as_str()) else { return };
        let add = e["add"].as_f64().unwrap_or(0.0);
        match self.settling.remove(i).1 {
            None => if let Some(run) = self.runs.front_mut() { run.add_late(add) },
            Some(id) => self.book(&id, add),
        }
        // `--run` prints its last result
        if let Some(r) = self.last_result.as_mut().filter(|r| r["tazuna_settling"] == e["of"]) {
            r["tazuna_basis"] = e["tazuna_basis"].clone();
            r.as_object_mut().map(|r| r.remove("tazuna_settling"));
        }
    }

    /// More was spent on run `id`, which has ended: in its line of the log.
    fn book(&mut self, id: &str, add: f64) {
        for l in self.logs.iter_mut().chain(&mut self.last_log).filter(|l| l["id"] == id) {
            runlog::add_to(l, add);
        }
        runlog::amend(&self.runs_log, id, add);
    }

    /// A run's cost is still on its way.
    pub fn is_settling(&self) -> bool {
        self.settling.iter().any(|s| s.2.is_some())
    }

    fn log(&mut self, line: Value) {
        for s in self.settling.iter_mut().filter(|s| s.1.is_none()) {
            s.1 = line["id"].as_str().map(String::from);
        }
        // a slash command alone (/cost, /clear, /mcp) is no agent work: it stays out of the run log, where it counted as a
        // run, stopped or at a negative cost (9 of 517 live runs, 2026-11-12)
        if line["prompt"].as_str().is_some_and(is_command) {
            return;
        }
        self.last_run = line["id"].as_str().map(String::from);
        self.last_log = Some(line.clone());
        self.logs.push(line.clone());
        self.append_log(&line);
        // in the log now, where the others of its /build read it (a headless task has no log for its cap: it stays there)
        if let Some(f) = self.spent_file.as_ref().filter(|_| self.mode != "headless") {
            let _ = std::fs::remove_file(f);
        }
    }

    fn append_log(&mut self, line: &Value) {
        self.in_log |= line["meta"]["session_id"].is_string();
        // one write per line: parallel tazuna runs append to the same log without interleaving. Room at the end of one whose
        // cost comes later, or grows as its cache is kept warm (runlog.rs `amend`)
        let grows = self.provider.is_none() && !self.quiet();
        let room = if grows || self.settling.iter().any(|s| s.1.as_deref() == line["id"].as_str()) { runlog::ROOM } else { "" };
        if let Err(e) = runlog::append(&self.runs_log, &format!("{line}{room}")) {
            eprintln!("run log: {e}");
        } else if let Some(base) = self.runs_log.parent() {
            crate::sync::ran(base);
        }
    }

    pub fn note_chat_answer(&mut self, prompt: &str, mut e: Value) -> (f64, Value) {
        let parent = self.session_id().or_else(|| self.continues.as_deref().filter(|id| Self::is_chat_session(id)));
        let fresh = parent.is_none();
        let id = parent.map(String::from).unwrap_or_else(|| format!("chat-index-{}", new_uuid()));
        e["tazuna_session_id"] = json!(id);
        let (t, e) = self.record(e);
        let mut meta = self.meta();
        meta["session_id"] = json!(id);
        meta["mode"] = json!("routed_chat");
        meta["verify"] = json!("off");
        let began = t - e["duration_ms"].as_f64().unwrap_or_default();
        let mut run = Run::chat(prompt, began);
        run.add_cost(e["total_cost_usd"].as_f64().unwrap_or(0.0));
        let line = run.finish(Some(&e), t, &meta, &self.cwd);
        if let (Some(of), Some(id)) = (e["tazuna_settling"].as_str(), line["id"].as_str()) {
            self.settling.push((of.into(), Some(id.into()), None));
        }
        self.append_log(&line);
        if fresh {
            self.continue_from(id);
        }
        (t, e)
    }

    /// Records an event from outside claude's stream (a plan reading by /usage or at the start), so the next session opens
    /// with it: `session::last_limits` reads the recordings.
    pub fn note(&mut self, e: Value) -> (f64, Value) {
        self.record(e)
    }

    /// An event as the recording keeps it: a streamed piece without the ids claude repeats on each (its session, uuid and
    /// message id, and the parent call when there is none). Nothing reads them from a stream event (the parent only when it
    /// names a subagent's call), and they were most of each piece's line: over half of a Claude-path recording is pieces
    /// (a tool call's arguments alone came in 69,501 pieces of about 334 bytes in one conversation).
    fn recorded(e: &Value) -> std::borrow::Cow<'_, Value> {
        let Some(o) = e.as_object().filter(|o| o.get("type").and_then(Value::as_str) == Some("stream_event")) else {
            // a picture a tool returned: claude's event carries its base64 twice (a 32 KB one took 88 KB), nothing reads it
            // from there, and the file is where it was. Its line stays
            let bytes = |v: &Value| v["type"] == "image" && v["source"]["data"].as_str().is_some_and(|d| !d.is_empty());
            if e["type"] == "user" && (e["tool_use_result"].as_array().into_iter().flatten().any(bytes)
                || e["message"]["content"].as_array().into_iter().flatten().any(|c| c["content"].as_array().into_iter().flatten().any(bytes))) {
                let mut e = e.clone();
                let drop = |list: &mut Value| list.as_array_mut().into_iter().flatten().filter(|v| bytes(v)).for_each(|v| v["source"]["data"] = json!(""));
                drop(&mut e["tool_use_result"]);
                e["message"]["content"].as_array_mut().into_iter().flatten().for_each(|c| if c.get("content").is_some() { drop(&mut c["content"]) });
                return std::borrow::Cow::Owned(e);
            }
            return std::borrow::Cow::Borrowed(e);
        };
        let o = o.iter().filter(|(k, v)| !matches!(k.as_str(), "session_id" | "uuid" | "api_message_id") && !(k.as_str() == "parent_tool_use_id" && v.is_null()));
        std::borrow::Cow::Owned(Value::Object(o.map(|(k, v)| (k.clone(), v.clone())).collect()))
    }

    /// A line of the recording on the disk. One that could not be written whole (a full disk) is ended before the next one, or
    /// that would be lost with it, and the user hears of the first.
    fn keep(&mut self, line: &[u8], t: f64) {
        let ended = if self.rec_cut == Some(true) { self.rec.write_all(b"\n") } else { Ok(()) };
        match ended.and_then(|()| self.rec.write_all(line)) {
            Ok(()) => self.rec_cut = self.rec_cut.map(|_| false),
            Err(e) => {
                if self.rec_cut.is_none() {
                    self.outbox.push((t, json!({"type": "harness_notice", "text": format!("this conversation cannot be saved right now ({e}): what is said meanwhile will be missing when you open it again"), "error": true})));
                }
                self.rec_cut = Some(true);
            }
        }
    }

    fn record(&mut self, e: Value) -> (f64, Value) {
        self.heard(&e);
        let t = self.elapsed_ms();
        // a call's start and a reply's end carry the wall clock too (`w`, Unix ms): `t` is an Instant's, which stands still
        // while the Mac sleeps, so the file's stamp plus `t` lagged by every sleep since the process began (3 to 35 hours in
        // real recordings), and a reopened conversation read its warm cache as cold (main.rs last_call_in) and dated its
        // replies hours early (main.rs read_back). So does a cache kept warm, which is a call too (`keep_warm`)
        let w = (e["type"] == "result" || e["type"] == "harness_warm" || (e["type"] == "stream_event" && e["event"]["type"] == "message_start"))
            .then(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64));
        // one write a line: `writeln!` with a Value wrote each of its pieces on its own, a syscall each, for every token
        // streamed (7% of the UI's busy time while a reply streamed, 0.4.10's profile)
        let mut bytes = format!("{{\"t\":{}", t as u64).into_bytes();
        if let Some(w) = w {
            bytes.extend(format!(",\"w\":{w}").bytes());
        }
        bytes.extend(b",\"e\":");
        let _ = serde_json::to_writer(&mut bytes, &Self::recorded(&e));
        bytes.extend(b"}\n");
        self.keep(&bytes, t);
        (t, e)
    }

    /// Which settings files claude loads (recorded in the run log).
    /// Prompt cache lifetime: `--cache-ttl`, else 5m for headless runs without boss mode (turns come seconds apart and
    /// writes cost 1.25× instead of 2×: −10% per run, same judge, 0.0.20), else 1h. Live: a pause over 5 minutes would
    /// re-write it all. Boss mode: the lead waits on its workers past 5 minutes, and 1h also reads Claude Code's shared
    /// prefix on the first call (5m changes ScheduleWakeup's text, so it misses); 313 recorded runs re-priced: −3.2% on
    /// the boss baseline, +3% without boss (2026-11-09).
    fn ttl(&self) -> String {
        self.cache_ttl.clone().unwrap_or_else(|| if self.mode == "headless" && self.boss.is_none() { "5m" } else { "1h" }.into())
    }

    fn setting_sources(&self) -> &'static str {
        match (self.profile, self.user_settings) {
            (Profile::Lean | Profile::Chat, _) => "",
            (Profile::Repo | Profile::RepoLean, false) => "project,local",
            (Profile::Repo | Profile::RepoLean, true) => "user,project,local",
        }
    }

    fn today(&self) -> String {
        crate::platform::today()
    }

    /// `project_instructions` with the nested files listed as the session opened, the first time.
    fn instructions(&mut self, names: &[&str]) -> (String, usize, Vec<String>) {
        let listed = self.instruction_files.take().and_then(|h| h.join().ok());
        project_instructions_from(&self.cwd, names, listed.as_deref())
    }

    fn mid_prompt(&self) -> String {
        let date = self.today();
        let mut p = MID_PROMPT.replace("{cwd}", &self.cwd.to_string_lossy()).replace("{date}", &date);
        if self.self_review {
            p.push_str("\n- ");
            p.push_str(FINISH_RULES);
        }
        if self.window {
            p.push_str("\n- ");
            p.push_str(WINDOW_RULE);
        }
        if self.from_afar {
            p.push_str("\n- ");
            p.push_str(NO_PAGE_RULE);
        }
        self.with_note(p)
    }

    /// The instructions with an automation's own at their end.
    fn with_note(&self, mut p: String) -> String {
        if !self.alone_note.is_empty() {
            p.push_str("\n\n");
            p.push_str(&self.alone_note);
        }
        p
    }

    fn spawn(&mut self) -> Result<()> {
        self.desk.forget(self.session_id.is_none());
        self.lead_by_itself();
        let led = self.led.filter(|_| self.leads());
        if led.is_some() {
            self.team();
        }
        if let Some((url, key_env)) = self.provider.clone() {
            // the engine asks before commands (ask, edits, plan) and edits (ask); plan refuses edits
            // the own loop: lean prompt and tools, the repo's instructions in the prompt
            // the own loop has no Grep/Glob tools: its runs searched with grep in bash anyway, and cut file reads at the
            // bash cap (2026-10-24)
            // with --search-tools the prompt must say the same as the tools (it said "grep in bash" through the whole
            // 2026-11-04 test of those tools)
            if self.profile == Profile::Chat {
                let prompt = self.with_note(chat_prompt(&self.today(), Some((&self.model, &url))));
                let mut cmd = Command::new(std::env::current_exe().context("locating the tazuna binary")?);
                cmd.args(["engine", "--url", &url, "--key-env", &key_env, "--model", &self.model, "--effort", &self.effort, "--permission-mode", &self.permission_mode])
                    .env("TAZUNA_SYSTEM_PROMPT", &prompt)
                    .env("TAZUNA_NO_TOOLS", "1")
                    .env("TAZUNA_CAP_LOG", &self.runs_log); // each message's cap: what is left of the user's (engine.rs `task_cap`)
                if let Some(p) = &self.price {
                    cmd.env("TAZUNA_PRICE", p);
                }
                if !crate::model_servers::is_key(&key_env) && std::env::var_os(&key_env).is_none() && let Some(k) = crate::models::key(&key_env) {
                    cmd.env(&key_env, k);
                }
                self.eyes_env(&mut cmd);
                // no TAZUNA_HEADLESS: its nudge after a turn without a change made the own loop write general-set
                // answers into files
                self.own_resume(&mut cmd);
                return self.start(cmd);
            }
            let search = if std::env::var_os("TAZUNA_SEARCH_TOOLS").is_some() { "Search with the grep and glob tools, not in bash; read files with read." } else { "Search with grep -rn in bash; read whole files with read." };
            let mut prompt = self.mid_prompt().replace("Use Grep/Glob to search.", search);
            let on = |k: &str| std::env::var_os(k).is_some();
            prompt.push_str(&own_rules(on("TAZUNA_API_SCOPE"), on("TAZUNA_FIELDS_RULE"), on("TAZUNA_SITES_RULE"), crate::engine::reasoning_reaches_model(&url, &self.model)));
            if on("TAZUNA_KEEP_TESTS") {
                prompt.push_str(KEEP_TESTS_RULE);
            }
            if on("TAZUNA_DESIGN_RULE") {
                prompt.push_str(DESIGN_RULE);
            }
            // experiment (TAZUNA_OWN_TEST_FOCUS): covering tests while working, and the changed packages' suites once by the
            // model before it finishes. The own loop's test runs still took 17-38 min of a hugo run (2026-11-11); the
            // rule below, which leaves the wider run to verify, ran faster and lost 0.83 judge (v1127)
            if std::env::var_os("TAZUNA_OWN_TEST_FOCUS").is_some() {
                prompt.push_str("\n- While working, run only the tests that cover your change (in Go: `go test -run 'TestA|TestB' ./pkg/`), not whole packages or the whole repository. Once, before you finish, run the full tests of every package you changed and fix what your change broke.");
            }
            // experiment (TAZUNA_OWN_TEST_SCOPE): the Claude path's test rule. DeepSeek spent about half of each k6 and hugo
            // run in `go test`, whole packages and `./...` included (650 s once), tests tazuna's verify runs anyway after
            // "run the wider suite once at the end"-style habits (2026-11-10)
            if std::env::var_os("TAZUNA_OWN_TEST_SCOPE").is_some() && self.test_scope && verify::covers(&self.own_checks(), &self.cwd) {
                prompt.push_str("\n- ");
                prompt.push_str(TEST_SCOPE_RULE);
            }
            // the Claude path's 0.1.96 rule, on the own loop by default since 0.1.103: DeepSeek V4.1 Flash, 3 tasks x 3 runs,
            // judge 5.56 against 5.11 and hidden tests 44/54 against 39/54, at the same calls (2026-11-11).
            // TAZUNA_NO_COVER_ALL turns it off here too
            if std::env::var_os("TAZUNA_NO_COVER_ALL").is_none() {
                prompt.push_str("\n- ");
                prompt.push_str(COVER_ALL_RULE);
            }
            // experiment (TAZUNA_ANSWER_RULES, 2026-11-13): the rules above are written for a change; the suite's own-loop
            // round scored tazuna lowest on plans (it called the maintainers' targeted fix a symptom fix, twice) and reviews
            // (approved, missing defects outside the diff)
            if std::env::var_os("TAZUNA_DIRECT_ANSWERS").is_some() {
                prompt.push_str("\n- ");
                prompt.push_str(DIRECT_RULE);
            }
            if std::env::var_os("TAZUNA_ANSWER_RULES").is_some() {
                prompt.push_str("\n- ");
                prompt.push_str(ANSWER_RULE);
            }
            if std::env::var_os("TAZUNA_PRECISE_ANSWERS").is_some() {
                prompt.push_str("\n- ");
                prompt.push_str(PRECISE_ANSWER_RULE);
            }
            // neither in a handed-over turn, whose fetch goes out without a question (nothing of the project goes with it)
            if self.project_instructions && self.handoff.is_none() {
                let (text, bytes, sources) = self.instructions(&["CLAUDE.md", ".claude/CLAUDE.md", "AGENTS.md"]);
                prompt.push_str(&text);
                self.instructions_used = (bytes, sources);
            }
            // the skills claude would have (behave.rs): listed, for the model to read when a task fits
            if self.handoff.is_none() {
                prompt.push_str(&crate::behave::skills_prompt(&crate::behave::skills(&self.cwd, self.behave_scope())));
            }
            if let Some(t) = self.team.as_ref().filter(|_| led.is_some_and(|l| l.auto)) {
                prompt.push_str(&format!("\n\n{}", t.rule()));
            }
            if std::env::var_os("TAZUNA_NO_IDENTITY").is_none() {
                prompt = identity(&self.model, &url) + &prompt;
            }
            let mut cmd = Command::new(std::env::current_exe().context("locating the tazuna binary")?);
            cmd.env_remove("TAZUNA_TEAM");
            if let Some(t) = self.team.as_ref().filter(|_| led.is_some()) {
                cmd.env("TAZUNA_TEAM", json!(t.tools(false)).to_string());
            }
            // one cap for the lead and its helpers (engine.rs `Others`)
            cmd.env_remove("TAZUNA_SPENT");
            if self.leads() && self.spent_file.is_none() {
                self.spent_file = self.crew.spends("lead");
            }
            if let Some(f) = &self.spent_file {
                cmd.env("TAZUNA_SPENT", f);
            }
            cmd.args(["engine", "--url", &url, "--key-env", &key_env, "--model", &self.model, "--effort", &self.effort, "--permission-mode", self.turn_mode().0])
                .env("TAZUNA_SYSTEM_PROMPT", &prompt)
                .env("LEAN_BASH_CAP", self.bash_cap.to_string());
            if let Some(p) = &self.price {
                cmd.env("TAZUNA_PRICE", p);
            }
            // the managed SubRouter key lives in a file, not in tazuna's environment: the engine gets it as the variable it
            // reads, and takes it out of its own environment before any tool runs (engine.rs `connect`)
            if !crate::model_servers::is_key(&key_env) && std::env::var_os(&key_env).is_none()
                && let Some(k) = crate::models::key(&key_env)
            {
                cmd.env(&key_env, k);
            }
            if self.connectors {
                cmd.env("TAZUNA_MCP", "1");
            }
            cmd.env_remove("TAZUNA_MCP_EXTRA");
            if let Some(p) = &self.extra_mcp {
                cmd.env("TAZUNA_MCP_EXTRA", p);
            }
            // the `earlier` tool (recall.rs, recap.rs), for this conversation only: never one inherited
            for k in EARLIER_VARS {
                cmd.env_remove(k);
            }
            cmd.envs(self.earlier_env());
            // the page in the window's work panel (browse.rs)
            cmd.env_remove("TAZUNA_PAGE");
            if self.browses() {
                cmd.env("TAZUNA_PAGE", "1");
            }
            // who listens to recordings (hear.rs)
            cmd.env_remove("TAZUNA_EARS");
            self.ears = self.hears();
            if self.ears {
                cmd.env("TAZUNA_EARS", "1");
            }
            // who looks at pictures (see.rs)
            self.eyes_env(&mut cmd);
            // and who makes pictures (make.rs)
            cmd.env_remove("TAZUNA_MAKER");
            self.maker = self.makes();
            self.kinds = if self.maker { crate::make::on() } else { vec![] };
            if self.maker {
                cmd.env("TAZUNA_MAKER", "1");
            }
            // an automation's run: every call comes here
            cmd.env_remove("TAZUNA_ALONE");
            if self.alone.as_deref().is_some_and(|m| m != "all") {
                cmd.env("TAZUNA_ALONE", "1");
            }
            // the added folders count as the project in its permission checks (engine.rs `added_dirs`)
            if !self.add_dirs.is_empty() && let Ok(dirs) = std::env::join_paths(&self.add_dirs) {
                cmd.env("TAZUNA_ADD_DIRS", dirs);
            }
            // the route's other checked providers as fallbacks, unless a bench run sets its own
            if std::env::var_os("TAZUNA_ROUTES").is_none() {
                let fb = crate::labels::dir().map(|d| crate::models::fallbacks(&d.join("routes.json"), &key_env)).unwrap_or_default();
                if !fb.is_empty() {
                    // a fallback's key may be saved in tazuna rather than set: the engine reads it from its environment
                    for var in fb.split("; ").filter_map(|r| r.split_once(' ').map(|(_, v)| v)) {
                        if std::env::var_os(var).is_none() && let Some(k) = crate::models::key(var) {
                            cmd.env(var, k);
                        }
                    }
                    cmd.env("TAZUNA_ROUTES", fb);
                }
            }
            if self.mode == "headless" {
                if self.helper.is_none() {
                    cmd.env("TAZUNA_HEADLESS", "1"); // a task, not a conversation: stopping without a change gets a nudge
                }
            } else {
                cmd.env("TAZUNA_CAP_LOG", &self.runs_log); // each message's cap: what is left of the user's (engine.rs `task_cap`)
            }
            self.own_resume(&mut cmd);
            return self.start(cmd);
        }
        let mut cmd = Command::new("claude");
        // model providers' keys stay out of claude's environment, which its Bash tool's commands inherit (models.rs
        // provider_key_vars); the explorer's own key stays, since claude starts the explorer
        let explorer_key = self.explorer_provider.as_ref().map(|e| e.1.clone());
        for k in crate::models::provider_key_vars() {
            if Some(&k) != explorer_key.as_ref() {
                cmd.env_remove(k);
            }
        }
        if self.artifacts {
            cmd.env("CLAUDE_CODE_ARTIFACT", "1");
        }
        autocompact_env(&mut cmd, autocompact(), self.mode == "headless" || self.boss.is_some(), || window_chosen(&self.model, std::path::Path::new(&self.cwd)));
        // the user's own setting wins; otherwise the mode decides
        if std::env::var_os("CLAUDE_CODE_PROMPT_CACHE_TTL").is_none() {
            let ttl = self.ttl();
            cmd.env("CLAUDE_CODE_PROMPT_CACHE_TTL", ttl);
        }
        // --replay-user-messages: claude says when it takes each message, so one it folds into a running turn is counted
        // with that turn (poll)
        cmd.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--replay-user-messages"])
            .args(["--model", &self.model, "--effort", &self.effort])
            // claude asks tazuna (stdio) instead of a terminal it does not have; "full" never asks
            .args(["--permission-prompt-tool", "stdio", "--allow-dangerously-skip-permissions", "--permission-mode", self.turn_mode().0])
            .args(["--setting-sources", self.setting_sources()]);
        for d in &self.add_dirs {
            cmd.arg("--add-dir").arg(d);
        }
        // the `earlier` tool only reads this project's recordings: it never asks
        let earlier = self.earlier_env();
        let alone = matches!(self.profile, Profile::Repo | Profile::RepoLean);
        let its = format!("mcp__{}__earlier", if alone { HISTORY } else { "lean" });
        // nor the page's: it asks about the sites and presses there itself (browse.rs)
        let page = if self.browses() { crate::browse::TOOL } else { "" };
        self.ears = self.hears();
        self.eyes = false; // (Claude sees)
        let ears = if self.ears { crate::hear::TOOL } else { "" };
        // (nor making a picture: what it may cost is asked about by itself, make.rs)
        self.maker = self.makes();
        self.kinds = if self.maker { crate::make::on() } else { vec![] };
        let maker = if self.maker { crate::make::TOOL } else { "" };
        let allowed = [self.turn_mode().1, if earlier.is_empty() { "" } else { &its }, page, ears, maker, if led.is_some() { crate::team::TOOLS } else { "" }].into_iter().filter(|a| !a.is_empty()).collect::<Vec<_>>().join(",");
        if !allowed.is_empty() {
            cmd.args(["--allowedTools", &allowed]);
        }
        for k in EARLIER_VARS {
            cmd.env_remove(k);
        }
        // the user's commands and skills made with /create (behave.rs), as a plugin where claude runs them itself
        if self.claude_commands() && let Some(d) = crate::behave::plugin_dir() {
            cmd.arg("--plugin-dir").arg(d);
        }
        // benchmarks (TAZUNA_NO_WEB): Claude's web search runs on Anthropic's servers, past any local network jail; OMP
        // found a held-out task's fix PR with it (2026-11-14)
        let no_web = std::env::var_os("TAZUNA_NO_WEB").is_some().then_some("WebSearch,WebFetch");
        // a helper hands nothing on, asks the user nothing itself and stays in its folder, as claude's own subagents
        let alone_here = self.helper.is_some().then_some("Agent,Task,AskUserQuestion,EnterPlanMode,EnterWorktree,ScheduleWakeup,CronCreate");
        let without: Vec<&str> = no_web.into_iter().chain(alone_here).collect();
        if !without.is_empty() {
            cmd.args(["--disallowedTools", &without.join(",")]);
        }
        // `--connectors` lets them in (2026-11-06): Claude Code now defers MCP tools (names only until one is used), and
        // the user's set (Jira, Slack, Claude Docs, 8 waiting for a login) measured 22.3k tokens a call against 18.3k
        if !matches!(self.profile, Profile::Lean | Profile::Chat) && !self.user_settings && !self.connectors {
            // MCP servers from the repo's .mcp.json only: without this, the user's claude.ai connectors (they come with the
            // account, not a settings file) load too, ~40k tokens of tool schemas per turn in a personal setup
            cmd.arg("--strict-mcp-config");
            let mcp = self.cwd.join(".mcp.json");
            if std::fs::symlink_metadata(&mcp).is_ok_and(|m| m.file_type().is_file()) {
                cmd.arg("--mcp-config").arg(&mcp);
            }
        }
        match self.profile {
            Profile::Repo => {
                // Claude Code's own prompt and tools; it loads the repo's CLAUDE.md (nested files, @imports), settings,
                // hooks and skills itself. Per-machine prompt sections move to the first message for cross-session caching.
                cmd.arg("--exclude-dynamic-system-prompt-sections");
                if self.repo_tools_core {
                    cmd.args(["--tools", &self.with_artifact(REPO_CORE_TOOLS)]);
                }
                let boss = self.boss.is_some();
                if let Some((url, key_env, model)) = self.explorer_provider.as_ref().filter(|_| !boss) {
                    let exe = std::env::current_exe().context("locating the tazuna binary")?;
                    let server = json!({"mcpServers": {"explore": {"type": "stdio", "command": exe,
                        "args": ["explore-mcp", "--url", url, "--key-env", key_env, "--model", model, "--effort", "max"],
                        "env": {"TAZUNA_EXPLORER_COSTS": self.explorer_costs}}}});
                    cmd.arg("--mcp-config").arg(server.to_string());
                }
                let strict = std::env::var_os("TAZUNA_EXPLORER_STRICT").is_some();
                // a conversation with helpers (team.rs): its reader is the explorer, on the model the settings give it
                let own = led.and(self.team.as_ref()).map(|t| t.agents());
                let explorer = match &own {
                    Some(own) => own.get("explorer").and_then(|a| a["model"].as_str()).map(String::from),
                    None => self.explorer.clone(),
                };
                let explore_rule = self.explorer_provider.as_ref().map(|_| EXPLORE_TOOL_RULE)
                    .or(explorer.as_ref().map(|_| if strict { EXPLORER_STRICT_RULE } else { EXPLORER_RULE }));
                // only where verify can test the repo: the rule tells claude that tazuna runs the tests at the end
                let scoped = self.test_scope && verify::covers(&self.own_checks(), &self.cwd);
                let pick = if boss && self.boss_pick {
                    Some(boss_pick_rule(self.boss.as_deref().unwrap_or("haiku"), BOSS_STRONG))
                } else {
                    (boss && self.boss_escalate).then(|| boss_escalate_rule(BOSS_STRONG))
                };
                let lessons = self.lessons.then(|| crate::lessons::load(&self.cwd)).flatten();
                // experiment (TAZUNA_READ_CALLERS): Opus at low read about half of what Claude Code read and missed code
                // paths (k6's archive and cloud commands, hugo's template boundaries), 2026-11-10
                let callers = std::env::var_os("TAZUNA_READ_CALLERS").is_some().then_some(CALLERS_RULE);
                // experiment (TAZUNA_WRITE_TESTS): with the test rule, Opus at medium wrote a third less test code than
                // Claude Code (1,743 against 2,620 lines over 18 runs) and the judge's tests score was 0.50 lower, the
                // bulk of the gap (2026-11-10): the rule may read as "tazuna does the testing"
                let write_tests = (scoped && std::env::var_os("TAZUNA_WRITE_TESTS").is_some()).then_some(WRITE_TESTS_RULE);
                // every command, flag or API the task names, and their error cases (0.1.96): Claude Code tested each one
                // the k6 task names and hugo's error case in every run, tazuna missed `k6 cloud run` in all; with the rule,
                // six tasks at Opus medium: judge 6.67 like Claude Code's (6.39 before), cost +9%, still 25% under Claude
                // Code's (2026-11-11). TAZUNA_NO_COVER_ALL turns it off (bench baselines)
                let cover_all = std::env::var_os("TAZUNA_NO_COVER_ALL").is_none().then_some(COVER_ALL_RULE);
                let direct = std::env::var_os("TAZUNA_DIRECT_ANSWERS").is_some().then_some(DIRECT_RULE);
                let narrow = (!scoped && std::env::var_os("TAZUNA_WIDE_CHECKS").is_none()).then_some(NARROW_CHECKS_RULE);
                let quick = (!scoped && std::env::var_os("TAZUNA_QUICK_BUILD").is_some()).then_some(QUICK_BUILD_RULE);
                // live only (a bench task stays in its repository), where claude has its worktree tools
                let worktree = (self.mode != "headless" && !boss && !self.repo_tools_core).then_some(WORKTREE_RULE);
                let rule = led.is_some_and(|l| l.auto).then(|| self.team.as_ref().map(|t| t.rule())).flatten();
                let append: Vec<&str> = [direct, callers, self.self_review.then_some(FINISH_RULES), boss.then_some(BOSS_RULE), pick.as_deref(), explore_rule.filter(|_| !boss), self.tester.as_ref().filter(|_| !boss).map(|_| TESTER_RULE), self.batch_calls.then_some(BATCH_RULE), (scoped && std::env::var_os("TAZUNA_TEST_SCOPE_RULE").is_some()).then_some(TEST_SCOPE_RULE), narrow, quick, write_tests, cover_all, lessons.as_deref(), (self.history && has_history(&self.cwd)).then_some(HISTORY_RULE), worktree, self.window.then_some(WINDOW_RULE), self.from_afar.then_some(NO_PAGE_RULE), rule.as_deref(), Some(self.alone_note.as_str()).filter(|n| !n.is_empty())]
                    .into_iter()
                    .flatten()
                    .collect();
                if !append.is_empty() {
                    cmd.args(["--append-system-prompt", &append.join("\n")]);
                }
                if let Some(m) = self.boss.as_deref() {
                    // the workers at medium unless told otherwise: at the session's xhigh they cost 46% more than no boss
                    // at all and scored no better; medium was the cheapest and best (2026-11-02)
                    let strong = (self.boss_pick || self.boss_escalate).then_some(BOSS_STRONG);
                    cmd.args(["--agents", &subagents(Some(m), Some(m), Some(m), Some(self.boss_effort.as_deref().unwrap_or(BOSS_EFFORT)), strong, scoped)]);
                } else if let Some(own) = own.filter(|o| !o.is_empty()) {
                    let base = subagents(explorer.as_deref(), self.tester.as_deref(), None, Some(BOSS_EFFORT), None, scoped);
                    let mut agents: serde_json::Map<String, Value> = serde_json::from_str(&base)?;
                    for (name, a) in own {
                        match agents.get_mut(&name) {
                            // (the explorer's own words stay: the same agent as without helpers)
                            Some(e) => e["effort"] = a["effort"].clone(),
                            None => drop(agents.insert(name, a)),
                        }
                    }
                    cmd.args(["--agents", &Value::Object(agents).to_string()]);
                } else if explorer.is_some() || self.tester.is_some() {
                    // the explorer and tester at medium too: without an effort of their own they ran at the session's (xhigh
                    // in the user's sessions), where the boss's Haiku workers cost 2.3x medium for no better score
                    cmd.args(["--agents", &subagents(explorer.as_deref(), self.tester.as_deref(), None, Some(BOSS_EFFORT), None, scoped)]);
                }
            }
            Profile::RepoLean => {
                // Claude Code loads CLAUDE.md (and its @imports) itself, but not AGENTS.md: that one goes in the prompt
                let mut prompt = self.mid_prompt();
                prompt.push_str(CHECK_RULES);
                let imported = ["CLAUDE.md", ".claude/CLAUDE.md"].iter().any(|f| std::fs::read_to_string(self.cwd.join(f)).is_ok_and(|t| t.contains("@AGENTS.md")));
                if self.project_instructions && !imported {
                    let (text, bytes, sources) = self.instructions(&["AGENTS.md"]);
                    prompt.push_str(&text);
                    self.instructions_used = (bytes, sources);
                }
                let tools = if self.connectors { "Bash,Read,Edit,Write,Grep,Glob,Skill,ToolSearch" } else { "Bash,Read,Edit,Write,Grep,Glob,Skill" };
                cmd.arg("--system-prompt-file").arg(prompt_file(&prompt)?).args(["--tools", &self.with_artifact(tools)]);
            }
            Profile::Chat => {
                // the general set's "Opus alone": a one-line prompt, no tools, no settings, MCP or skills
                cmd.args(["--strict-mcp-config", "--disable-slash-commands", "--tools", &self.with_artifact("")])
                    .arg("--system-prompt")
                    .arg(self.with_note(chat_prompt(&self.today(), None)));
            }
            Profile::Lean => {
                let mut prompt = self.mid_prompt();
                // neither in a handed-over turn, whose fetch goes out without a question (nothing of the project goes with it)
                if self.project_instructions && self.handoff.is_none() {
                    let (text, bytes, sources) = self.instructions(&["CLAUDE.md", ".claude/CLAUDE.md", "AGENTS.md"]);
                    prompt.push_str(&text);
                    self.instructions_used = (bytes, sources);
                }
                // its slash commands are off: the user's skills listed here, their commands expanded by tazuna (behave.rs)
                if self.handoff.is_none() {
                    prompt.push_str(&crate::behave::skills_prompt(&crate::behave::skills(&self.cwd, self.behave_scope())));
                }
                // the lean tools are this binary's `mcp` mode
                let exe = std::env::current_exe().context("locating the tazuna binary")?;
                // a handed-over turn may need the web (a chat's question about live data): the lean tools' fetch
                let mut env = json!({"LEAN_BASH_CAP": self.bash_cap.to_string()});
                if self.mode == "headless" {
                    env["TAZUNA_HEADLESS"] = json!("1"); // a server the task is to leave running stays (mcp.rs `keep`)
                }
                if self.handoff.is_some() {
                    env["LEAN_FETCH"] = json!("1");
                }
                // (its shell sends a browser nobody would see to the page in the window: mcp.rs `hidden_browser`)
                if self.browses() {
                    env["TAZUNA_PAGE"] = json!("1");
                }
                // earlier conversations: the tool that finds and reads them
                for (k, v) in &earlier {
                    env[*k] = json!(v);
                }
                let mcp = json!({"mcpServers": {"lean": {"type": "stdio", "command": exe, "args": ["mcp"], "env": env}}}).to_string();
                // cc-mid: lean prompt and tools, no skills or other MCP servers
                if !self.connectors {
                    cmd.arg("--strict-mcp-config");
                }
                cmd.arg("--disable-slash-commands")
                    .arg("--system-prompt-file")
                    .arg(prompt_file(&prompt)?)
                    .args(["--tools", &self.with_artifact(match (self.handoff.is_some(), self.connectors) {
                        // a handed-over turn: claude's web search, and no Grep or Glob, which read the folder without a question
                        (true, false) => "WebSearch",
                        (true, true) => "WebSearch,ToolSearch",
                        (false, false) => "Grep,Glob",
                        (false, true) => "Grep,Glob,ToolSearch",
                    }), "--mcp-config", &mcp]);
            }
        }
        // `/mcp on`: the user's own servers too (tazuna's list, for every model); remote ones through `tazuna mcp-proxy`.
        // Without ToolSearch claude sends every MCP tool's full definition: the lean profiles add it while MCP is on
        // (+150 tokens; claude then sends a large set as names only, as in the repo profile).
        if let Some(c) = self.connectors.then(crate::mcpc::claude_config).flatten() {
            cmd.arg("--mcp-config").arg(c);
        }
        if let Some(p) = &self.extra_mcp {
            cmd.arg("--mcp-config").arg(p);
        }
        // the repo profiles have Claude Code's tools, not the lean ones: a server with the `earlier` tool alone
        if alone && !earlier.is_empty() {
            let exe = std::env::current_exe().context("locating the tazuna binary")?;
            let mut env = json!({"LEAN_TOOLS": "earlier"});
            for (k, v) in &earlier {
                env[*k] = json!(v);
            }
            cmd.arg("--mcp-config").arg(json!({"mcpServers": {HISTORY: {"type": "stdio", "command": exe, "args": ["mcp"], "env": env}}}).to_string());
        }
        // the page in the window, who listens to recordings and who makes pictures: tazuna is their server itself, over claude's own control channel
        if self.browses() || self.ears || self.maker || led.is_some() {
            cmd.arg("--mcp-config").arg(json!({"mcpServers": {crate::browse::SERVER: {"type": "sdk", "name": crate::browse::SERVER}}}).to_string());
        }
        let mut settings = json!({});
        if self.diagnostics && self.profile != Profile::Chat && !matches!(self.own_checks(), verify::Mode::Off) {
            if self.diag_dir.is_none() {
                self.diag_dir = Some(diag::prepare(&self.cwd)?);
            }
            let exe = std::env::current_exe().context("locating the tazuna binary")?;
            settings = serde_json::from_str(&diag::settings(&exe, self.diag_dir.as_ref().expect("set above")))?;
        }
        if self.boss.is_some() && self.profile == Profile::Repo {
            let exe = std::env::current_exe().context("locating the tazuna binary")?;
            let q = crate::platform::sh_quote(&exe);
            settings["hooks"]["PreToolUse"] = json!([{"matcher": "", "hooks": [{"type": "command", "command": format!("{q} boss-hook")}]}]);
        }
        if self.rtk && !matches!(self.profile, Profile::Lean | Profile::Chat) {
            // the hook rtk's own `rtk init` installs for Claude Code: it rewrites a Bash command to run through rtk
            let mut pre = settings["hooks"]["PreToolUse"].as_array().cloned().unwrap_or_default();
            pre.push(json!({"matcher": "Bash", "hooks": [{"type": "command", "command": "rtk hook claude"}]}));
            settings["hooks"]["PreToolUse"] = json!(pre);
        }
        if self.pauses() && self.profile != Profile::Chat && let Some(h) = self.pause_hook()? {
            let mut pre = settings["hooks"]["PreToolUse"].as_array().cloned().unwrap_or_default();
            pre.push(h);
            settings["hooks"]["PreToolUse"] = json!(pre);
        }
        if let Some(m) = &self.advisor {
            settings["advisorModel"] = json!(m);
        }
        // in auto (and full, which a switch can turn into auto) every command comes to tazuna: an allow rule in the
        // project's claude settings ("Bash(git push:*)") would let a force push run unasked (review, 2026-11-23). Ask
        // rules win over allow rules; the other modes keep the user's rules as claude reads them. The same for an edit of
        // the places auto asks about (risky.rs `kept`).
        // ponytail: a process started in ask, edits or plan and switched to auto keeps those rules; restart it if that matters
        if matches!(self.permission_mode.as_str(), "auto" | "bypassPermissions") && self.mode != "headless" && self.handoff.is_none() {
            settings["permissions"]["ask"] = json!(["Bash", "Monitor", "mcp__lean__bash", "Edit(~/.ssh/**)", "Edit(~/.config/tazuna/hooks.json)", "Edit(//**/.git/**/hooks/**)"]);
        }
        // an automation's run: every call comes here (`alone_refuses`), whatever the project's settings allow
        if self.alone.as_deref().is_some_and(|m| m != "all") {
            settings["permissions"]["ask"] = json!(["*", "mcp__*", "Bash", "Monitor", "Edit", "Write", "NotebookEdit", "WebFetch"]);
        }
        if settings != json!({}) {
            cmd.args(["--settings", &settings.to_string()]);
        }
        if let Some(id) = &self.session_id {
            cmd.args(["--resume", id]);
            // after a conversation rewind: the session up to that reply, as a fork (the original stays as it was)
            if let Some(at) = self.resume_at.take() {
                cmd.args(["--resume-session-at", &at, "--fork-session"]);
            } else if std::mem::take(&mut self.fork_next) {
                cmd.arg("--fork-session");
            }
        }
        if self.mode != "headless" {
            cmd.env("CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING", "1"); // /rewind's file checkpoints
        }
        self.start(cmd)
    }

    /// The own loop's engine on a resumed session (`-c`, `--resume`, or started again mid-session): it reads the history it
    /// saved (until 0.1.119 it was never passed, and an own-loop session always started empty). The chat profile's engine
    /// too: it resumed without the two below, so an edit or a retry there kept the message it went back before (review 12).
    fn own_resume(&mut self, cmd: &mut Command) {
        cmd.arg("--attached"); // it ends with this process (engine.rs)
        if let Some(id) = &self.session_id {
            cmd.args(["--resume", id]);
            // "edit from here", a retry: the history up to before that message, in a fork (the original stays as it was)
            if let Some(at) = self.resume_at.take() {
                cmd.args(["--resume-before", &at, "--fork-session"]);
            } else if std::mem::take(&mut self.fork_next) {
                cmd.arg("--fork-session"); // a side chat
            }
        }
    }

    /// Starts the agent process and the threads that read its output.
    fn start(&mut self, mut cmd: Command) -> Result<()> {
        // (a tazuna one of its commands runs is this conversation's work, not one beside it: beside.rs)
        cmd.env(crate::beside::INSIDE, "1");
        // without the terminal, so nothing the agent's commands start prints over the screen (platform::detach)
        let claude = cmd.get_program() == "claude";
        let mut child = crate::platform::detach(&mut cmd)
            .current_dir(&self.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| match e.kind() {
                // what to do, not the OS's "No such file or directory (os error 2)" (design review 13)
                std::io::ErrorKind::NotFound if claude => anyhow::anyhow!(crate::models::CLAUDE_MISSING),
                _ => anyhow::Error::new(e).context(if claude { "starting claude" } else { "starting the model's process" }),
            })?;
        let (stdout, mut stderr) = (child.stdout.take().context("stdout")?, child.stderr.take().context("stderr")?);
        let g = self.generation;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send((g, Msg::Line(line))).is_err() {
                    return;
                }
            }
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut err = String::new();
            let _ = stderr.read_to_string(&mut err);
            let _ = tx.send((g, Msg::Exited(err)));
        });
        self.stdin = child.stdin.take();
        (self.warming, self.warm_off) = (None, false);
        crate::platform::claude_runs(claude.then(|| child.id()));
        self.child = Some(child);
        self.own_engine = !claude;
        self.shell_dir = Some(self.cwd.clone());
        Ok(())
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        for d in [self.diag_dir.take(), self.pause_dir.take()].into_iter().flatten() {
            let _ = std::fs::remove_dir_all(d);
        }
        if let Some(p) = self.extra_mcp.take() {
            let _ = std::fs::remove_file(p);
        }
        // (a helper's too: what it cost so far is in no other log)
        if !self.quiet() || self.helper.is_some() {
            self.leave("");
        }
        // its helpers end with it, each with its own process
        self.crew.tell_all(|| crate::team::Word::End);
        let until = Instant::now() + std::time::Duration::from_secs(2);
        while self.crew.working() && Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // what they had cost, for this conversation when it is opened again
        while let Ok((_, m)) = self.rx.try_recv() {
            if let Msg::Page(v) = m && v.get("helped").is_some() {
                self.page_says(v);
            }
        }
        if self.helper.is_none() {
            crate::sync::leave();
        }
        let running = self.left.unwrap_or(!self.runs.is_empty());
        if let Some(mut c) = self.child.take() {
            // quitting mid-run (ctrl-d): the engine's command runs in a process group of its own, which killing the engine
            // does not reach. Stop the run first and close stdin, and give the engine a moment to kill the command, save its
            // history and end. claude's tool server does it by itself once claude is gone (mcp.rs `serve_in`).
            if self.own_engine && running && let Some(mut stdin) = self.stdin.take() {
                let stop = json!({"type": "control_request", "request_id": "quit", "request": {"subtype": "interrupt"}});
                let _ = writeln!(stdin, "{stop}").and_then(|_| stdin.flush());
                drop(stdin);
                let until = Instant::now() + std::time::Duration::from_millis(500);
                while Instant::now() < until && matches!(c.try_wait(), Ok(None)) {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// The machine's name, in each run's log row: runs from several machines (synced to one for analysis) stay apart.
fn host() -> &'static str {
    static HOST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HOST.get_or_init(|| {
        Command::new("hostname").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|h| !h.is_empty())
            .unwrap_or_else(|| "unknown".into())
    })
}

/// This machine in each run's log row, beside its name, which changes with the network (one Mac had four in ten weeks): a
/// random number made once, so the runs of several machines can be added up without counting one twice. It is sent nowhere.
fn machine() -> Option<&'static str> {
    static ID: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    // (a test never writes to the user's own folder)
    ID.get_or_init(|| if cfg!(test) { None } else { machine_in(&data_dir().ok()?) }).as_deref()
}

/// The number kept in `dir`, made where there is none. Two that start at once agree: the file comes whole, and the first stays.
fn machine_in(dir: &Path) -> Option<String> {
    let file = dir.join("machine");
    let kept = || std::fs::read_to_string(&file).ok().map(|t| t.trim().to_string()).filter(|t| t.len() == 16 && t.bytes().all(|b| b.is_ascii_hexdigit()));
    if let Some(id) = kept() {
        return Some(id);
    }
    let id: String = crate::platform::random::<8>().iter().map(|b| format!("{b:02x}")).collect();
    let new = dir.join(format!("machine.{id}"));
    std::fs::write(&new, &id).ok()?;
    // a link never replaces a file that is there; one that is there and damaged is replaced
    if std::fs::hard_link(&new, &file).is_err() && kept().is_none() {
        std::fs::rename(&new, &file).ok()?;
    }
    std::fs::remove_file(&new).ok();
    kept()
}

fn data_dir() -> Result<PathBuf> {
    let d = crate::labels::dir()?;
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

/// claude's own state file (~/.claude.json, or in CLAUDE_CONFIG_DIR where that is set).
fn claude_config() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(|d| PathBuf::from(d).join(".claude.json")).or_else(|| crate::platform::home().map(|h| h.join(".claude.json")))
}

/// The worktree claude keeps session `id` in: the `worktreePath` of the `activeWorktreeSession` with that `sessionId` under
/// any project in claude's state `file`, read only. Some(None) where the file lists none for it; None where it cannot be
/// read (missing, unreadable, not JSON).
pub fn claude_worktree(file: &Path, id: &str) -> Option<Option<String>> {
    let text = std::fs::read_to_string(file).ok().filter(|_| !id.is_empty())?;
    // most turns: the session is not in it at all, and the file (a few hundred KB) needs no parse
    if !text.contains(id) {
        return Some(None);
    }
    let v: Value = serde_json::from_str(&text).ok()?;
    Some(v["projects"].as_object().into_iter().flat_map(|p| p.values()).map(|p| &p["activeWorktreeSession"])
        .find(|a| a["sessionId"] == id).and_then(|a| a["worktreePath"].as_str().map(String::from)))
}

/// A folder as `/add-dir` names it: `~` for the home folder, else from the project's folder (not resolved).
fn expand_dir(path: &str, cwd: &Path) -> Result<PathBuf> {
    let path = path.trim().trim_matches(['"', '\'']);
    if path.is_empty() {
        bail!("which folder? /add-dir PATH");
    }
    Ok(match path.strip_prefix('~').filter(|r| r.is_empty() || r.starts_with(['/', '\\'])) {
        Some(r) => crate::platform::home().context("no home folder")?.join(r.trim_start_matches(['/', '\\'])),
        None => cwd.join(path),
    })
}

/// Folders that are too wide to add, with all below them: the system's own and what holds keys (the home folder's, below).
const SYSTEM_DIRS: [&str; 26] = ["/system", "/usr", "/bin", "/sbin", "/etc", "/dev", "/proc", "/sys", "/boot", "/lib", "/lib64", "/library",
    "/applications", "/opt", "/snap", "/root", "/private/etc", "/private/var/db", "/private/var/log", "/var/db", "/var/lib", "/var/log",
    "c:/windows", "c:/program files", "c:/program files (x86)", "c:/programdata"];
/// Folders too wide to add themselves (the ones in them may be fine: a project on another disk, a temporary folder).
const WIDE_DIRS: [&str; 10] = ["/private", "/var", "/private/var", "/tmp", "/private/tmp", "/volumes", "/users", "/home", "/mnt", "/media"];

/// A folder `/add-dir` may add, resolved: an existing folder outside the project, and not one that opens the machine or
/// the user's keys to the agent: /, a drive, the home folder or one that holds it, a system folder, a key store.
pub fn checked_dir(path: &str, cwd: &Path) -> Result<PathBuf> {
    let p = expand_dir(path, cwd)?;
    let p = p.canonicalize().map_err(|_| anyhow::anyhow!("no such folder: {}", p.display()))?;
    if !p.is_dir() {
        bail!("not a folder: {}", p.display());
    }
    if p.starts_with(cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf())) {
        bail!("{} is in the project already", p.display());
    }
    // compared case-blind (macOS and Windows disks), on forward slashes, without Windows' \\?\ prefix
    let s = p.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/").to_lowercase();
    let under = |d: &str| s == d || s.starts_with(&format!("{d}/"));
    let home = crate::platform::home().and_then(|h| h.canonicalize().ok());
    let keys = home.as_ref().is_some_and(|h| crate::sandbox::CREDENTIALS.iter().chain(&["Library"]).any(|c| p.starts_with(h.join(c))) && !p.starts_with(h.join(crate::sandbox::WORKTREES)));
    if p.parent().is_none() || home.as_ref().is_some_and(|h| h.starts_with(&p)) || SYSTEM_DIRS.iter().any(|d| under(d)) || WIDE_DIRS.contains(&s.as_str()) || keys {
        bail!("can't add {}: the home folder, /, system folders and key stores stay out of the agent's reach", p.display());
    }
    Ok(p)
}

/// More than this much instruction text is cut (it is re-sent, cached, on every turn).
const MAX_INSTRUCTIONS: usize = 80_000;

/// The repo's own instructions for agents: root CLAUDE.md, .claude/CLAUDE.md and AGENTS.md in full, nested ones listed so
/// the agent reads them when it works in that directory (like Claude Code, which loads nested files lazily).
/// Returns (text for the system prompt, bytes included, files included).
// ponytail: no `@file` import expansion; add it when a repo relies on imports
/// The prompt as a file for `claude --system-prompt-file`, named by its content, in `~/.cache/tazuna/prompts` (0700): on
/// the command line, the repo's instructions in it made the process a match for an agent's `pkill -f`; in a shared temp
/// dir (/tmp on Linux) another user could plant the file or a symlink at the guessable name.
// ponytail: one small file per distinct prompt is kept; prune by age if the folder ever grows
fn prompt_file(prompt: &str) -> Result<PathBuf> {
    use std::hash::{Hash, Hasher};
    let dir = crate::platform::home().context("HOME")?.join(".cache/tazuna/prompts");
    crate::platform::private_dir(&dir, true).context("creating the prompt folder")?;
    crate::platform::make_private(&dir); // also when it existed
    let mut h = std::collections::hash_map::DefaultHasher::new();
    prompt.hash(&mut h);
    let path = dir.join(format!("{:016x}.md", h.finish()));
    if std::fs::read_to_string(&path).ok().as_deref() != Some(prompt) {
        // written beside and renamed: a reader never sees half a prompt
        let tmp = dir.join(format!("{:016x}.{}.tmp", h.finish(), std::process::id()));
        let mut f = crate::platform::private_file(&tmp, false).context("writing the prompt file")?;
        std::io::Write::write_all(&mut f, prompt.as_bytes())?;
        std::fs::rename(&tmp, &path).context("writing the prompt file")?;
    }
    Ok(path)
}

#[cfg(test)]
fn project_instructions(cwd: &Path, names: &[&str]) -> (String, usize, Vec<String>) {
    project_instructions_from(cwd, names, None)
}

/// The tracked files matching `patterns` (`*CLAUDE.md`) below the root, `.claude/` left out (it is read whole).
fn instruction_files(cwd: &Path, patterns: &[impl AsRef<std::ffi::OsStr>]) -> Vec<String> {
    Command::new("git")
        .args(["ls-files", "--"])
        .args(patterns)
        .current_dir(cwd)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.contains('/') && !l.starts_with(".claude/")).map(String::from).collect())
        .unwrap_or_default()
}

/// `listed`: `instruction_files` for `*CLAUDE.md` and `*AGENTS.md`, read earlier; None reads them now.
fn project_instructions_from(cwd: &Path, names: &[&str], listed: Option<&[String]>) -> (String, usize, Vec<String>) {
    let mut body = String::new();
    let mut files = Vec::new();
    let root = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    for &name in names {
        // regular files that really live inside the repo: a symlinked file or directory (e.g. `.claude` -> ~/.ssh) could
        // otherwise put any file on the machine into the prompt
        let path = cwd.join(name);
        let inside = path.canonicalize().is_ok_and(|real| real.starts_with(&root) && real == root.join(name));
        if !inside || !std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        if text.trim().is_empty() || body.contains(text.trim()) {
            continue;
        }
        body.push_str(&format!("\n\n## From {name}\n\n{}", text.trim()));
        files.push(name.to_string());
    }
    let mut patterns: Vec<String> = names.iter().map(|n| format!("*{}", n.rsplit('/').next().unwrap_or(n))).collect();
    patterns.dedup();
    // a pathspec's `*` also matches `/`: `*AGENTS.md` is every path that ends so
    let nested: Vec<String> = match listed {
        Some(all) => all.iter().filter(|l| patterns.iter().any(|p| l.ends_with(&p[1..]))).take(30).cloned().collect(),
        None => instruction_files(cwd, &patterns).into_iter().take(30).collect(),
    };
    if files.is_empty() && nested.is_empty() {
        return (String::new(), 0, files);
    }
    if body.len() > MAX_INSTRUCTIONS {
        let cut = body.char_indices().map(|(i, _)| i).take_while(|&i| i <= MAX_INSTRUCTIONS).last().unwrap_or(0);
        body.truncate(cut);
        body.push_str("\n\n[tazuna: instructions cut here; read the rest of the file if you need it]");
    }
    let mut text = format!("\n\n# Project instructions\n\nThe repository's own instructions for coding agents. Follow them.{body}");
    if !nested.is_empty() {
        text.push_str(&format!("\n\nMore instruction files in this repo; read the one for a directory before you edit there: {}", nested.join(", ")));
    }
    let bytes = text.len();
    (text, bytes, files)
}

/// Live mode only runs where every change can be reviewed and undone.
pub fn in_git_repo() -> bool {
    std::env::current_dir().is_ok_and(|d| crate::platform::repo(&d).is_some())
}

/// The project's own checks were not run: why, and how to allow them (the window has a button for it).
pub fn held_line(what: &str, window: bool) -> Value {
    let how = if window { "Allow them below the conversation" } else { "/verify on allows it here" };
    json!({"type": "harness_info", "text": format!("tazuna is new in this folder, so it does not run the project's own checks ({what}) by itself. {how}, if you trust this code")})
}

/// The own loop's first line: the model by name. A repo's CLAUDE.md ("This file provides guidance to Claude Code") made
/// DeepSeek answer "I'm Claude, made by Anthropic" (2026-11-05): with no name given, a model takes the one the prompt
/// suggests. TAZUNA_NO_IDENTITY leaves it out (the A/B).
fn identity(model: &str, url: &str) -> String {
    let host = url.split("//").nth(1).unwrap_or(url).split('/').next().unwrap_or_default();
    format!("You are {model}, run by tazuna through {host}. Instructions below that address Claude or Claude Code apply to you as this repo's coding agent.\n\n")
}

#[cfg(test)]
mod tests {
    use super::{held_line, words};

    /// A project's own checks run by themselves where the user has allowed it, and what they would be is said once elsewhere.
    #[cfg(unix)]
    #[test]
    fn a_new_folders_checks_wait_for_a_yes() {
        use crate::verify::Mode;
        let (mut live, dir) = stub::live("held-checks");
        let kind = |l: &Live| match l.own_checks() { Mode::Off => "off", Mode::Auto => "auto", Mode::Command(_) => "command" };
        (live.verify, live.checks_ok) = (Mode::Auto, false);
        for (mode, runs) in [("default", "off"), ("plan", "off"), ("acceptEdits", "off"), ("auto", "off"), ("bypassPermissions", "auto")] {
            live.set_mode(mode);
            assert_eq!(kind(&live), runs, "{mode}");
        }
        live.set_mode("auto");
        live.verify = Mode::Command("make check".into());
        assert_eq!(kind(&live), "command", "the user's own");
        // a change with a test to it: not run, said, and said once
        std::fs::write(dir.join("Cargo.toml"), "").unwrap();
        live.verify = Mode::Auto;
        live.checks_held = verify::would(&live.verify, &dir, None);
        assert_eq!(live.checks_held.as_deref(), Some("cargo test"));
        assert!(held_line("cargo test", false)["text"].as_str().unwrap().contains("(cargo test) by itself. /verify on allows it here"));
        live.checks_ok = true;
        assert_eq!(kind(&live), "auto");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_recording_that_cannot_be_written_is_said_once_and_goes_on_later() {
        let (mut live, dir) = stub::live("cut-rec");
        live.record(json!({"type": "harness_info", "text": "one"}));
        let file = live.rec_path.clone();
        live.rec = File::open(&file).unwrap(); // (to read alone: each write fails)
        live.record(json!({"type": "harness_info", "text": "two"}));
        live.record(json!({"type": "harness_info", "text": "three"}));
        let said: Vec<String> = live.poll().into_iter().filter(|e| e.1["error"] == true).map(|e| e.1["text"].to_string()).collect();
        assert!(said.len() == 1 && said[0].contains("cannot be saved"), "{said:?}");
        // half a line reached the disk, then there is room again
        live.rec = std::fs::OpenOptions::new().append(true).open(&file).unwrap();
        live.rec.write_all(b"{\"t\":5,\"e\":{\"ty").unwrap();
        live.record(json!({"type": "harness_info", "text": "four"}));
        live.record(json!({"type": "harness_info", "text": "five"}));
        let r = crate::replay::Replay::load(&file, true).unwrap();
        let texts: Vec<&str> = r.events().iter().filter_map(|e| e.1["text"].as_str()).collect();
        assert_eq!((texts, r.damaged), (vec!["one", "four", "five"], 1));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn what_a_run_may_do_alone() {
        let cwd = std::env::current_dir().unwrap();
        let tmp = std::env::temp_dir().join("tazuna-alone.txt");
        let (sh, file) = (|c: &str| json!({"command": c}), |p: &str| json!({"file_path": p}));
        for (may, tool, input, ok) in [
            ("read", "Bash", sh("git log -3"), true), ("read", "bash", sh("git commit -am x"), false), ("read", "mcp__lean__bash", sh("ls"), true), ("read", "Monitor", sh("git push"), false), ("folder", "Monitor", sh("git push --force"), false),
            ("read", "Edit", file("src/main.rs"), false), ("read", "mcp__lean__write", json!({"path": "a.txt"}), false), ("read", "Write", file(&tmp.to_string_lossy()), true), ("read", "WebFetch", json!({}), true),
            ("read", "RemoteTrigger", json!({}), false), ("copy", "CronCreate", json!({}), false), ("folder", "SomethingNew", json!({}), false), ("read", "Agent", json!({}), true),
            ("read", "mcp__slack__slack_read_thread", json!({}), true), ("read", "mcp__jira__getJiraIssue", json!({}), true), ("read", "mcp__jira__addCommentToJiraIssue", json!({}), false), ("read", "mcp__x__frobnicate", json!({}), false),
            ("read", "mcp__x__set_target", json!({}), false), ("read", "mcp__x__get_address", json!({}), true), ("read", "mcp__x__get_and_archive", json!({}), false),
            ("read", "mcp__db__execute_query", json!({"query": "select * from users"}), true), ("read", "mcp__db__execute_query", json!({"query": "delete from users"}), false), ("read", "mcp__db__query", json!({"sql": "DROP TABLE x"}), false),
            ("read", "mcp__docs__query", json!({"query": "how to update a page"}), true),
            ("copy", "Edit", file("src/main.rs"), true), ("copy", "Edit", file("../elsewhere.txt"), false), ("folder", "Write", file("/etc/hosts"), false), ("folder", "Edit", file(".git/hooks/pre-commit"), false),
            ("folder", "mcp__lean__write", json!({"file_path": "a.txt", "path": "/etc/hosts"}), false), ("folder", "Bash", sh("cp a .git/hooks/pre-commit"), false),
            ("folder", "Bash", sh("cargo build"), true), ("folder", "Bash", sh("rm -rf ~/x"), false), ("folder", "Bash", sh("echo x >> ~/.zshrc"), false), ("copy", "mcp__jira__addCommentToJiraIssue", json!({}), true),
            ("all", "Bash", sh("git push --force"), true), ("all", "Edit", file("/etc/hosts"), true), ("all", "AskUserQuestion", json!({}), false), ("folder", "AskUserQuestion", json!({}), false), ("all", "ExitPlanMode", json!({}), false),
        ] {
            assert_eq!(alone_refuses(may, tool, &input, &cwd, &[], Some(&cwd)).is_none(), ok, "{may} {tool} {input}");
        }
    }

    #[test]
    fn a_quoted_or_escaped_path_with_spaces_is_one_word() {
        assert_eq!(words(r#"see "/tmp/Screenshot 2026 at 10.00.png" and @'/a b.jpg' please"#),
            ["see", "/tmp/Screenshot 2026 at 10.00.png", "and", "@/a b.jpg", "please"]);
        assert_eq!(words(r"look at ~/Desktop/Screenshot\ 1.png now"), ["look", "at", "~/Desktop/Screenshot 1.png", "now"]);
        assert_eq!(words("it's fine, don't split"), ["it's", "fine,", "don't", "split"]);
        assert_eq!(words(r"C:\Users\me\shot.png"), [r"C:\Users\me\shot.png"]);
    }

    #[test]
    fn claude_commands_are_kept_by_folder() {
        let file = std::env::temp_dir().join(format!("tazuna-cmds-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        assert_eq!(super::claude_commands(&file, "/a"), None);
        super::save_claude_commands(&file, "/a", &["compact".into(), "my-skill".into()]);
        super::save_claude_commands(&file, "/b", &["init".into()]);
        assert_eq!(super::claude_commands(&file, "/a").unwrap(), ["compact", "my-skill"]);
        assert_eq!(super::claude_commands(&file, "/b").unwrap(), ["init"]);
        assert_eq!(super::claude_commands(&file, "/c"), None);
        std::fs::write(&file, "not json").unwrap();
        super::save_claude_commands(&file, "/a", &["clear".into()]);
        assert_eq!(super::claude_commands(&file, "/a").unwrap(), ["clear"]);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn message_ids_are_version_4_uuids() {
        let (a, b) = (super::new_uuid(), super::new_uuid());
        assert_ne!(a, b);
        let parts: Vec<&str> = a.split('-').collect();
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
        assert!(parts[2].starts_with('4') && "89ab".contains(&parts[3][..1]));
    }

    use super::*;

    #[test]
    fn a_recorded_piece_leaves_out_the_ids_it_repeats() {
        let piece = json!({"type": "stream_event", "event": {"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "{\"a\""}},
            "session_id": "s-1", "parent_tool_use_id": null, "uuid": "u-1", "api_message_id": "msg_1"});
        assert_eq!(*Live::recorded(&piece), json!({"type": "stream_event", "event": piece["event"]}), "the piece itself only");
        // a subagent's piece keeps its parent: the transcript files it under that call (session.rs)
        let mut sub = piece.clone();
        sub["parent_tool_use_id"] = json!("toolu_9");
        assert_eq!(Live::recorded(&sub)["parent_tool_use_id"], "toolu_9");
        // other events as they came: the reply's uuid and session id are read (rewind, resume)
        let reply = json!({"type": "assistant", "session_id": "s-1", "uuid": "u-2", "parent_tool_use_id": null, "message": {"content": []}});
        assert_eq!(*Live::recorded(&reply), reply);
    }

    #[test]
    fn a_picture_a_tool_returned_is_not_kept_in_the_recording() {
        let image = json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "aGVsbG8="}});
        let line = json!({"type": "text", "text": "[the picture a.png, shown to you with this result]"});
        let e = json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t", "content": [line, image]}, {"type": "text", "text": "x"}]}, "tool_use_result": [line, image]});
        let kept = Live::recorded(&e).into_owned();
        assert!(!kept.to_string().contains("aGVsbG8=") && kept.to_string().matches("the picture a.png").count() == 2, "{kept}");
        assert_eq!(kept["message"]["content"][0]["content"][1]["source"]["media_type"], "image/png");
        // a result of text, one that is a string, and a pasted picture of the user's own stay as they came
        for e in [json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": "ok"}]}, "tool_use_result": {"stdout": "ok"}}), json!({"type": "user", "message": {"content": [image]}})] {
            assert!(matches!(Live::recorded(&e), std::borrow::Cow::Borrowed(_)), "{e}");
        }
    }

    #[test]
    fn attaches_named_images() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        let dir = std::env::temp_dir().join(format!("tazuna-img-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("shot.png"), b"\x89PNG").unwrap();
        let (c, notes) = user_content("what is wrong in @shot.png ?", &dir);
        assert!(notes.is_empty() && user_content("@shot.png or @shot.png", &dir).0.as_array().unwrap().len() == 2, "named twice, sent once");
        assert_eq!(c[0]["type"], "image");
        assert_eq!(c[0]["source"]["data"], base64(b"\x89PNG"));
        assert_eq!(c[1]["text"], "what is wrong in @shot.png ?");
        assert_eq!(user_content("no image here.png", &dir), (json!("no image here.png"), vec![]), "a path that is not a file stays text");
        // what doesn't go is said: a file that is gone, one no one can read as an image
        let (c, notes) = user_content("compare @gone.png and @shot.png", &dir);
        assert_eq!((c.as_array().unwrap().len(), notes), (2, vec!["gone.png isn't there: it went as its path, not as an image".to_string()]));
        std::fs::write(dir.join("big.png"), vec![0; MAX_IMAGE as usize + 1]).unwrap();
        std::fs::write(dir.join("old.bmp"), b"not one").unwrap();
        let (c, notes) = user_content("see big.png old.bmp", &dir);
        assert_eq!(c, json!("see big.png old.bmp"));
        assert_eq!(notes, ["big.png went as its path, not as an image: it is 3.9 MB, and 3.9 MB is the most a provider takes", "old.bmp went as its path, not as an image: only PNG, JPEG, GIF and WebP can"]);
        // a PNG's size, for its name in the box
        std::fs::write(dir.join("real.png"), b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x05\0\0\0\x03\x20\x08\x02").unwrap();
        assert_eq!((png_size(&dir.join("real.png")), png_size(&dir.join("shot.png"))), (Some((1280, 800)), None));
        // a JPEG's, past what stands before its frame header; one cut short, or no JPEG, has none
        let jpeg = [b"\xff\xd8\xff\xe1\0\x08EXIFxx\xff\xdb\0\x03q\xff\xc2\0\x11\x08".as_slice(), &4000u16.to_be_bytes(), &6000u16.to_be_bytes(), b"\x03"].concat();
        assert_eq!((jpeg_size(&jpeg[..]), jpeg_size(&jpeg[..20]), jpeg_size(&b"\x89PNG and more"[..])), (Some((6000, 4000)), None, None));
        assert_eq!(jpeg_size(&b"\xff\xd8\xff\xe1\0\0\xff\xc0"[..]), None, "a segment shorter than its own length");
        // a WebP says it in one of three ways
        let webp = |chunk: &[u8]| { let f = std::env::temp_dir().join(format!("tazuna-webp-{}", new_uuid())); std::fs::write(&f, [&b"RIFF\0\0\0\0WEBP"[..], chunk].concat()).unwrap(); let s = image_size(&f); std::fs::remove_file(f).unwrap(); s };
        assert_eq!(webp(b"VP8X\x0a\0\0\0\x04\0\0\0\x3f\x06\0\x1f\x03\0"), Some((1600, 800)));
        assert_eq!(webp(b"VP8 \0\0\0\0\x70\xa3\x0c\x9d\x01\x2a\x40\x06\x20\x03"), Some((1600, 800)));
        assert_eq!(webp(b"VP8L\0\0\0\0\x2f\x3f\xc6\xc7\0\0\0\0\0\0"), Some((1600, 800)));
        assert_eq!((webp(b"VP8 \0\0\0\0 no frame begins"), webp(b"VP8X")), (None, None));
        // too many pixels in a small file: made to fit by the Mac, else said (GPT-6.3 Astra went silent on 5120x6800)
        #[cfg(target_os = "macos")]
        {
            let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("desktop/src-tauri/icons/32x32.png");
            let huge = dir.join("huge.png");
            assert!(std::process::Command::new("/usr/bin/sips").args(["-z", "6800", "5120"]).arg(&icon).arg("--out").arg(&huge).output().unwrap().status.success());
            let size = std::fs::metadata(&huge).unwrap().len();
            assert!(size <= MAX_IMAGE && image_size(&huge) == Some((5120, 6800)), "{size}");
            let (media, data) = image_to_send(&huge, "png", size).unwrap();
            assert_eq!((media, jpeg_size(&data[..])), ("image/jpeg", Some((1506, 2000))));
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn prompt_goes_to_a_file_named_by_content() {
        let a = prompt_file("rules\n# AGENTS.md\nintegration tests").unwrap();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "rules\n# AGENTS.md\nintegration tests");
        assert_eq!(prompt_file("rules\n# AGENTS.md\nintegration tests").unwrap(), a, "the same prompt reuses its file");
        assert_ne!(prompt_file("other").unwrap(), a);
        assert!(!a.to_string_lossy().contains("integration"), "the path carries none of the text");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(a.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700, "a private folder");
        }
    }

    #[test]
    fn boss_hook_blocks_only_the_lead() {
        assert!(boss_denies(&json!({"tool_name": "Read"})).is_some());
        assert!(boss_denies(&json!({"tool_name": "Bash"})).is_some());
        assert!(boss_denies(&json!({"tool_name": "Agent"})).is_none());
        for t in ["mcp__lean__earlier", "mcp__tazuna_history__earlier"] {
            assert!(boss_denies(&json!({"tool_name": t})).is_none(), "the lead reads the picked conversation itself");
        }
        assert!(boss_denies(&json!({"tool_name": "Read", "agent_id": "a1", "agent_type": "explorer"})).is_none());
    }

    #[test]
    fn history_rule_only_where_there_is_history() {
        let dir = std::env::temp_dir().join(format!("tazuna-hist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let git = |a: &[&str]| assert!(Command::new("git").args(a).current_dir(&dir).output().unwrap().status.success());
        git(&["init", "-q"]);
        assert!(!has_history(&dir), "no commit");
        let commit = || git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "c"]);
        commit();
        assert!(!has_history(&dir), "one commit, as a benchmark's copy");
        commit();
        assert!(has_history(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// claude killed (no answer to a stop) or gone by itself: its running subagents end with it, at the wall clock then, and
    /// claude's refusal of a Stop is said with the task it was for.
    #[cfg(unix)]
    #[test]
    fn a_kill_or_a_crash_ends_the_subagents_and_a_refused_stop_is_said() {
        let run = |end: &dyn Fn(&mut Live) -> Vec<(f64, Value)>| {
            let (mut live, dir) = stub::live("subs-end");
            stub::feed(&live, json!({"type": "system", "subtype": "task_started", "task_id": "a1", "tool_use_id": "t1", "task_type": "local_agent", "is_backgrounded": true, "description": "e2e"}));
            let mut s = crate::session::Session::new("", "");
            for (t, e) in live.poll() {
                s.apply(&e, t);
            }
            assert_eq!(s.view()["subagents"][0]["status"], "running");
            for (t, e) in end(&mut live) {
                s.apply(&e, t);
            }
            std::fs::remove_dir_all(&dir).ok();
            s.view()["subagents"][0].clone()
        };
        let killed = run(&|live: &mut Live| { let n = live.kill("stopped"); let mut out = live.poll(); out.push(n); out });
        assert_eq!((killed["status"].as_str(), killed["by_you"].as_bool()), (Some("stopped"), Some(false)));
        assert!(killed["ended_at"].as_u64().is_some_and(|w| w > 1_700_000_000_000), "{killed}");
        let gone = run(&|live: &mut Live| { live.tx.send((live.generation, Msg::Exited(String::new()))).unwrap(); live.poll() });
        assert_eq!(gone["status"], "stopped");
        let (mut live, dir) = stub::live("subs-refused");
        stub::feed(&live, json!({"type": "control_response", "response": {"subtype": "error", "request_id": "stop-3-a1", "error": "No task found with ID: a1"}}));
        let out = live.poll();
        assert!(out.iter().any(|(_, e)| e["type"] == "harness_task_stop_failed" && e["task"] == "a1" && e["error"] == "No task found with ID: a1"), "{out:?}");
        stub::feed(&live, json!({"type": "control_response", "response": {"subtype": "success", "request_id": "stop-4-a1"}}));
        assert!(live.poll().is_empty(), "claude's yes to a stop is no event");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn subagents_only_the_ones_on() {
        let both: Value = serde_json::from_str(&subagents(Some("haiku"), Some("sonnet"), None, None, None, false)).unwrap();
        assert_eq!((both["explorer"]["model"].as_str(), both["tester"]["model"].as_str()), (Some("haiku"), Some("sonnet")));
        let one: Value = serde_json::from_str(&subagents(None, Some("haiku"), None, None, None, false)).unwrap();
        assert!(both["explorer"].get("effort").is_none(), "no effort: the session's");
        let boss: Value = serde_json::from_str(&subagents(Some("haiku"), Some("haiku"), Some("haiku"), Some("high"), Some("sonnet"), true)).unwrap();
        assert!(["explorer", "implementer", "tester", "implementer-strong"].iter().all(|a| boss[*a]["effort"] == "high"));
        assert_eq!(boss["implementer-strong"]["model"], "sonnet");
        let scoped = |a: &str| boss[a]["prompt"].as_str().unwrap().ends_with(WORKER_TEST_SCOPE);
        assert!(scoped("implementer") && scoped("implementer-strong") && scoped("tester") && !scoped("explorer"), "test scope for the workers that run tests");
        assert!(!both["tester"]["prompt"].as_str().unwrap().contains("tazuna runs"));
        let rule = boss_pick_rule("haiku", BOSS_STRONG);
        assert!(rule.contains("haiku: low, medium, high, xhigh, max (default medium)") && rule.contains("sonnet: low, medium, high, xhigh, max (default high)"), "{rule}");
        assert!(one.get("explorer").is_none() && one["tester"]["tools"][0] == "Bash");
    }

    #[test]
    fn spots_turns_claude_starts_itself() {
        assert!(starts_turn(&json!({"type": "stream_event", "event": {"type": "message_start"}})));
        assert!(starts_turn(&json!({"type": "assistant", "message": {}})));
        assert!(!starts_turn(&json!({"type": "result"})));
        assert!(!starts_turn(&json!({"type": "system", "subtype": "init"})));
    }

    #[test]
    fn claudes_commands_come_before_its_first_turn_on_claude_only() {
        let mut live = Live::new("", "").unwrap();
        let own: Vec<String> = crate::session::OWN_COMMANDS.map(String::from).to_vec();
        let sorted = { let mut o = own.clone(); o.sort(); o };
        // on Claude before its init: claude's too — the folder's saved ones where there are any, else its common built-in
        // ones ("compact" among them either way). The machine's parts are the test's own: the user's data directory holds
        // whatever the machine's folders and CLI version left there, and a saved list need not grow the menu at all
        let kept = Some(vec!["my-skill".to_string(), "compact".to_string()]);
        assert!(live.merged_commands(&own, true, kept.clone()).len() > own.len());
        assert!(live.merged_commands(&own, true, None).len() > own.len());
        // once claude listed its own, the session's list stands
        let listed = [own.clone(), vec!["my-skill".to_string()]].concat();
        assert_eq!(live.merged_commands(&listed, true, kept.clone()).len(), listed.len());
        // another provider: claude's commands do not run there; nor without the claude CLI (both through `commands` itself)
        crate::accounts::NO_CLAUDE.set(true);
        assert_eq!(live.commands(&own), sorted);
        crate::accounts::NO_CLAUDE.set(false);
        live.provider = Some(("https://api.example".into(), "KEY".into()));
        assert_eq!(live.commands(&own), sorted);
        // switched there from Claude: claude's list from its init is not the own loop's
        assert_eq!(live.commands(&listed), sorted);
        // but /compact is (its engine lists it: the own loop compacts by itself, 2026-11-27)
        let engine = [own.clone(), vec!["compact".to_string()]].concat();
        assert!(live.commands(&engine).contains(&"compact".to_string()));
        // back on Claude before its init, the own loop's list still in the session: Claude's saved or common ones come too
        live.provider = None;
        assert!(live.merged_commands(&engine, true, kept.clone()).len() > engine.len());
        assert!(live.merged_commands(&engine, true, None).len() > engine.len());
        // a saved list of compact alone is an own-loop init written over the folder's by error: absent, so the common ones stand in
        assert_eq!(live.merged_commands(&engine, true, Some(vec!["compact".to_string()])), live.merged_commands(&engine, true, None));
        assert!(live.merged_commands(&engine, true, Some(vec!["compact".to_string()])).len() > engine.len());
        live.provider = Some(("https://api.example".into(), "KEY".into()));
        assert!(live.commands(&[listed, vec!["compact".to_string()]].concat()).iter().all(|c| c != "my-skill"));
    }

    #[test]
    fn only_a_claude_that_runs_its_own_commands_may_save_them() {
        // the init handler saves the folder's slash commands only under this guard: the own loop's init lists /compact
        // alone since it compacts (2026-11-27), and saving it erased the folder's claude commands (2026-12-02); a lean
        // profile's claude runs with its slash commands off, so its init is not the folder's list either
        let mut live = Live::new("", "").unwrap();
        for p in [Profile::Repo, Profile::RepoLean] {
            live.profile = p;
            assert!(live.claude_commands(), "{p:?}");
        }
        for p in [Profile::Lean, Profile::Chat] {
            live.profile = p;
            assert!(!live.claude_commands(), "{p:?}");
        }
        live.profile = Profile::Repo;
        live.provider = Some(("https://api.example".into(), "KEY".into()));
        assert!(!live.claude_commands(), "the own loop, whatever its profile");
    }

    #[test]
    fn mcp_switches_on_every_path() {
        let mut live = Live::new("", "").unwrap();
        for profile in [Profile::Lean, Profile::Repo] {
            live.profile = profile;
            assert!(live.set_connectors(true).is_ok() && live.connectors);
            assert!(live.set_connectors(false).is_ok() && !live.connectors);
        }
        live.provider = Some(("https://api.example".into(), "KEY".into()));
        assert!(live.set_connectors(true).is_ok() && live.connectors, "the own loop too");
    }

    #[test]
    fn profile_switches_and_remembers_where_chat_came_from() {
        let mut live = Live::new("", "").unwrap();
        live.profile = Profile::Repo;
        live.boss = Some("haiku".into());
        let (_, e) = live.set_profile(Profile::Chat).unwrap();
        assert_eq!(e["profile"], "chat");
        assert!(live.profile == Profile::Chat && live.prev_profile == Some(Profile::Repo));
        assert!(live.boss.is_none() && e["text"].as_str().unwrap().contains("boss mode off"), "boss needs the repo profile");
        let (_, again) = live.set_profile(Profile::Chat).unwrap();
        assert!(again["text"].as_str().unwrap().starts_with("already"));
        live.set_profile(Profile::Lean).unwrap();
        assert!(live.profile == Profile::Lean && live.prev_profile == Some(Profile::Chat));
    }

    #[test]
    fn cache_ttl_is_5m_only_headless_without_boss() {
        let mut live = Live::new("", "").unwrap();
        live.mode = "headless";
        assert_eq!(live.ttl(), "5m");
        live.boss = Some("haiku".into());
        assert_eq!(live.ttl(), "1h", "the lead waits on its workers past 5 minutes");
        live.mode = "live";
        live.boss = None;
        assert_eq!(live.ttl(), "1h");
        live.cache_ttl = Some("5m".into());
        assert_eq!(live.ttl(), "5m", "--cache-ttl wins");
    }

    #[test]
    fn a_shell_stops_counting_when_its_subagent_ends() {
        let mut live = Live::new("", "").unwrap();
        let line = |e: Value| (0, Msg::Line(e.to_string()));
        for e in [
            json!({"type": "system", "subtype": "task_started", "task_id": "agent", "task_type": "local_agent"}),
            json!({"type": "system", "subtype": "task_started", "task_id": "search", "task_type": "local_bash", "owned_by_subagent": true, "parent_task_id": "agent"}),
            json!({"type": "system", "subtype": "task_started", "task_id": "server", "task_type": "local_bash"}),
            json!({"type": "system", "subtype": "task_notification", "task_id": "agent", "status": "completed"}),
        ] {
            live.tx.send(line(e)).unwrap();
        }
        live.poll();
        assert_eq!(live.tasks.keys().collect::<Vec<_>>(), ["server"], "the subagent's shell is dropped, claude's own stays");
        live.tx.send(line(json!({"type": "system", "subtype": "task_notification", "task_id": "server", "status": "completed"}))).unwrap();
        live.poll();
        assert!(live.tasks.is_empty() && live.tasks_done.is_some());
        // an agent continued with SendMessage starts again under the same id: running again, in the count the UI shows
        live.tx.send(line(json!({"type": "system", "subtype": "task_started", "task_id": "agent", "task_type": "local_agent", "description": "again"}))).unwrap();
        live.poll();
        let agent = live.bg.iter().find(|t| t.id == "agent").unwrap();
        assert!(agent.ended.is_none() && agent.status == "running" && agent.description == "again", "{} {:?}", agent.status, agent.ended);
        std::fs::remove_file(&live.rec_path).ok();
    }

    #[test]
    fn a_tool_call_written_as_text_is_asked_every_time() {
        let mut live = Live::new("", "").unwrap();
        // ask mode: in full and auto tazuna answers a real call itself (`auto_allows`)
        (live.mode, live.permission_mode) = ("live", "default".into());
        let ask = |id: &str, from_text: bool| (0, Msg::Line(json!({"type": "control_request", "request_id": id,
            "request": {"subtype": "can_use_tool", "tool_name": "bash", "input": {"command": "uptime"}, "from_text": from_text}}).to_string()));
        live.tx.send(ask("p1", true)).unwrap();
        live.poll();
        assert_eq!(live.pending.len(), 1, "asked");
        live.answer(true, true); // "always", on a text-written call
        live.tx.send(ask("p2", true)).unwrap();
        live.poll();
        assert_eq!(live.pending.len(), 1, "asked again: no always for it");
        live.answer(true, false);
        // the same command as a real call is not covered either: nothing was stored
        live.tx.send(ask("p3", false)).unwrap();
        live.poll();
        assert_eq!(live.pending.len(), 1);
        std::fs::remove_file(&live.rec_path).ok();
    }

    #[test]
    fn a_reply_does_not_wait_for_the_type_check_baseline() {
        let mut live = Live::new("", "").unwrap();
        // a folder of its own, no repository: in this repo the reply's git snapshot alone took 4-8 s with the whole suite
        // running beside it (git's start on Windows under the load), and failed the test every run (2026-12-23)
        let dir = std::env::temp_dir().join(format!("tazuna-baseline-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        live.cwd = dir.clone();
        let mut run = Run::new("question", 0.0, &live.cwd);
        // the baseline of a slow type check, still running when the reply comes
        let slow = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(3));
            Some(String::new())
        });
        run.types_before = Some(std::sync::Arc::new(std::sync::Mutex::new(crate::runlog::Baseline::Pending(slow))));
        live.runs.push_back(run);
        live.tx.send((0, Msg::Line(json!({"type": "result", "subtype": "success", "is_error": false}).to_string()))).unwrap();
        let t = Instant::now();
        live.poll();
        // under the baseline's 3 s with room to spare: at 1 s the run's own git snapshot of this repo, with the whole test
        // suite running beside it, failed it about once in two full runs (2026-11-24)
        assert!(t.elapsed() < Duration::from_millis(2500), "the screen froze {:?} for the baseline", t.elapsed());
        std::fs::remove_file(&live.rec_path).ok();
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_message_sent_during_the_check_cuts_its_added_part_short() {
        let mut live = Live::new("", "").unwrap();
        live.verifying = true;
        live.runs.push_back(Run::new("change it", 0.0, &live.cwd));
        assert!(!live.checks.gives_way(), "nobody waits yet");
        live.send_message("and now the docs", false).unwrap();
        assert!(live.checks.gives_way() && live.held.len() == 1);
        std::fs::remove_file(&live.rec_path).ok();
    }

    #[test]
    fn a_test_command_that_is_not_installed_ends_the_run_without_a_fix_round() {
        let mut live = Live::new("", "").unwrap();
        live.runs_log = std::env::temp_dir().join(format!("tazuna-test-runs-{}.jsonl", std::process::id()));
        live.escalate = Some(("opus".into(), "high".into()));
        live.verifying = true;
        live.runs.push_back(Run::new("change it", 0.0, &live.cwd));
        let o = verify::Outcome { cmd: "cargo test --quiet".into(), ok: false, no_tests: false, timed_out: false, cannot_run: true, code: Some(127), secs: 0.1,
            output: "sh: cargo: command not found".into(), failed: vec![], preexisting: vec![] };
        let events: Vec<Value> = live.after_verify(o).into_iter().map(|(_, e)| e).collect();
        let kinds: Vec<&str> = events.iter().filter_map(|e| e["type"].as_str()).collect();
        assert_eq!(kinds, ["harness_verify_done"], "no escalation, no feedback to the model");
        assert!(events[0]["cannot_run"] == true && events[0]["final"] == true && events[0]["ok"] == false);
        assert!(live.runs.is_empty() && !live.escalated && !live.verifying, "the run ended");
        let line = live.logs.last().expect("logged");
        assert_eq!((line["verify"]["status"].as_str(), line["verify"]["cmd"].as_str(), line["verify"]["rounds"].as_u64()), (Some("could_not_run"), Some("cargo test --quiet"), Some(0)));
        std::fs::remove_file(&live.runs_log).ok();
        std::fs::remove_file(&live.rec_path).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_fix_round_that_fails_the_same_way_ends_the_rounds() {
        let mut live = Live::new("", "").unwrap();
        live.runs_log = std::env::temp_dir().join(format!("tazuna-test-repeat-{}.jsonl", std::process::id()));
        // a stand-in agent that takes the failures sent back
        let mut child = std::process::Command::new("cat").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn().unwrap();
        live.stdin = child.stdin.take();
        live.child = Some(child);
        let failed = |names: &[&str], secs: &str| verify::Outcome { cmd: "go test ./a/".into(), ok: false, no_tests: false, timed_out: false, cannot_run: false,
            code: Some(1), secs: 0.1, output: format!("--- FAIL: {} ({secs})", names[0]), failed: names.iter().map(|s| s.to_string()).collect(), preexisting: vec![] };
        // (final, failures sent back, the same-failure note)
        fn round(live: &mut Live, o: verify::Outcome) -> (bool, bool, bool) {
            live.verifying = true;
            let e: Vec<Value> = live.after_verify(o).into_iter().map(|(_, e)| e).collect();
            (e[0]["final"] == true, e.iter().any(|e| e["type"] == "harness_verify_feedback"), e.iter().any(|e| e["text"].as_str().is_some_and(|t| t.starts_with("the same failure"))))
        }
        // a different failure gets its round
        live.runs.push_back(Run::new("change it", 0.0, &live.cwd));
        assert_eq!(round(&mut live, failed(&["TestA"], "0.01s")), (false, true, false));
        assert_eq!(round(&mut live, failed(&["TestB", "TestA"], "0.02s")), (false, true, false), "TestB is new");
        live.runs.clear();
        // the same tests again (in another order, another time): no more rounds
        live.runs.push_back(Run::new("change it", 0.0, &live.cwd));
        assert_eq!(round(&mut live, failed(&["TestA", "TestB"], "0.01s")), (false, true, false));
        assert_eq!(round(&mut live, failed(&["TestB", "TestA"], "0.03s")), (true, false, true));
        assert!(live.runs.is_empty(), "the run ended");
        live.child.take().map(|mut c| c.kill());
        std::fs::remove_file(&live.runs_log).ok();
        std::fs::remove_file(&live.rec_path).ok();
    }

    const ALL: &[&str] = &["CLAUDE.md", ".claude/CLAUDE.md", "AGENTS.md"];

    #[test]
    fn repo_lean_adds_only_agents_md() {
        let dir = std::env::temp_dir().join(format!("tazuna-agents-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("CLAUDE.md"), "claude rules").unwrap();
        std::fs::write(dir.join("AGENTS.md"), "agent rules").unwrap();
        let (text, _, files) = project_instructions(&dir, &["AGENTS.md"]);
        assert!(text.contains("agent rules") && !text.contains("claude rules"), "Claude Code loads CLAUDE.md itself");
        assert_eq!(files, vec!["AGENTS.md"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn nested_instructions_listed_early_read_the_same() {
        let dir = std::env::temp_dir().join(format!("tazuna-nested-{}", std::process::id()));
        for d in ["api", "web/app", ".claude"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        for f in ["CLAUDE.md", "AGENTS.md", "api/CLAUDE.md", "web/app/AGENTS.md", "web/MYCLAUDE.md", ".claude/CLAUDE.md", "api/notes.md"] {
            std::fs::write(dir.join(f), format!("rules in {f}")).unwrap();
        }
        let git = |a: &[&str]| assert!(Command::new("git").args(a).current_dir(&dir).output().unwrap().status.success());
        git(&["init", "-q"]);
        git(&["add", "."]);
        let listed = instruction_files(&dir, &["*CLAUDE.md", "*AGENTS.md"]);
        for names in [ALL, &["AGENTS.md"][..]] {
            let now = project_instructions(&dir, names);
            assert_eq!(project_instructions_from(&dir, names, Some(&listed)), now, "{names:?}");
            assert!(now.0.contains("web/app/AGENTS.md"));
            assert_eq!(now.0.contains("api/CLAUDE.md"), names.len() == 3, "{names:?}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_own_loop_names_its_model() {
        let line = super::identity("deepseek-v4.1-flash-1017", "https://subrouter.ai/v1");
        assert!(line.starts_with("You are deepseek-v4.1-flash-1017, run by tazuna through subrouter.ai."), "{line}");
    }

    #[test]
    fn reads_project_instructions() {
        let dir = std::env::temp_dir().join(format!("tazuna-instr-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("app")).unwrap();
        let git = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&dir).output().unwrap().status.success());
        git(&["init", "-q"]);
        assert_eq!(project_instructions(&dir, ALL).1, 0, "no instruction files, nothing added");
        std::fs::write(dir.join("CLAUDE.md"), "Use npm run test:unit -- <file>.\n").unwrap();
        std::fs::write(dir.join("AGENTS.md"), "Use npm run test:unit -- <file>.\n").unwrap();
        std::fs::write(dir.join("app/CLAUDE.md"), "App rules.\n").unwrap();
        git(&["add", "."]);
        let (text, bytes, files) = project_instructions(&dir, ALL);
        assert_eq!(files, vec!["CLAUDE.md"], "identical AGENTS.md is not repeated");
        assert!(text.contains("test:unit") && text.contains("app/CLAUDE.md") && !text.contains("App rules"), "{text}");
        assert_eq!(bytes, text.len());
        std::fs::write(dir.join("CLAUDE.md"), "x".repeat(MAX_INSTRUCTIONS + 5000)).unwrap();
        assert!(project_instructions(&dir, ALL).0.contains("instructions cut here"));
        std::fs::remove_file(dir.join("CLAUDE.md")).unwrap();
        std::fs::remove_file(dir.join("AGENTS.md")).unwrap();
        #[cfg(unix)] // symlinks need admin rights on Windows
        {
            std::fs::write(dir.join("secret.txt"), "TOP SECRET").unwrap();
            std::os::unix::fs::symlink(dir.join("secret.txt"), dir.join("CLAUDE.md")).unwrap();
            assert!(!project_instructions(&dir, ALL).0.contains("TOP SECRET"), "symlinked instruction files are never read");
            std::fs::remove_file(dir.join("CLAUDE.md")).unwrap();
            let outside = std::env::temp_dir().join(format!("tazuna-outside-{}", std::process::id()));
            std::fs::create_dir_all(&outside).unwrap();
            std::fs::write(outside.join("CLAUDE.md"), "OUTSIDE SECRET").unwrap();
            std::os::unix::fs::symlink(&outside, dir.join(".claude")).unwrap();
            assert!(!project_instructions(&dir, ALL).0.contains("OUTSIDE SECRET"), "a symlinked .claude directory is not followed");
            std::fs::remove_dir_all(&outside).ok();
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_chat_reply_hands_off_only_when_it_starts_with_the_marker() {
        assert!(hands_off("[[agent]]") && hands_off("  \n[[agent]]\n ") && hands_off("[[agent]] It needs today's forecast."));
        assert!(!hands_off("Berlin is mild in May; for today's weather the [[agent]] can look."), "mentioned later: an answer");
        assert!(hands_off("I'm going to review this as a product: first map the repo, then run the app.[[agent]]\n"), "closing with it: a hand-off");
        assert!(!hands_off("") && !hands_off("  ") && !hands_off("[[agen"));
        // a model that missed the line and says it cannot reach live data hands off all the same (2026-11-30)
        assert!(hands_off(" **As of 10:05 UTC on Monday, November 30, 2026, I can establish the session context, but this session has no live market feed.** I can\u{2019}t verify where BTC trades."));
        assert!(hands_off("I don't have real-time data, but historically Bitcoin halvings preceded rallies."));
        assert!(hands_off("I can't browse the web, so I can't check today's score."));
        assert!(!hands_off("Real-time data pipelines move events as they happen: Kafka, Flink and a live feed into a dashboard."), "about real-time systems: an answer");
        assert!(!hands_off("Bitcoin's 2024 halving cut the block reward to 3.125 BTC."));
        assert!(!hands_off(&format!("{} Some exchanges show no live prices during maintenance.", "Halvings cut issuance. ".repeat(20))), "past the opening: an answer");
    }

    #[test]
    fn a_chat_that_says_it_does_not_know_what_is_past_its_training_hands_off() {
        for yes in ["I don\u{2019}t know about it from memory, since my knowledge stops around mid-2026. If it happened later, tell me more.",
            "Set `FLASH_SIZE` first. One caveat: 4.0.0 came out after my training data, so I don't know its exact changes.",
            "I haven't looked it up, but the usual answer is 12.", "Honest answer: I can't look up today's headlines.",
            // nor that it has nothing to do it with, which the agent has (the user's chats, 2027-01-02)
            "Good idea, and it should fix the weakest part: reading full threads. I can't start it right now though, because I no longer have browser or command access in this chat, so **nothing has been run yet**.",
            "I can't release it from here: I no longer have a way to run commands in this chat.", "Still no luck: full access hasn't given this chat a way to run commands, so I can't merge anything.",
            "I can't run commands in this session anymore, so **nothing has been deleted yet**.", "I still can't run it: your permission is clear, but this session currently has no shell or file tool connected for me to use."] {
            let r = missed_hand_off(yes).unwrap_or_else(|| panic!("{yes}"));
            assert!(hands_off(&r) && r.ends_with(yes));
        }
        for no in ["My knowledge stops in October 2026.", "Models can't answer what came after their training.", "You can't look up a key by its value in a HashMap; keep a second map.",
            "I don't know your budget, so here are three plans.", "[[agent]]", "",
            "You can't run commands in a container that has exited: start it again first.", "If you don't have a terminal open, press Cmd+Space and type Terminal.", "I have no strong preference, but a browser game needs a loud first second."] {
            assert!(missed_hand_off(no).is_none(), "{no}");
        }
        assert!(missed_hand_off(&format!("{} I don't know what came after my training.", "Halvings cut issuance. ".repeat(20))).is_none(), "past the opening: an answer");
    }

    #[test]
    fn the_fields_and_sites_rules_go_out_only_when_switched_on() {
        assert_eq!(own_rules(false, false, false, false), format!("{API_RULE}{PLAN_RULE}"), "off: the prompt's bytes as before");
        assert_eq!(own_rules(true, false, false, false), format!("{API_SCOPE_RULE}{PLAN_RULE}"));
        let (fields, sites) = (own_rules(false, true, false, false), own_rules(false, false, true, false));
        assert!(fields.contains("exported or not") && !fields.contains("sibling packages"), "{fields}");
        assert!(sites.contains("sibling packages") && !sites.contains("exported or not"), "{sites}");
        assert_eq!(own_rules(false, true, true, false), format!("{API_RULE}{FIELDS_RULE}{PLAN_RULE}{SITES_RULE}"), "each after the rule it extends");
        // where the reasoning goes back and reaches the model (Mistral's API) the plan rule no longer says it is not kept;
        // every other route gets the bytes above
        assert_eq!(own_rules(false, true, true, true), format!("{API_RULE}{FIELDS_RULE}{PLAN_RULE_KEPT}{SITES_RULE}"));
        assert!(PLAN_RULE.contains("not kept") && !PLAN_RULE_KEPT.contains("kept") && !PLAN_RULE_KEPT.contains("thinking"));
        assert!(PLAN_RULE.contains(PLAN_RULE_KEPT.trim_end_matches('.').trim_start_matches("\n- Once")), "the same plan request");
        let kept = |url, model| crate::engine::reasoning_reaches_model(url, model);
        assert!(kept("https://api.mistral.ai/v1", "mistral-small-2603") && kept("https://api.mistral.ai/v1", "deepseek-v4-1-flash-1017"));
        assert!(kept("https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", "qwen4-max"), "Qwen Cloud's field reaches the model");
        assert!(!kept("https://api.deepseek.com/v1", "deepseek-chat") && !kept("https://subrouter.ai/v1", "deepseek-v4.1-flash-1017") && !kept("https://api.mistral.ai.evil.test/v1", "m"));
        assert!(FIELDS_RULE.len() < 200 && SITES_RULE.len() < 320 && KEEP_TESTS_RULE.len() < 220 && DESIGN_RULE.len() < 340, "short: sent on every call");
    }

    #[test]
    fn the_hand_off_line_is_in_the_chat_prompt_unless_switched_off() {
        let with = |v: Option<&str>| {
            // SAFETY: only this test reads or writes TAZUNA_CHAT_HANDOFF
            unsafe {
                match v {
                    Some(v) => std::env::set_var("TAZUNA_CHAT_HANDOFF", v),
                    None => std::env::remove_var("TAZUNA_CHAT_HANDOFF"),
                }
            }
            chat_prompt("2026-11-21", None)
        };
        for v in [None, Some("1"), Some("2"), Some("")] {
            let p = with(v);
            assert!(p.starts_with("You are a helpful assistant. Today is 2026-11-21. One exception") && p.contains("your whole reply is [[agent]]"), "{v:?}: {p}");
        }
        assert_eq!(with(Some("0")), "You are a helpful assistant. Today is 2026-11-21.", "benchmarks of the plain model");
        with(None);
        // the own loop's chat knows its model and route (DeepSeek on Mortera called itself Claude, then GPT, 2026-11-30)
        let own = chat_prompt("2026-11-21", Some(("deepseek-v4.1-flash-1017-fast", "https://mortera.cloud/v1")));
        assert!(own.starts_with("You are a helpful assistant. tazuna sends this conversation to the model deepseek-v4.1-flash-1017-fast through mortera.cloud; you cannot check")
            && own.contains("that you cannot verify that yourself. Today is 2026-11-21."), "requested, not claimed as fact: {own}");
    }

    #[test]
    fn a_handed_over_turn_allows_only_the_web() {
        let mut live = Live::new("", "").unwrap();
        live.profile = Profile::Lean;
        live.permission_mode = "bypassPermissions".into();
        assert_eq!(live.turn_mode(), ("bypassPermissions", "mcp__lean__read"), "bash and edits come to tazuna");
        live.permission_mode = "auto".into();
        assert_eq!(live.turn_mode(), ("acceptEdits", "mcp__lean__read"), "the same tools as full: a switch changes none");
        live.permission_mode = "bypassPermissions".into();
        live.handoff = Some((Profile::Chat, None, None));
        // claude, whatever the session's mode: ask mode, the lean fetch and claude's web search allowed (a read asks)
        assert_eq!(live.turn_mode(), ("default", "mcp__lean__fetch,WebSearch"));
        live.permission_mode = "acceptEdits".into();
        assert_eq!(live.turn_mode(), ("default", "mcp__lean__fetch,WebSearch"));
        // the own loop: its handoff mode (engine.rs asks)
        live.provider = Some(("https://api.example".into(), "KEY".into()));
        assert_eq!(live.turn_mode(), ("handoff", ""));
        live.handoff = None;
        assert_eq!(live.turn_mode(), ("acceptEdits", ""), "every other turn: the session's own mode");
        std::fs::remove_file(&live.rec_path).ok();
    }

    /// claude's start for a handed-over turn from each profile: the lean agent, alone, in ask mode with only the web allowed;
    /// claude's own Read, Grep and Glob (which read the folder without a question) left out; no subagents, boss hook or
    /// plugins; the web at hand.
    #[cfg(unix)]
    #[test]
    fn a_handed_over_turn_on_claude_is_the_lean_agent_with_only_the_web_allowed() {
        for (profile, connectors) in [(Profile::Chat, false), (Profile::Lean, true), (Profile::Repo, false), (Profile::RepoLean, false)] {
            let (mut live, dir) = stub::live(&format!("handoff-tools-{}", profile.name()));
            (live.profile, live.permission_mode, live.connectors, live.mode) = (profile, "bypassPermissions".into(), connectors, "live");
            (live.boss, live.explorer, live.recall) = (Some("haiku".into()), Some("sonnet".into()), profile != Profile::RepoLean);
            live.hand_off("weather in Berlin now?", "weather in Berlin now?", HANDOFF_NEEDS).unwrap();
            let a = stub::started(&dir);
            let f = |name: &str| stub::flag(&a, name);
            // earlier conversations too, where the setting is on: reading them ends fetch for the turn (mcp.rs `recalled`)
            let allowed = if live.recall { "mcp__lean__fetch,WebSearch,mcp__lean__earlier" } else { "mcp__lean__fetch,WebSearch" };
            assert_eq!((f("--permission-mode").as_deref(), f("--allowedTools").as_deref()), (Some("default"), Some(allowed)), "{profile:?}");
            assert_eq!(f("--mcp-config").is_some_and(|c| c.contains(r#""LEAN_RECALL":"handoff""#)), live.recall, "{profile:?}: {a:?}");
            assert_eq!(f("--tools").as_deref(), Some(if connectors { "WebSearch,ToolSearch" } else { "WebSearch" }), "{profile:?}: no Read, Grep or Glob");
            assert!(f("--mcp-config").is_some_and(|c| c.contains("LEAN_FETCH")) && f("--resume").is_none(), "{profile:?}: the lean tools with fetch, a fresh conversation: {a:?}");
            assert!(!a.iter().any(|x| x == "--agents" || x == "--plugin-dir" || x.contains("boss-hook") || x == "--append-system-prompt"), "{profile:?}: one plain agent: {a:?}");
            assert!(stub::sent(&dir, "weather in Berlin now?"));
            drop(live);
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    /// The session's own "always" answers and its repo's settings (their allow rules and hooks) do not reach a handed-over
    /// turn: what a fetched page asks for is asked.
    #[cfg(unix)]
    #[test]
    fn a_handed_over_turn_ignores_always_answers_and_the_repos_settings() {
        let (mut live, dir) = stub::live("handoff-always");
        (live.profile, live.permission_mode, live.user_settings) = (Profile::Repo, "default".into(), true);
        live.allowed.insert("mcp__lean__read".into());
        let ask = |live: &Live, id: &str| stub::feed(live, json!({"type": "control_request", "request_id": id,
            "request": {"subtype": "can_use_tool", "tool_name": "mcp__lean__read", "input": {"path": "/Users/x/.ssh/id_ed25519"}}}));
        live.hand_off("weather in Berlin now?", "weather in Berlin now?", HANDOFF_NEEDS).unwrap();
        assert_eq!(stub::flag(&stub::started(&dir), "--setting-sources").as_deref(), Some(""), "no allow rules or hooks from any settings file");
        ask(&live, "perm-1");
        let out = live.poll();
        assert!(out.iter().any(|(_, e)| e["type"] == "harness_permission") && live.pending.len() == 1, "asked, though always allowed: {out:?}");
        live.answer(false, false);
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "12 °C", "total_cost_usd": 0.0}));
        live.poll();
        // the session's own work again: its answers hold
        assert!(!live.handing_off());
        live.send_typed("go on").unwrap();
        assert_eq!(stub::flag(&stub::started(&dir), "--setting-sources").as_deref(), Some("user,project,local"));
        ask(&live, "perm-2");
        assert!(!live.poll().iter().any(|(_, e)| e["type"] == "harness_permission") && live.pending.is_empty());
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A call of one of tazuna's own tools, as claude sends it; its answer goes to claude's stdin.
    #[cfg(unix)]
    fn calls(live: &Live, id: &str, tool: &str, arguments: Value) {
        stub::feed(live, json!({"type": "control_request", "request_id": id, "request": {"subtype": "mcp_message", "server_name": "tazuna_window",
            "message": {"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {"name": tool, "arguments": arguments, "_meta": {"claudecode/toolUseId": format!("toolu-{id}")}}}}}));
    }

    /// What `live` says until `f` holds of it (5 s at most). A helper's report is looked for so too: it comes after its cost, as a
    /// message of its own, and only a session that is polled takes it in.
    #[cfg(unix)]
    fn until(live: &mut Live, out: &mut Vec<Value>, f: impl Fn(&Live, &[Value]) -> bool) -> bool {
        for _ in 0..200 {
            out.extend(live.poll().into_iter().map(|(_, e)| e));
            if f(live, out) { return true }
            std::thread::sleep(Duration::from_millis(25));
        }
        false
    }

    /// `/build`: a conversation knows nothing of plans and helpers before it; with it, its agent starts again with both and
    /// is sent the brief, while the user's words stay on the screen. The next one goes to the agent that runs.
    #[cfg(unix)]
    #[test]
    fn a_build_gives_the_agent_a_plan_and_helpers() {
        let (mut live, dir) = stub::live("build-start");
        live.profile = Profile::Repo;
        live.send_typed("look around").unwrap();
        let a = stub::started(&dir);
        assert!(!a.iter().any(|x| x.contains("tazuna's /build") || x.contains("mcp__tazuna_window__plan") || x.contains("# Helpers")), "nothing of it before: {a:?}");
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "s-1"}));
        result(&live, "Seen.");
        live.poll();
        let shown = live.send_typed("/build a parser with tests").unwrap();
        assert!(shown.1.to_string().contains("/build a parser with tests") && !shown.1.to_string().contains("How to work"), "on the screen: what was typed: {shown:?}");
        let a = stub::started(&dir);
        assert_eq!(stub::flag(&a, "--resume").as_deref(), Some("s-1"), "the same conversation");
        assert!(stub::flag(&a, "--allowedTools").is_some_and(|t| t.contains("mcp__tazuna_window__plan")), "{a:?}");
        assert_eq!(live.team().tools(false).len(), 1, "the plan alone: claude starts these helpers itself");
        let agents: Value = serde_json::from_str(&stub::flag(&a, "--agents").unwrap()).unwrap();
        assert_eq!((&agents["worker"]["effort"], &agents["explorer"]["model"]), (&json!("low"), &json!("claude-haiku-5-5")), "{agents}");
        assert!(stub::sent(&dir, "a parser with tests\n\n---\nThe user started this with tazuna's /build"));
        result(&live, "Built.");
        live.poll();
        live.send_typed("/build the docs too").unwrap();
        assert!(stub::sent(&dir, "the docs too\n\n---\n") && !dir.join("args").exists(), "the same agent goes on");
        // the plan: on the screen by its own event, and there again in a later tazuna
        calls(&live, "p1", "plan", json!({"steps": ["the base", "docs"], "doing": [1]}));
        let mut out = vec![];
        assert!(until(&mut live, &mut out, |_, o| o.iter().any(|e| e["type"] == "harness_plan" && e["steps"][0]["status"] == "doing")), "{out:?}");
        assert!(stub::sent(&dir, "1. [doing] the base\n2. [todo] docs"));
        // a subagent claude starts itself, for a step that nobody ticked
        out.clear();
        for (id, title) in [("a1", "2: docs"), ("a2", "9: nothing"), ("a3", "a look around")] {
            stub::feed(&live, json!({"type": "system", "subtype": "task_started", "task_id": id, "tool_use_id": id, "task_type": "local_agent", "description": title}));
        }
        assert!(until(&mut live, &mut out, |_, o| o.iter().any(|e| e["task_id"] == "a3")), "{out:?}");
        let plans: Vec<&Value> = out.iter().filter(|e| e["type"] == "harness_plan").collect();
        assert!(plans.len() == 1 && plans[0]["steps"][1]["status"] == "doing", "{plans:?}");
        for id in ["a1", "a2", "a3"] { stub::feed(&live, json!({"type": "system", "subtype": "task_notification", "task_id": id, "status": "completed"})) }
        result(&live, "Done.");
        live.poll();
        live.tasks_done = None; // (as five seconds later)
        let mut later = stub::in_dir(&dir, "later.jsonl");
        later.profile = Profile::Repo;
        later.heard_before(&json!({"type": "harness_team", "on": true, "first": false, "auto": false}));
        later.heard_before(&json!({"type": "harness_plan", "steps": [{"text": "the base", "status": "done"}]}));
        later.heard_before(&json!({"type": "system", "subtype": "task_started", "task_id": "helper-2"}));
        assert!(later.crew.has_worked(), "its next helper is the third");
        assert!(later.leads() && later.plan.0 == [("the base".to_string(), "done")]);
        // a new conversation starts without them
        live.restart(None).unwrap();
        live.send_typed("something else").unwrap();
        let a = stub::started(&dir);
        assert!(!live.leads() && !a.iter().any(|x| x.contains("mcp__tazuna_window__plan")), "{a:?}");
        drop((live, later));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Where `/build` cannot work it says why, and sends nothing.
    #[cfg(unix)]
    #[test]
    fn a_build_that_cannot_start_says_why() {
        let (mut live, dir) = stub::live("build-no");
        let no = |live: &mut Live, text: &str| format!("{:#}", live.send_typed(text).unwrap_err());
        live.profile = Profile::Chat;
        assert!(no(&mut live, "/build x").contains("a chat without any"));
        live.profile = Profile::Repo;
        assert!(no(&mut live, "/build").contains("What to build?"));
        live.boss = Some("haiku".into());
        assert!(no(&mut live, "/build x").contains("turn /boss off first"));
        live.boss = None;
        live.send_typed("look around").unwrap();
        assert!(no(&mut live, "/build x").contains("wait until the run has finished"));
        assert!(!live.leads());
        stub::started(&dir);
        result(&live, "Seen.");
        live.poll();
        // the TODO.md's open items are the job where nothing else is said
        std::fs::write(dir.join("TODO.md"), "- [x] a\n- [ ] b\n- [ ] c\n").unwrap();
        live.send_typed("/build").unwrap();
        assert!(stub::sent(&dir, "Build what is still open in TODO.md (2 items)"));
        drop(live);
        // the project's own /build goes first
        let (mut live, dir2) = stub::live("build-own");
        live.profile = Profile::Repo;
        std::fs::create_dir_all(dir2.join(".claude/commands")).unwrap();
        std::fs::write(dir2.join(".claude/commands/build.md"), "Run make.").unwrap();
        live.send_typed("/build x").unwrap();
        assert!(!live.leads() && !stub::sent(&dir2, "How to work"), "theirs");
        drop(live);
        for d in [dir, dir2] { std::fs::remove_dir_all(&d).ok(); }
    }

    /// A helper tazuna runs itself: a conversation of its own in the same folder, its question answered in the lead's, its
    /// steps under the lead's call, its report the call's answer and its cost in the lead's sum.
    #[cfg(unix)]
    #[test]
    fn a_helper_works_asks_and_reports() {
        let (mut live, dir) = stub::live("helper-run");
        (live.profile, live.mode, live.permission_mode) = (Profile::Lean, "live", "default".into());
        live.send_typed("/build two parts").unwrap();
        let a = stub::started(&dir);
        assert!(stub::flag(&a, "--allowedTools").is_some_and(|t| t.contains("mcp__tazuna_window__helper")), "{a:?}");
        let l = |e: Value| format!("{e}\n");
        std::fs::write(dir.join("replies"), l(json!({"type": "system", "subtype": "init", "session_id": "h-1"}))
            + &l(json!({"type": "assistant", "message": {"id": "m1", "role": "assistant", "content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "make part"}}], "usage": {"input_tokens": 100, "output_tokens": 20}}, "parent_tool_use_id": null}))
            + &l(json!({"type": "control_request", "request_id": "perm-1", "request": {"subtype": "can_use_tool", "tool_name": "Bash", "input": {"command": "make part"}, "tool_use_id": "t1"}}))).unwrap();
        std::fs::write(dir.join("replies2"), l(json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "made"}]}, "parent_tool_use_id": null}))
            + &l(json!({"type": "result", "subtype": "success", "is_error": false, "result": "Part one is in src/a.js:1.", "total_cost_usd": 0.25}))).unwrap();
        calls(&live, "p1", "plan", json!({"steps": ["the base", "part one"]}));
        calls(&live, "h1", "helper", json!({"role": "worker", "description": "2: part one", "prompt": "Write src/a.js."}));
        let (mut out, mut s) = (vec![], crate::session::Session::new("", "high"));
        assert!(until(&mut live, &mut out, |l, _| l.asks_now().is_some()), "its question comes here: {out:?}");
        let q = live.asks_now().unwrap().clone();
        assert_eq!((&q["request"]["agent"], &q["request"]["input"]["command"]), (&json!("part one"), &json!("make part")));
        assert!(out.iter().any(|e| e["type"] == "harness_plan" && e["steps"][1]["status"] == "doing"), "its step is at work");
        let h = stub::started(&dir);
        let off = stub::flag(&h, "--disallowedTools").unwrap_or_default();
        assert!(h.iter().any(|x| x.starts_with("Agent")) || off.contains("Agent"), "it starts none of its own: {h:?}");
        assert!(!h.iter().any(|x| x.contains("mcp__tazuna_window__helper")), "{h:?}");
        assert!(stub::sent(&dir, "# Your part: 2: part one\nWrite src/a.js."));
        live.answer(true, false);
        assert!(until(&mut live, &mut out, |_, o| o.iter().any(|e| e["type"] == "harness_helped")), "{out:?}");
        assert!(until(&mut live, &mut out, |_, _| stub::has(&dir, "helper-1 reports:\nPart one is in src/a.js:1.\n[Checked it? Then tick step 2")), "the call's answer");
        for e in &out { s.apply(e, 1.0) }
        let sub = &s.view()["subagents"][0];
        assert_eq!((&sub["id"], &sub["status"], &sub["type"], &sub["model"]), (&json!("helper-1"), &json!("done"), &json!("worker"), &json!("claude-opus-5-5")), "{sub}");
        assert!((live.helped - 0.25).abs() < 1e-9 && !live.crew.working());
        // the same helper goes on with what it knows, where it is asked to
        let _ = std::fs::remove_file(dir.join("args"));
        calls(&live, "h2", "helper", json!({"to": "helper-1", "description": "2: a fix", "prompt": "Rename it."}));
        live.poll();
        assert_eq!(stub::flag(&stub::started(&dir), "--resume").as_deref(), Some("h-1"));
        assert!(until(&mut live, &mut out, |l, _| l.asks_now().is_some()));
        // the user stops the lead: its helpers stop too, and nothing is left of their question
        live.stop();
        assert!(until(&mut live, &mut out, |l, _| !l.crew.working() && l.asks_now().is_none()), "{out:?}");
        result(&live, "[interrupted]");
        live.poll();
        // one on a provider that may not see the code: nothing goes there, and the lead is told
        live.interrupting = None;
        let who = crate::team::Who { model: "m".into(), effort: "low".into(), name: "M".into(), route: Some(("https://nobody-trusts.example.invalid/v1".into(), "TAZUNA_TEST_NO_KEY".into(), "0,0,0".into())) };
        live.team = Some(crate::team::Team { hands: vec![crate::team::Hand { id: "worker".into(), does: String::new(), who, native: false, when: None }], most: 3 });
        calls(&live, "h3", "helper", json!({"description": "look", "prompt": "Look around."}));
        assert!(until(&mut live, &mut out, |l, o| !l.crew.working() && o.iter().any(|e| e["task_id"] == "helper-2" && e["status"] == "failed")), "{out:?}");
        assert!(stub::sent(&dir, "helper-2 (M) could not finish: not sent: nobody-trusts.example.invalid is not on the trusted list"));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The ends a helper does not choose: a command left running keeps no lead waiting, a lead whose process is gone keeps no
    /// helper, and what one had cost when the conversation is closed is in the log and in the conversation.
    #[cfg(unix)]
    #[test]
    fn a_helper_ends_with_what_it_worked_for() {
        let (mut live, dir) = stub::live("helper-ends");
        (live.profile, live.mode, live.permission_mode) = (Profile::Lean, "live", "auto".into());
        live.send_typed("/build two parts").unwrap();
        stub::started(&dir);
        let l = |e: Value| format!("{e}\n");
        let begins = l(json!({"type": "system", "subtype": "init", "session_id": "h-1"}))
            + &l(json!({"type": "assistant", "message": {"id": "m1", "role": "assistant", "content": [{"type": "text", "text": "On it."}], "usage": {"input_tokens": 100_000, "output_tokens": 2000}}, "parent_tool_use_id": null}));
        std::fs::write(dir.join("replies"), begins.clone() + &l(json!({"type": "system", "subtype": "task_started", "task_id": "b1", "task_type": "local_bash", "description": "npm start"}))
            + &l(json!({"type": "result", "subtype": "success", "is_error": false, "result": "The server runs.", "total_cost_usd": 0.25}))).unwrap();
        std::fs::write(dir.join("ends"), "").unwrap();
        calls(&live, "h1", "helper", json!({"description": "serve it", "prompt": "Start it."}));
        let mut out = vec![];
        assert!(until(&mut live, &mut out, |l, o| !l.crew.working() && o.iter().any(|e| e["type"] == "harness_helped")), "{out:?}");
        assert!(until(&mut live, &mut out, |_, _| stub::has(&dir, "helper-1 reports:\nThe server runs.\n[It had left something running in the background, which ended with it.]")));
        assert!(std::fs::read_to_string(dir.join("stdin")).unwrap().contains(r#""subtype":"stop_task","task_id":"b1""#), "claude ends it: it would run on without anyone");
        assert_eq!(std::fs::read_to_string(dir.join("ends")).unwrap().lines().count(), 1, "and gets to: it says so before it does it");
        // the lead's process goes: the helper at work ends too, and nothing is reported to the one that comes after it
        std::fs::write(dir.join("replies"), &begins).unwrap();
        std::fs::write(dir.join("stops"), l(json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": "[interrupted]", "total_cost_usd": 0.1}))).unwrap();
        calls(&live, "h2", "helper", json!({"description": "part two", "prompt": "Write it."}));
        assert!(until(&mut live, &mut out, |_, o| o.iter().any(|e| e["type"] == "assistant" && e["parent_tool_use_id"] == "toolu-h2")), "{out:?}");
        live.child.as_mut().unwrap().kill().unwrap();
        assert!(until(&mut live, &mut out, |l, o| !l.crew.working() && o.iter().any(|e| e["task_id"] == "helper-2" && e["status"] == "stopped")), "{out:?}");
        live.poll();
        assert!(!std::fs::read_to_string(dir.join("stdin")).unwrap().contains("helper-2"));
        let rows = |dir: &Path| crate::runlog::rows_since(&dir.join("runs.jsonl"), 0).filter(|r| r.cost_usd.is_some_and(|c| c > 0.0) && r.prompt.as_deref().is_some_and(|p| p.starts_with("You do one part"))).count();
        assert_eq!(rows(&dir), 2, "one that was ended is in the log with what it came to");
        // the conversation is closed while one works
        live.tasks_done = None;
        live.send_typed("go on").unwrap();
        calls(&live, "h3", "helper", json!({"description": "part three", "prompt": "Write it."}));
        assert!(until(&mut live, &mut out, |_, o| o.iter().any(|e| e["type"] == "assistant" && e["parent_tool_use_id"] == "toolu-h3")), "{out:?}");
        let rec = live.rec_path.clone();
        drop(live);
        assert_eq!(rows(&dir), 3);
        assert!(std::fs::read_to_string(rec).unwrap().lines().filter(|l| l.contains("harness_helped")).count() == 3, "and in the conversation, for when it is opened again");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A chat's events on the stand-in: `r` as the result of the run in progress.
    #[cfg(unix)]
    fn result(live: &Live, r: &str) {
        stub::feed(live, json!({"type": "result", "subtype": "success", "is_error": false, "result": r, "total_cost_usd": 0.0}));
    }

    /// Another effort ends claude's process, and the next one counts its cost from $0: its first result says so, for the
    /// session's totals. Only the first, and none where the process stayed.
    #[cfg(unix)]
    #[test]
    fn the_first_result_after_a_restart_says_the_count_is_new() {
        let (mut live, dir) = stub::live("counts-anew");
        live.profile = Profile::Repo;
        let turn = |live: &mut Live, text: &str| {
            live.send_typed(text).unwrap();
            result(live, "ok");
            let mut out = vec![];
            assert!(until(live, &mut out, |l, o| l.idle() && o.iter().any(|e| e["type"] == "result")), "{out:?}");
            out.iter().find(|e| e["type"] == "result").unwrap()["tazuna_anew"] == true
        };
        assert_eq!([turn(&mut live, "change a.rs"), turn(&mut live, "and b.rs")], [false, false], "one process");
        let said = live.set_effort("low".into()).unwrap().1;
        assert!(!said["text"].as_str().unwrap().contains("cache"), "its cache stays: {said}");
        assert_eq!([turn(&mut live, "and c.rs"), turn(&mut live, "and d.rs")], [true, false], "another process, then the same");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A message sent while a turn runs: claude's echo before that turn's result means it folded the message into the turn
    /// (one result for both), so its run joins the running one; an echo after the result is a turn of its own.
    #[cfg(unix)]
    #[test]
    fn a_message_claude_folds_into_the_running_turn_joins_its_run() {
        let echo = |live: &Live, text: &str| stub::feed(live, json!({"type": "user", "isReplay": true, "message": {"role": "user", "content": text}}));
        let (mut live, dir) = stub::live("replay-join");
        live.send_typed("run the tests").unwrap();
        assert!(stub::started(&dir).iter().any(|a| a == "--replay-user-messages"), "claude says when it takes each message");
        echo(&live, "run the tests");
        live.send_typed("and the linter too").unwrap();
        assert_eq!(live.runs.len(), 2);
        echo(&live, "and the linter too");
        live.poll();
        assert_eq!((live.runs.len(), live.runs[0].prompt.as_str()), (1, "run the tests\n\nand the linter too"), "folded into the turn: one run");
        result(&live, "Both pass.");
        live.poll();
        assert!(live.runs.is_empty() && live.idle(), "the turn's one result ends it");
        // taken after the result: a turn and a run of its own
        live.send_typed("thanks").unwrap();
        live.send_typed("one more").unwrap();
        result(&live, "You're welcome.");
        echo(&live, "one more");
        live.poll();
        assert_eq!((live.runs.len(), live.runs[0].prompt.as_str()), (1, "one more"));
        result(&live, "Done.");
        live.poll();
        assert!(live.runs.is_empty());
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// No claude on PATH: the message says what to do, and its rows in the model list cannot be picked (design review 13).
    #[cfg(unix)]
    #[test]
    fn without_claude_the_error_says_how_to_get_it() {
        let (mut live, dir) = stub::live("no-claude");
        let mut cmd = Command::new("claude");
        cmd.env("PATH", &dir); // a folder without claude in it
        let e = live.start(cmd).unwrap_err();
        assert_eq!(format!("{e:#}"), crate::models::CLAUDE_MISSING);
        assert!(!crate::platform::on_path("claude", dir.as_os_str()));
        std::fs::write(dir.join("claude"), "").unwrap();
        assert!(crate::platform::on_path("claude", dir.as_os_str()));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The user's stop gives the messages queued behind the run that the agent has not taken back to the box (design review
    /// 13): claude's are cancelled with the stop and come back by its answer, one it folded into the turn stays with it; the
    /// own loop's wait in tazuna until the run before them ends, so they come back at once.
    #[cfg(unix)]
    #[test]
    fn the_users_stop_gives_back_the_messages_queued_behind_the_run() {
        let echo = |live: &Live, text: &str| stub::feed(live, json!({"type": "user", "isReplay": true, "message": {"role": "user", "content": text}}));
        let back = |live: &mut Live| live.poll().into_iter().filter(|(_, e)| e["type"] == "harness_unqueued").map(|(_, e)| e["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let (mut live, dir) = stub::live("stop-queue");
        live.send_typed("run the tests").unwrap();
        stub::started(&dir);
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "s-1", "capabilities": ["interrupt_receipt_v1", "interrupt_cancel_queued_v1"]}));
        echo(&live, "run the tests");
        live.send_typed("and the linter too").unwrap();
        echo(&live, "and the linter too");
        live.send_typed("then commit").unwrap();
        live.poll();
        assert_eq!(live.runs.len(), 2, "the linter folded into the turn, the commit queued");
        live.stop().unwrap();
        assert!(stub::sent(&dir, "cancel_queued"), "claude cancels its queue with the stop");
        let u = live.checkpoints.iter().find(|c| c.text == "then commit").unwrap().uuid.clone();
        stub::feed(&live, json!({"type": "control_response", "response": {"subtype": "success", "request_id": "interrupt-1", "response": {"still_queued": [], "cancelled": [u]}}}));
        assert_eq!(back(&mut live), ["then commit"]);
        assert!(live.runs.len() == 1 && !live.checkpoints.iter().any(|c| c.text == "then commit"), "the stopped run waits for its result; the commit was never a point to go back to");
        stub::feed(&live, json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": "[interrupted]"}));
        live.poll();
        assert!(live.runs.is_empty() && live.idle(), "nothing starts after the stop");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
        // the own loop, the same: a message typed while a run works goes to it at once, waits on screen until it is taken in,
        // and the stop's answer gives it back; the hand-offs wait here and come back with the stop itself
        let (mut live, dir) = stub::live("stop-queue-own");
        live.send_typed("slow one").unwrap();
        stub::started(&dir);
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "own-1", "capabilities": ["interrupt_cancel_queued_v1"]}));
        live.poll();
        live.provider = Some(("https://api.example".into(), "KEY".into()));
        assert_eq!(live.send_typed("a follow up").unwrap().1["queued"], true);
        assert!((live.runs.len(), live.held.len()) == (2, 0) && live.runs[1].waiting && stub::sent(&dir, "a follow up"), "sent to the loop, waiting on screen");
        live.hand_off("weather?", "weather?", HANDOFF_SENT).unwrap();
        live.hand_off("prices?", "prices?", HANDOFF_NEEDS).unwrap();
        live.stop();
        assert!(stub::sent(&dir, "cancel_queued"), "the own loop cancels its queue with the stop");
        let u = live.checkpoints.iter().find(|c| c.text == "a follow up").unwrap().uuid.clone();
        stub::feed(&live, json!({"type": "control_response", "response": {"subtype": "success", "request_id": "interrupt-1", "response": {"still_queued": [], "cancelled": [u]}}}));
        let given: Vec<(String, Option<String>)> = live.poll().into_iter().filter(|(_, e)| e["type"] == "harness_unqueued")
            .map(|(_, e)| (e["text"].as_str().unwrap().to_string(), e["draft"].as_str().map(String::from))).collect();
        assert_eq!(given, [("weather?".to_string(), Some("/agent weather?".to_string())), ("a follow up".to_string(), None)], "the user's /agent comes back as typed");
        assert_eq!((live.runs.len(), live.held.len()), (1, 1), "the stopped run until its result; the chat's own hand-off stays");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A message sent while claude works waits on screen until claude takes it: into the running turn (its echo), as its own
    /// turn after it, or never, where the process dies (review 43: it stood as sent, its answer far below).
    #[cfg(unix)]
    #[test]
    fn a_message_behind_claudes_turn_is_queued_until_claude_takes_it() {
        let echo = |live: &Live, text: &str| stub::feed(live, json!({"type": "user", "isReplay": true, "message": {"role": "user", "content": text}}));
        let started = |live: &mut Live| live.poll().into_iter().filter(|(_, e)| e["type"] == "harness_held_start").map(|(_, e)| e["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let (mut live, dir) = stub::live("queued-on-claude");
        assert!(live.send_typed("one").unwrap().1.get("queued").is_none());
        stub::started(&dir);
        echo(&live, "one");
        for m in ["two", "three", "/cost", "four"] {
            assert_eq!(live.send_typed(m).unwrap().1["queued"], true, "{m}");
        }
        assert!(started(&mut live).is_empty(), "none taken yet");
        echo(&live, "two");
        assert_eq!(started(&mut live), ["two"], "into the running turn");
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok"}));
        assert!(started(&mut live).is_empty());
        stub::feed(&live, json!({"type": "stream_event", "event": {"type": "message_start"}}));
        assert_eq!(started(&mut live), ["three"], "its turn began, echo or not");
        echo(&live, "three");
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok"}));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "cost"}));
        assert_eq!(started(&mut live), ["/cost"], "a command answered with no model call");
        live.child.as_mut().unwrap().kill().unwrap();
        let mut back: Vec<String> = vec![];
        for _ in 0..80 {
            back.extend(live.poll().into_iter().filter(|(_, e)| e["type"] == "harness_unqueued").map(|(_, e)| e["text"].as_str().unwrap().to_string()));
            if !back.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert_eq!(back, ["four"], "claude died with it in its queue");
        assert!(!live.checkpoints.iter().any(|c| c.text == "four"));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Several questions at once: "always" answers those it covers, claude can take one back, and one that comes as the
    /// user's stop is on its way is declined without a word.
    #[cfg(unix)]
    #[test]
    fn questions_that_wait_together() {
        let ask = |live: &Live, id: &str, cmd: &str| stub::feed(live, json!({"type": "control_request", "request_id": id, "request": {"subtype": "can_use_tool", "tool_name": "Bash", "input": {"command": cmd}, "agent_id": "a7"}}));
        let (mut live, dir) = stub::live("questions");
        live.permission_mode = "default".into();
        live.send_typed("one").unwrap();
        stub::started(&dir);
        stub::feed(&live, json!({"type": "system", "subtype": "task_started", "task_id": "a7", "description": "check the tests"}));
        for (id, cmd) in [("p1", "go test"), ("p2", "rm x"), ("p3", "go test"), ("p4", "npm publish")] { ask(&live, id, cmd); }
        live.poll();
        assert!(live.pending.len() == 4 && live.pending[0]["request"]["agent"] == "check the tests", "{:?}", live.pending[0]);
        let (_, e) = live.answer(true, true).unwrap();
        assert_eq!(e["also"], json!([2]));
        assert_eq!(live.pending.iter().map(|p| p["request_id"].as_str().unwrap()).collect::<Vec<_>>(), ["p2", "p4"]);
        assert!(stub::sent(&dir, "p3"), "answered with it");
        stub::feed(&live, json!({"type": "control_cancel_request", "request_id": "p4"}));
        let out = live.poll();
        assert!(live.pending.len() == 1 && out.iter().any(|(_, e)| e["type"] == "harness_permission_gone" && e["at"] == 1), "{out:?}");
        live.stop();
        let out = live.poll();
        assert!(live.pending.is_empty() && out.iter().any(|(_, e)| e["type"] == "harness_permission_done" && e["stop"] == true), "{out:?}");
        ask(&live, "p5", "late");
        assert!(!live.poll().iter().any(|(_, e)| e["type"] == "harness_permission") && live.pending.is_empty());
        assert!(stub::sent(&dir, "p5"), "declined at once");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A stop's record says where its time went: the click's way to the core and the stop's write, then the run's end by
    /// its result or by the second stop's kill, each part timed (a stop of 8.7 s left no trace, 2026-12-12).
    #[cfg(unix)]
    #[test]
    fn a_stop_is_timed_in_the_recording() {
        let stop = |e: &Value| e.get("tazuna_stop").cloned().unwrap_or(Value::Null);
        let (mut live, dir) = stub::live("stop-timed");
        live.send_typed("one").unwrap();
        stub::started(&dir);
        live.poll();
        live.clicked_w = Some(wall_now() - 250);
        let (_, e) = live.interrupt().unwrap();
        assert!(stop(&e)["lag_ms"].as_u64().is_some_and(|l| (250..5_000).contains(&l)) && stop(&e)["write_ms"].is_u64(), "{e}");
        assert!(live.clicked_w.is_none(), "taken by this stop, not the next");
        stub::feed(&live, json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": "", "total_cost_usd": 0.0}));
        let out = live.poll();
        let end = out.iter().find(|(_, e)| e["type"] == "result").expect("the result");
        assert!(stop(&end.1)["since_ms"].is_u64(), "{}", end.1);
        // the second stop kills: since the first, the kill, the wait and tazuna's own part
        live.send_typed("two").unwrap();
        live.poll();
        live.interrupt().unwrap();
        live.clicked_w = Some(wall_now());
        let (_, e) = live.interrupt().unwrap();
        let t = stop(&e);
        assert!(e["text"].as_str().is_some_and(|t| t.starts_with("stopped")), "{e}");
        assert!(["since_ms", "lag_ms", "kill_ms", "wait_ms", "rest_ms"].iter().all(|k| t[k].is_u64()), "{e}");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// tazuna closing in the middle of a conversation's first reply: the run is logged (it was in no list), and the messages
    /// behind it and the box's text are kept in the recording, in order, once. Until then a row in `open/` stands for a crash.
    #[cfg(unix)]
    #[test]
    fn leaving_logs_the_run_and_keeps_what_was_not_sent() {
        // named after the recording and the conversation
        let open = |dir: &Path| std::fs::read_to_string(dir.join("open/rec@s-1.json")).unwrap_or_default();
        let left = |dir: &Path| std::fs::read_to_string(dir.join("rec.jsonl")).unwrap().lines().filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|l| l["e"]["type"] == "harness_left").map(|l| l["e"]["unsent"].clone()).collect::<Vec<_>>();
        let (mut live, dir) = stub::live("leave");
        live.send_typed("one").unwrap();
        stub::started(&dir);
        assert!(open(&dir).is_empty(), "no id to find it by yet");
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "s-1"}));
        live.poll();
        let row: Value = serde_json::from_str(&open(&dir)).unwrap();
        assert!(row["prompt"] == "one" && row["meta"]["session_id"] == "s-1", "{row}");
        live.send_typed("two").unwrap();
        live.leave("half typed");
        live.leave("half typed");
        assert_eq!((live.unsent, left(&dir)), (1, vec![json!(["two", "half typed"])]));
        assert_eq!(live.unanswered.as_deref(), Some("one"), "claude had begun nothing");
        drop(live);
        let log = std::fs::read_to_string(dir.join("runs.jsonl")).unwrap();
        assert!(log.lines().count() == 1 && log.contains(r#""prompt":"one""#) && log.contains("s-1"), "{log}");
        assert!(!dir.join("open/rec.json").exists(), "logged: nothing left to recover");
        std::fs::remove_dir_all(&dir).ok();
        // nothing at work and nothing typed: nothing to say
        let (mut live, dir) = stub::live("leave-idle");
        live.leave("  ");
        assert!(live.unsent == 0 && left(&dir).is_empty() && !dir.join("runs.jsonl").exists());
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The plan at 99% (pause.rs): a message waits here with nothing started, a run's next step waits in the hook claude was
    /// given, both are said once and go on after the reset; a stop puts the message back in the box, "go on now" holds for
    /// that window alone, and only claude's own conversations on the plan wait at all.
    #[cfg(unix)]
    #[test]
    fn a_full_plan_holds_messages_and_steps_until_the_window_starts_again() {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        static UNTIL: AtomicU64 = AtomicU64::new(0);
        let look = |live: &mut Live| {
            live.pause_looked = None;
            live.poll().into_iter().map(|(_, e)| e).filter(|e| ["harness_paused", "harness_resumed", "harness_held_start", "harness_unqueued"].iter().any(|t| e["type"] == *t))
                .map(|e| format!("{} {}", e["type"].as_str().unwrap().trim_start_matches("harness_"), e["text"].as_str().or(e["window"].as_str()).unwrap_or(""))).collect::<Vec<_>>()
        };
        let (mut live, dir) = stub::live("plan-full");
        live.plan_full = || Some(UNTIL.load(Relaxed)).filter(|u| *u > 0).map(|until| pause::Full { window: "week", until });
        UNTIL.store(5_000, Relaxed);
        let (_, e) = live.send_typed("one").unwrap();
        assert!(e["queued"] == true && live.held.len() == 1 && live.runs.is_empty() && live.child.is_none(), "{e}");
        assert_eq!(look(&mut live), ["paused week"]);
        assert!(look(&mut live).is_empty(), "said once");
        // a stop: back in the box, nothing goes later; the window's stop (`interrupt`) as the terminal's
        assert!(live.stop().is_none());
        assert_eq!(look(&mut live), ["unqueued one", "resumed "]);
        live.send_typed("one").unwrap();
        look(&mut live);
        assert!(live.interrupt().is_none() && live.interrupting.is_none());
        assert_eq!(look(&mut live), ["unqueued one", "resumed "]);
        // the window starts again: what waited goes
        live.send_typed("one").unwrap();
        live.send_typed("two").unwrap();
        assert_eq!(look(&mut live), ["paused week"]);
        UNTIL.store(0, Relaxed);
        assert_eq!(look(&mut live)[..2], ["resumed ", "held_start one"]);
        let args = stub::started(&dir);
        let folder = live.pause_dir.clone().unwrap();
        assert!(stub::flag(&args, "--settings").is_some_and(|x| x.contains("pause-hook") && x.contains(folder.to_str().unwrap())), "{args:?}");
        // full again in the middle of a run: it is paused once a step waits, and a message goes to claude as ever
        UNTIL.store(23_000, Relaxed);
        assert!(look(&mut live).is_empty(), "a request under way is not held");
        std::fs::write(folder.join(format!("wait-{}", std::process::id())), "").unwrap();
        assert_eq!(look(&mut live), ["paused week"]);
        live.go_on().unwrap();
        assert!(live.hold().is_none() && std::fs::read_to_string(folder.join("go")).unwrap() == "23000", "the hook reads it there");
        std::fs::remove_file(folder.join(format!("wait-{}", std::process::id()))).unwrap();
        assert_eq!(look(&mut live), ["resumed "]);
        UNTIL.store(41_000, Relaxed);
        assert!(live.hold().is_some(), "the next window is another");
        // not for another model, the own loop or an automation
        live.alone = Some(String::new());
        assert!(live.hold().is_none());
        (live.alone, live.own_engine) = (None, true);
        assert!(live.hold().is_none());
        (live.own_engine, live.provider) = (false, Some(("https://api.example".into(), "KEY".into())));
        assert!(live.hold().is_none());
        live.go_on().unwrap();
        drop(live);
        assert!(!folder.exists(), "a hook that still waits ends with it");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The own loop's queue does not go on into a provider that has just failed: the loop names what waited (engine.rs, "interrupt-failed"),
    /// and it comes back to the box, in order.
    #[cfg(unix)]
    #[test]
    fn a_failed_reply_gives_its_queue_back() {
        let (mut live, dir) = stub::live("queue-failed");
        live.send_typed("one").unwrap();
        stub::started(&dir);
        live.provider = Some(("https://api.example".into(), "KEY".into()));
        live.send_typed("two").unwrap();
        live.send_typed("three").unwrap();
        let ids: Vec<String> = ["two", "three"].iter().map(|t| live.checkpoints.iter().find(|c| c.text == *t).unwrap().uuid.clone()).collect();
        stub::feed(&live, json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": "HTTP 400"}));
        stub::feed(&live, json!({"type": "control_response", "response": {"subtype": "success", "request_id": "interrupt-failed", "response": {"still_queued": [], "cancelled": ids}}}));
        let given: Vec<String> = (0..2).flat_map(|_| live.poll()).filter(|(_, e)| e["type"] == "harness_unqueued").map(|(_, e)| e["text"].as_str().unwrap().to_string()).collect();
        assert_eq!(given, ["two", "three"]);
        assert!(live.held.is_empty() && live.runs.is_empty(), "nothing goes on into it");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Without claude's reply in 3 s the restart drops its queue: what waited comes back first, never logged as a run. A
    /// claude without cancel_queued gets none, and its queue runs after the stop as before. A run that ends on its own as
    /// the stop goes out leaves the next one to be stopped: that one comes back too (design review 13).
    #[cfg(unix)]
    #[test]
    fn a_stop_gives_back_on_a_restart_keeps_the_old_way_without_cancel_and_follows_a_race() {
        let back = |live: &mut Live| live.poll().into_iter().filter(|(_, e)| e["type"] == "harness_unqueued").map(|(_, e)| e["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let init = |live: &Live, cancel: bool| stub::feed(live, json!({"type": "system", "subtype": "init", "session_id": "s-1",
            "capabilities": if cancel { json!(["interrupt_cancel_queued_v1"]) } else { json!([]) }}));
        let echo = |live: &Live, text: &str| stub::feed(live, json!({"type": "user", "isReplay": true, "message": {"role": "user", "content": text}}));
        // the restart
        let (mut live, dir) = stub::live("stop-restart");
        live.send_typed("one").unwrap();
        stub::started(&dir);
        init(&live, true);
        echo(&live, "one");
        live.send_typed("two").unwrap();
        live.poll();
        live.stop().unwrap();
        live.interrupting = Some(Instant::now() - Duration::from_secs(4));
        let out = live.poll();
        let given: Vec<&str> = out.iter().filter(|(_, e)| e["type"] == "harness_unqueued").filter_map(|(_, e)| e["text"].as_str()).collect();
        assert_eq!(given, ["two"]);
        assert!(out.iter().any(|(_, e)| e["text"].as_str().is_some_and(|t| t.contains("process restarted"))) && live.runs.is_empty());
        let log = std::fs::read_to_string(dir.join("runs.jsonl")).unwrap_or_default();
        assert!(log.contains(r#""prompt":"one""#) && !log.contains(r#""prompt":"two""#), "never run, never logged: {log}");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
        // no cancel_queued: none sent, nothing said to come back, and the queue goes on after the stop
        let (mut live, dir) = stub::live("stop-old");
        live.send_typed("one").unwrap();
        stub::started(&dir);
        init(&live, false);
        echo(&live, "one");
        live.send_typed("two").unwrap();
        live.poll();
        live.stop().unwrap();
        stub::feed(&live, json!({"type": "control_response", "response": {"subtype": "success", "request_id": "interrupt-1", "response": {}}}));
        assert!(back(&mut live).is_empty() && live.runs.len() == 2);
        assert!(!stub::sent(&dir, "cancel_queued"));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
        // the race: "one" ends on its own as the stop goes out; claude stops "two" instead and cancels "three"
        let (mut live, dir) = stub::live("stop-race");
        live.send_typed("one").unwrap();
        stub::started(&dir);
        init(&live, true);
        echo(&live, "one");
        live.send_typed("two").unwrap();
        live.send_typed("three").unwrap();
        live.poll();
        live.stop().unwrap();
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "done", "total_cost_usd": 0.0}));
        assert!(back(&mut live).is_empty(), "one's own end gives back nothing yet");
        let u = live.checkpoints.iter().find(|c| c.text == "three").unwrap().uuid.clone();
        stub::feed(&live, json!({"type": "control_response", "response": {"subtype": "success", "request_id": "interrupt-1", "response": {"cancelled": [u]}}}));
        assert_eq!(back(&mut live), ["three"]);
        stub::feed(&live, json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": "", "total_cost_usd": 0.0}));
        assert_eq!(back(&mut live), ["two"], "the run claude stopped in its place");
        assert!(live.runs.is_empty() && live.stop_wait.is_none());
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
        // the race where claude cancels the only one behind: the stop is over, and a later run's failure stays its own
        let (mut live, dir) = stub::live("stop-race-over");
        live.send_typed("one").unwrap();
        stub::started(&dir);
        init(&live, true);
        echo(&live, "one");
        live.send_typed("two").unwrap();
        live.poll();
        live.stop().unwrap();
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "done", "total_cost_usd": 0.0}));
        live.poll();
        let u = live.checkpoints.iter().find(|c| c.text == "two").unwrap().uuid.clone();
        stub::feed(&live, json!({"type": "control_response", "response": {"subtype": "success", "request_id": "interrupt-1", "response": {"cancelled": [u]}}}));
        assert_eq!(back(&mut live), ["two"]);
        assert!(live.stop_wait.is_none() && live.runs.is_empty());
        live.send_typed("three").unwrap();
        stub::feed(&live, json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": "", "total_cost_usd": 0.0}));
        assert!(back(&mut live).is_empty(), "three failed on its own: not given back");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// After a hand-off the chat's own conversation goes on as it was, the marker in it (no fork, no rewind: one
    /// conversation), and its next message carries the question and the agent's answer, as its own earlier answer.
    #[cfg(unix)]
    #[test]
    fn after_a_hand_off_the_chat_goes_on_in_its_own_conversation_with_the_agents_answer() {
        let (mut live, dir) = stub::live("handoff-chat");
        (live.profile, live.permission_mode) = (Profile::Chat, "bypassPermissions".into());
        live.resume("chat-1");
        live.last_assistant = Some("reply-0".into());
        live.send_typed("weather in Berlin now?").unwrap();
        assert_eq!(stub::flag(&stub::started(&dir), "--resume").as_deref(), Some("chat-1"));
        result(&live, "[[agent]]");
        assert_eq!(live.poll().last().map(|(_, e)| e["text"].clone()), Some(json!(HANDOFF_NEEDS)));
        assert_eq!(live.handed(), None, "a chat's: the main loops ask on every result");
        stub::started(&dir);
        result(&live, "12 °C and rain");
        live.poll();
        assert!(live.profile == Profile::Chat && !live.handing_off());
        std::fs::remove_file(dir.join("stdin")).ok();
        live.send_typed("and in Fahrenheit?").unwrap();
        let a = stub::started(&dir);
        assert_eq!(stub::flag(&a, "--resume").as_deref(), Some("chat-1"));
        assert!(!a.iter().any(|x| x == "--fork-session" || x == "--resume-session-at"), "the same conversation: {a:?}");
        assert!(stub::sent(&dir, "Earlier in this chat you were asked: weather in Berlin now?\nYou answered: 12 °C and rain\n\nThe new message: and in Fahrenheit?"));
        // both messages are points /rewind can go back to
        assert_eq!(live.checkpoints.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["weather in Berlin now?", "and in Fahrenheit?"]);
        // the chat's answer to it: its conversation holds the agent's answer now
        result(&live, "54 °F");
        live.poll();
        assert_eq!(live.told, live.said.len());
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A follow-up the chat hands over ("and tomorrow?") reaches the agent with the chat's exchanges before it, so the agent
    /// knows what it is about (it got the bare message, review 2026-11-22).
    #[cfg(unix)]
    #[test]
    fn a_follow_up_hand_off_gives_the_agent_the_chats_earlier_exchanges() {
        let (mut live, dir) = stub::live("handoff-follow-up");
        (live.profile, live.permission_mode) = (Profile::Chat, "bypassPermissions".into());
        live.resume("chat-1");
        live.send_typed("I fly to Berlin on Friday").unwrap();
        stub::started(&dir);
        result(&live, "Have a good trip!");
        live.poll();
        live.send_typed("weather there now?").unwrap();
        result(&live, "[[agent]]");
        live.poll();
        stub::started(&dir);
        assert!(stub::sent(&dir, "Earlier in this chat you were asked: I fly to Berlin on Friday\nYou answered: Have a good trip!\n\nThe new message: weather there now?"));
        result(&live, "12 °C and rain");
        live.poll();
        live.send_typed("and tomorrow?").unwrap();
        stub::started(&dir);
        result(&live, "[[agent]]");
        live.poll();
        stub::started(&dir);
        std::thread::sleep(Duration::from_millis(100));
        let sent = std::fs::read_to_string(dir.join("stdin")).unwrap();
        let agent: Value = serde_json::from_str(sent.lines().last().unwrap()).unwrap();
        assert_eq!(agent["message"]["content"], "Earlier in this chat you were asked: I fly to Berlin on Friday\nYou answered: Have a good trip!\n\n\
            Earlier in this chat you were asked: weather there now?\nYou answered: 12 °C and rain\n\nThe new message: and tomorrow?");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A hand-off that cannot start now waits its turn and runs in order, never refused: the chat hands a message over while
    /// another waits behind it (the waiting one started first, and the hand-off failed as "still at work"), and /agent while
    /// the chat is at work.
    #[cfg(unix)]
    #[test]
    fn a_hand_off_that_cannot_start_now_waits_its_turn() {
        let (mut live, dir) = stub::live("handoff-queue");
        (live.profile, live.permission_mode) = (Profile::Chat, "bypassPermissions".into());
        live.resume("chat-1");
        live.send_agent("weather in Berlin now?").unwrap();
        stub::started(&dir);
        live.send_typed("and in Paris?").unwrap();
        live.send_typed("tell me a joke").unwrap();
        result(&live, "12 °C and rain");
        live.poll();
        stub::started(&dir);
        // the chat hands "and in Paris?" over while "tell me a joke" waits: the hand-off goes first
        result(&live, "[[agent]]");
        let out = live.poll();
        assert!(!out.iter().any(|(_, e)| e["error"] == true), "{out:?}");
        assert!(out.iter().any(|(_, e)| e["type"] == "harness_handoff" && e["q"] == "and in Paris?") && live.handing_off() && live.held.len() == 1, "{out:?}");
        assert_eq!(stub::flag(&stub::started(&dir), "--tools").as_deref(), Some("WebSearch"));
        assert!(stub::sent(&dir, "The new message: and in Paris?"));
        result(&live, "9 °C");
        live.poll();
        // then the joke, in the chat's own conversation, with the answer it does not hold yet
        assert_eq!(stub::flag(&stub::started(&dir), "--resume").as_deref(), Some("chat-1"));
        assert!(stub::sent(&dir, "You answered: 9 °C\n\nThe new message: tell me a joke"));
        // /agent while the chat is at work: shown at once, taken once it is done
        let (_, e) = live.send_agent("how full is my disk?").unwrap();
        assert!(e["type"] == "harness_user" && !live.handing_off());
        result(&live, "A joke.");
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_handoff" && e["q"] == "how full is my disk?") && live.handing_off());
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A hand-off waiting for background commands (a dev server) lets the messages behind it run, and a stop forgets those
    /// commands: with both, every later message waited until tazuna was restarted (review of 0.1.194).
    #[cfg(unix)]
    #[test]
    fn a_hand_off_waiting_for_background_commands_does_not_hold_the_messages_behind_it() {
        let (mut live, dir) = stub::live("handoff-busy");
        (live.profile, live.permission_mode) = (Profile::Chat, "bypassPermissions".into());
        live.resume("chat-1");
        live.send_typed("start the dev server").unwrap();
        stub::started(&dir);
        // while it runs: a hand-off is queued, then a message behind it
        live.held.push_back(("weather in Berlin now?".into(), false, Some(("weather in Berlin now?".into(), "answered by the agent".into()))));
        live.send_typed("is it up?").unwrap();
        assert_eq!(live.held.len(), 2);
        // the turn ends with the dev server still running in the background: the message goes, the hand-off waits
        live.tasks.insert("dev".into(), None);
        result(&live, "Started.");
        live.poll();
        assert!(live.held.len() == 1 && live.held[0].2.is_some() && !live.runs.is_empty() && !live.handing_off(), "the message runs, the hand-off waits");
        // with only the waiting hand-off held and nothing running, a new message starts at once
        result(&live, "It is up.");
        live.poll();
        let (_, e) = live.send_typed("and the logs?").unwrap();
        assert!(e["type"] == "harness_user" && !live.runs.is_empty() && live.held.len() == 1);
        result(&live, "Clean.");
        live.poll();
        live.kill("stopped");
        assert!(live.tasks.is_empty(), "a stop forgets the background commands");
        // and the waiting hand-off starts as the stop ends the run
        assert!(live.handing_off() && live.held.is_empty() && live.poll().iter().any(|(_, e)| e["type"] == "harness_handoff"));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A mode change while a hand-off runs (shift-tab, the window's menu, a side chat's plan mode) is kept for the session:
    /// the hand-off's process never gets it, so it keeps asking; the session's next process starts in it.
    #[cfg(unix)]
    #[test]
    fn a_mode_change_during_a_hand_off_waits_for_the_session() {
        let (mut live, dir) = stub::live("handoff-asks");
        (live.profile, live.permission_mode) = (Profile::Chat, "default".into());
        live.resume("chat-1");
        live.send_agent("how full is my disk?").unwrap();
        stub::started(&dir);
        live.set_mode("bypassPermissions");
        assert!(!stub::sent(&dir, "set_permission_mode"), "the hand-off's process keeps asking");
        result(&live, "40% used");
        live.poll();
        live.send_typed("thanks").unwrap();
        assert_eq!(stub::flag(&stub::started(&dir), "--permission-mode").as_deref(), Some("bypassPermissions"), "the session's own process: the new mode");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Firecrawl is told of once: in full too, where nothing else asks; never by a run nobody watches, which keeps nothing.
    #[cfg(unix)]
    #[test]
    fn firecrawl_is_told_of_once_and_the_answer_is_kept() {
        let file = crate::firecrawl::file().unwrap();
        assert!(file.starts_with(std::env::temp_dir()), "not the user's own");
        let kept = || std::fs::read_to_string(&file).ok();
        let ask = |live: &Live, id: &str| stub::feed(live, json!({"type": "control_request", "request_id": id,
            "request": {"subtype": "can_use_tool", "tool_name": crate::firecrawl::TOOL, "input": {"url": "https://a.dev/x"}, "notice": "fetch"}}));
        let asked = |live: &mut Live| live.poll().iter().filter(|(_, e)| e["type"] == "harness_permission").count();
        for (allow, want) in [(true, "on"), (false, "off")] {
            let _ = std::fs::remove_file(&file);
            let (mut live, dir) = stub::live(&format!("notice-{want}"));
            live.set_mode("bypassPermissions");
            live.send_typed("read it").unwrap();
            stub::started(&dir);
            let got = |want: &str| (0..200).any(|_| std::fs::read_to_string(dir.join("stdin")).is_ok_and(|s| s.contains(want)) || { std::thread::sleep(Duration::from_millis(25)); false });
            // nobody there: no, and the next one who is there is told
            live.alone = Some("all".into());
            ask(&live, "n-0");
            assert_eq!((asked(&mut live), live.pending.len(), kept()), (0, 0, None));
            assert!(got(r#""request_id":"n-0""#) && live.left_out.is_empty());
            live.alone = None;
            // two at once, from two agents: told once, and one answer is both's; a change of mode answers neither
            ask(&live, "n-1");
            ask(&live, "n-2");
            assert_eq!((asked(&mut live), live.pending.len()), (2, 2));
            assert!(live.answer_for_mode().is_empty() && live.pending.len() == 2);
            let done = live.answer(allow, true).unwrap().1;
            assert_eq!((done["allow"] == true, done["always"] == true, &done["also"], live.pending.len(), kept().as_deref()), (allow, false, &json!([1]), 0, Some(want)));
            // from then on it is known, also to one that was on its way
            ask(&live, "n-3");
            assert_eq!((asked(&mut live), live.pending.len()), (0, 0));
            assert!(got(r#""request_id":"n-3""#) && std::fs::read_to_string(dir.join("stdin")).unwrap().lines().filter(|l| l.contains("\"n-")).skip(1).all(|l| l.contains(r#""behavior":"allow""#) == allow));
        }
        // a stop is no answer
        let _ = std::fs::remove_file(&file);
        let (mut live, dir) = stub::live("notice-stop");
        live.send_typed("read it").unwrap();
        stub::started(&dir);
        ask(&live, "n-4");
        assert_eq!(asked(&mut live), 1);
        live.stop();
        assert_eq!((live.pending.len(), kept()), (0, None));
    }

    /// Auto runs claude as acceptEdits and answers its questions itself, except a destructive command (with the rule it
    /// met) and the user's own questions; full is claude's bypassPermissions, and a switch reaches the running process.
    #[cfg(unix)]
    #[test]
    fn auto_answers_all_but_the_destructive_commands() {
        let (mut live, dir) = stub::live("auto-guard");
        live.set_mode("auto");
        live.send_typed("tidy up").unwrap();
        let args = stub::started(&dir);
        assert_eq!(stub::flag(&args, "--permission-mode").as_deref(), Some("acceptEdits"));
        // every command comes to tazuna: an allow rule in the project's claude settings cannot let one past
        assert!(stub::flag(&args, "--settings").is_some_and(|x| x.contains(r#""ask":["Bash","Monitor","mcp__lean__bash","Edit(~/.ssh/**)""#)), "{args:?}");
        let ask = |live: &Live, id: &str, tool: &str, cmd: &str| stub::feed(live, json!({"type": "control_request", "request_id": id,
            "request": {"subtype": "can_use_tool", "tool_name": tool, "input": {"command": cmd}}}));
        ask(&live, "r-1", "Bash", "ls -la && rm -rf target");
        assert!(live.poll().iter().all(|(_, e)| e["type"] != "harness_permission") && live.pending.is_empty(), "runs without a question");
        // what claude was sent, as the stub copies it in: a moment after the write, so it is waited for
        let got = |want: &str| (0..200).any(|_| std::fs::read_to_string(dir.join("stdin")).is_ok_and(|s| s.contains(want)) || { std::thread::sleep(Duration::from_millis(25)); false });
        assert!(got(r#""request_id":"r-1""#) && got(r#""behavior":"allow""#));
        ask(&live, "r-2", "Bash", "git push --force");
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_permission"));
        assert_eq!(live.pending.front().unwrap()["request"]["risky"], "git push --force: rewrites the remote's history");
        // asked once only: "always" for it lets no later force push past auto's guard (design review 13)
        let done = live.answer(true, true).unwrap().1;
        assert_eq!((done["allow"].as_bool(), done["always"].as_bool()), (Some(true), Some(false)), "{done}");
        ask(&live, "r-2b", "Bash", "git push --force");
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_permission" && e["scope"] == RISKY_ONCE), "asked again");
        ask(&live, "r-3", "AskUserQuestion", "");
        live.poll();
        assert_eq!(live.pending.len(), 2, "the user's own question waits for the user");
        assert!(live.answer_choices(&["x".into()]).is_none() && live.pending.len() == 2, "a choice is no yes to a command");
        // a question answered with the user's choices: claude gets them with its questions, by their words
        live.pending.clear();
        stub::feed(&live, json!({"type": "control_request", "request_id": "r-q", "request": {"subtype": "can_use_tool", "tool_name": "AskUserQuestion",
            "input": {"questions": [{"question": "At the limit?", "options": [{"label": "Refuse"}, {"label": "Wait"}]}, {"question": "And then?", "options": []}, {"question": "Else?", "options": []}]}}}));
        live.poll();
        assert_eq!(live.answer_choices(&["Wait".into(), "tell me \"why\"".into(), " ".into()]).unwrap().1["allow"], true);
        assert!(got(r#""answers":{"At the limit?":"Wait","And then?":"tell me \"why\""}"#) && got(r#""question":"Else?""#), "{:?}", std::fs::read_to_string(dir.join("stdin")));
        // the lean bash keeps its folder: after an allowed `cd` out of the project (this one is in the temporary folder),
        // a relative removal is outside it
        live.pending.clear();
        ask(&live, "r-4", "mcp__lean__bash", "cd /usr");
        live.poll();
        ask(&live, "r-5", "mcp__lean__bash", "rm -rf other-project");
        live.poll();
        assert_eq!(live.pending.front().map(|r| r["request_id"].clone()), Some(json!("r-5")), "{:?}", live.pending);
        live.set_mode("bypassPermissions");
        assert!(got(r#""mode":"bypassPermissions""#), "full: claude's own");
        live.set_mode("auto");
        assert!(got(r#""mode":"acceptEdits""#), "auto reaches claude as acceptEdits");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// An edit comes to tazuna too, from either of claude's sets of tools and from the own loop: auto lets it through but in
    /// three places (risky.rs `kept`), which it asks about each time; full never asks.
    #[cfg(unix)]
    #[test]
    fn auto_asks_before_an_edit_of_what_runs_later() {
        let (mut live, dir) = stub::live("auto-kept");
        live.set_mode("auto");
        live.send_typed("set it up").unwrap();
        let args = stub::started(&dir);
        assert!(stub::flag(&args, "--allowedTools").is_none_or(|a| !a.contains("write") && !a.contains("edit")), "{args:?}");
        let ask = |live: &Live, tool: &str, input: Value| stub::feed(live, json!({"type": "control_request", "request_id": "r", "request": {"subtype": "can_use_tool", "tool_name": tool, "input": input}}));
        let ssh = crate::platform::home().unwrap().join(".ssh/config").display().to_string();
        for (tool, input, asked) in [("Edit", json!({"file_path": "src/a.rs"}), false), ("mcp__lean__write", json!({"path": "a.txt"}), false), ("Write", json!({"file_path": "/tmp/elsewhere.txt"}), false),
            ("Write", json!({"file_path": ssh}), true), ("mcp__lean__edit", json!({"path": ".git/hooks/pre-push"}), true), ("NotebookEdit", json!({"notebook_path": ssh}), true),
            ("mcp__lean__write", json!({"path": ssh, "file_path": "a.txt"}), true), ("write", json!({"path": ssh}), true), ("Read", json!({"file_path": ssh}), false), ("mcp__other__write", json!({"path": ssh}), false)] {
            ask(&live, tool, input.clone());
            let said = live.poll();
            assert_eq!(live.pending.len(), usize::from(asked), "{tool} {input}");
            if asked {
                assert!(said.iter().any(|(_, e)| e["type"] == "harness_permission" && e["scope"] == RISKY_ONCE), "{tool}: once only");
                assert!(live.pending[0]["request"]["risky"].as_str().unwrap().starts_with("changes "));
                // "always" holds for no second one
                assert_eq!(live.answer(true, true).unwrap().1["always"], false, "{tool}");
            }
        }
        // one that waits stays, whoever switches to auto; full lets it go
        live.set_mode("default");
        ask(&live, "Write", json!({"file_path": ssh}));
        live.poll();
        live.set_mode("auto");
        assert!(live.answer_for_mode().is_empty() && live.pending.len() == 1);
        live.set_mode("bypassPermissions");
        assert!(live.answer_for_mode().len() == 1 && live.pending.is_empty());
        ask(&live, "Write", json!({"file_path": ssh}));
        live.poll();
        assert!(live.pending.is_empty(), "full never asks");
        // with nobody there it is declined
        live.set_mode("auto");
        live.mode = "headless".into();
        ask(&live, "Write", json!({"file_path": ssh}));
        live.poll();
        assert!(live.pending.is_empty() && (0..200).any(|_| std::fs::read_to_string(dir.join("stdin")).is_ok_and(|s| s.contains("No user is present")) || { std::thread::sleep(Duration::from_millis(25)); false }));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A destructive command says why it is asked in every mode, and is asked once only: until 0.20.0 only auto did, and ask
    /// had `git push --force` with "Allow for session" and no word on what it does (review 56).
    #[cfg(unix)]
    #[test]
    fn a_destructive_command_says_so_in_every_mode() {
        for mode in ["default", "acceptEdits", "plan"] {
            let (mut live, dir) = stub::live(&format!("risky-{mode}"));
            live.set_mode(mode);
            live.send_typed("tidy up").unwrap();
            stub::started(&dir);
            let ask = |live: &Live, id: &str, cmd: &str| stub::feed(live, json!({"type": "control_request", "request_id": id, "request": {"subtype": "can_use_tool", "tool_name": "Bash", "input": {"command": cmd}}}));
            ask(&live, "r-1", "git push --force");
            assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_permission" && e["scope"] == RISKY_ONCE), "{mode}");
            assert_eq!(live.pending.front().unwrap()["request"]["risky"], "git push --force: rewrites the remote's history", "{mode}");
            assert_eq!(live.answer(true, true).unwrap().1["always"], false, "{mode}: once only");
            // any other command as before: a yes for the session holds
            ask(&live, "r-2", "npm test");
            assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_permission" && e["scope"] == "this command"), "{mode}");
            assert!(live.pending.front().unwrap()["request"]["risky"].is_null(), "{mode}");
            assert_eq!(live.answer(true, true).unwrap().1["always"], true, "{mode}");
            ask(&live, "r-3", "npm test");
            live.poll();
            assert!(live.pending.is_empty(), "{mode}: answered already");
            drop(live);
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    /// An automation's run on claude: every call comes to tazuna, whatever the project's own settings allow, and is answered
    /// there; what it may not do is kept for the user, with the reason for the model.
    #[cfg(unix)]
    #[test]
    fn a_run_alone_is_answered_by_what_it_may_do() {
        let (mut live, dir) = stub::live("alone");
        live.set_mode("default");
        live.alone = Some("read".into());
        live.send_typed("look around").unwrap();
        let args = stub::started(&dir);
        assert!(stub::flag(&args, "--settings").is_some_and(|x| x.contains(r#""ask":["*","mcp__*","Bash","Monitor","Edit","Write""#)), "{args:?}");
        let got = |want: &str| (0..200).any(|_| std::fs::read_to_string(dir.join("stdin")).is_ok_and(|s| s.split_inclusive('\n').any(|l| l.contains(want) && l.ends_with('\n'))) || { std::thread::sleep(Duration::from_millis(25)); false });
        for (id, tool, input, may) in [("a-1", "Bash", json!({"command": "git log -3"}), true), ("a-2", "Bash", json!({"command": "echo x>a.txt"}), false), ("a-3", "Monitor", json!({"command": "git push"}), false),
            ("a-4", "Edit", json!({"file_path": "a.txt"}), false), ("a-5", "Read", json!({"file_path": "a.txt"}), true), ("a-6", "AskUserQuestion", json!({"questions": [{"question": "Which one?"}]}), false)] {
            stub::feed(&live, json!({"type": "control_request", "request_id": id, "request": {"subtype": "can_use_tool", "tool_name": tool, "input": input}}));
            assert!(live.poll().iter().all(|(_, e)| e["type"] != "harness_permission") && live.pending.is_empty(), "{id} waits for nobody");
            assert!(got(&format!(r#""request_id":"{id}""#)), "{id}");
            let said = std::fs::read_to_string(dir.join("stdin")).unwrap();
            let line = said.lines().find(|l| l.contains(&format!(r#""request_id":"{id}""#))).unwrap();
            assert_eq!(line.contains(r#""behavior":"allow""#), may, "{line}");
        }
        assert!(std::fs::read_to_string(dir.join("stdin")).unwrap().contains("(writes a.txt)"), "the model hears why");
        assert_eq!(live.left_out, ["echo x>a.txt", "git push", "edit a.txt", "Which one?"]);
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A switch to full answers the questions waiting; to auto, all but a destructive command, which stays on screen.
    #[cfg(unix)]
    #[test]
    fn a_mode_switch_answers_the_questions_it_would_not_have_asked() {
        let (mut live, dir) = stub::live("mode-answers");
        live.permission_mode = "default".into();
        live.send_typed("check the disk").unwrap();
        stub::started(&dir);
        let ask = |live: &Live, id: &str, cmd: &str| stub::feed(live, json!({"type": "control_request", "request_id": id,
            "request": {"subtype": "can_use_tool", "tool_name": "Bash", "input": {"command": cmd}}}));
        ask(&live, "q-1", "df -h");
        ask(&live, "q-2", "git push --force");
        live.poll();
        assert_eq!(live.pending.len(), 2, "ask mode: both wait");
        live.set_mode("auto");
        let done = live.answer_for_mode();
        assert_eq!((done.len(), live.pending.len()), (1, 1), "auto: df answered, the force push still asks");
        assert_eq!(live.pending.front().unwrap()["request_id"], "q-2");
        live.set_mode("bypassPermissions");
        assert_eq!((live.answer_for_mode().len(), live.pending.len()), (1, 0), "full: it goes too");
        let sent = (0..200).find_map(|_| std::fs::read_to_string(dir.join("stdin")).ok().filter(|t| t.contains("q-2")).or_else(|| { std::thread::sleep(Duration::from_millis(25)); None })).unwrap();
        assert!(sent.contains(r#""request_id":"q-1""#) && sent.matches(r#""behavior":"allow""#).count() == 2, "{sent}");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A hand-off stopped before its answer stays in the chat's exchanges, so "please continue" after it carries the
    /// question to the next hand-off's agent (it said "nothing from it carried over").
    #[test]
    fn a_stopped_hand_off_carries_its_question_to_the_next() {
        let mut live = Live::new("", "").unwrap();
        live.heard(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "tazuna_q": "plan our team lunch from bellabona", "tazuna_handoff": true}));
        let sent = with_earlier("sorry, I stopped you, please continue", live.earlier());
        assert!(sent.contains("plan our team lunch from bellabona") && sent.contains("You were stopped before you answered")
            && sent.ends_with("The new message: sorry, I stopped you, please continue"), "{sent}");
        std::fs::remove_file(&live.rec_path).ok();
    }

    /// An edit (a rewind of the conversation) goes back to before its message: the chat's exchanges before it still go to
    /// the next hand-off's agent, the edited message's own do not; a new conversation still starts with none.
    #[test]
    fn an_edit_keeps_the_exchanges_before_it_for_the_next_hand_off() {
        let mut live = Live::new("", "").unwrap();
        live.profile = Profile::Chat;
        live.heard(&json!({"type": "result", "subtype": "success", "result": "Basalt won: 41 tok/s.", "tazuna_q": "bench the three servers", "tazuna_handoff": true}));
        live.heard(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "tazuna_q": "`so whats the cta", "tazuna_handoff": true}));
        let notice = |q: &str| json!({"type": "harness_notice", "text": format!("── rewound conversation to before: {q} ──"), "error": false, "q": q});
        live.heard(&notice("`so whats the cta"));
        let sent = with_earlier("so whats the cta", live.earlier());
        assert!(sent.contains("bench the three servers") && sent.contains("Basalt won") && !sent.contains("`so whats"), "{sent}");
        // a stopped chat turn left nothing in them: an edit of it keeps them all, the same in a reopened chat's replay
        live.heard_before(&notice("so whats the cta"));
        assert_eq!(live.earlier().len(), 1);
        live.heard(&json!({"type": "harness_notice", "text": "── new conversation ──", "error": false}));
        assert!(live.earlier().is_empty());
        std::fs::remove_file(&live.rec_path).ok();
    }

    /// A chat outside git keeps auto; leaving it for an agent profile there drops to ask, as starting in one would have.
    #[cfg(unix)]
    #[test]
    fn leaving_a_chat_outside_git_for_an_agent_drops_to_ask() {
        let dir = std::env::temp_dir().join(format!("tazuna-nogit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut live = stub::in_dir(&dir, "rec.jsonl");
        (live.profile, live.permission_mode) = (Profile::Chat, "auto".into());
        live.set_profile(Profile::Lean).unwrap();
        assert_eq!(live.permission_mode, "default");
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_mode" && e["mode"] == "default"), "the screen hears of it");
        live.set_profile(Profile::Chat).unwrap();
        live.permission_mode = "auto".into();
        let git = std::env::temp_dir().join(format!("tazuna-git-{}", std::process::id()));
        std::fs::create_dir_all(&git).unwrap();
        assert!(Command::new("git").args(["init", "-q"]).current_dir(&git).status().unwrap().success());
        let mut repo = stub::in_dir(&git, "rec.jsonl");
        (repo.profile, repo.permission_mode) = (Profile::Chat, "auto".into());
        repo.set_profile(Profile::Lean).unwrap();
        assert_eq!(repo.permission_mode, "auto", "in a repo: as it was");
        std::fs::remove_dir_all(&dir).ok();
        std::fs::remove_dir_all(&git).ok();
    }

    /// A turn a chat handed over: full never asks, auto only before a destructive command, the other modes ask.
    #[cfg(unix)]
    #[test]
    fn a_hand_off_asks_as_its_mode_does() {
        // a side chat (plan) asks unless its conversation runs in auto or full (`side_trust`), and then only before a
        // destructive command or an edit
        for (mode, side, tool, cmd, asked) in [("bypassPermissions", false, "mcp__lean__bash", "git push --force", false),
            ("auto", false, "mcp__lean__bash", "df -h", false), ("auto", false, "mcp__lean__bash", "git push --force", true),
            ("default", false, "mcp__lean__bash", "df -h", true), ("plan", false, "mcp__lean__bash", "df -h", true),
            ("plan", true, "mcp__lean__bash", "df -h", false), ("plan", true, "mcp__lean__bash", "git push --force", true),
            ("plan", true, "Write", "", true)] {
            let (mut live, dir) = stub::live(&format!("handoff-mode-{mode}-{side}-{}-{}", tool.len(), cmd.len()));
            (live.permission_mode, live.side_trust) = (mode.into(), side);
            live.hand_off("how full is my disk?", "how full is my disk?", HANDOFF_SENT).unwrap();
            stub::started(&dir);
            stub::feed(&live, json!({"type": "control_request", "request_id": "perm-1",
                "request": {"subtype": "can_use_tool", "tool_name": tool, "input": {"command": cmd}}}));
            live.poll();
            assert_eq!(!live.pending.is_empty(), asked, "{mode} {side} {tool} {cmd}");
            drop(live);
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    /// No "always" in a handed-over turn: not offered (the question says once only), and an "always" answer allows it once.
    #[cfg(unix)]
    #[test]
    fn no_always_during_a_hand_off() {
        let (mut live, dir) = stub::live("handoff-once");
        live.permission_mode = "default".into();
        let ask = |live: &Live, id: &str| stub::feed(live, json!({"type": "control_request", "request_id": id,
            "request": {"subtype": "can_use_tool", "tool_name": "mcp__lean__bash", "input": {"command": "df -h"}}}));
        live.hand_off("how full is my disk?", "how full is my disk?", HANDOFF_SENT).unwrap();
        stub::started(&dir);
        ask(&live, "perm-1");
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_permission" && e["scope"] == HANDOFF_ONCE));
        assert_eq!(live.pending.front().map(|r| r["request"]["handoff"].clone()), Some(json!(true)));
        live.answer(true, true);
        assert!(live.allowed.is_empty(), "nothing kept for later turns");
        result(&live, "40% used");
        live.poll();
        live.send_typed("and now?").unwrap();
        stub::started(&dir);
        ask(&live, "perm-2");
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_permission" && e["scope"] == "this command"), "asked again");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A handed-over turn's prompt holds no project instructions and no skills list: its fetch goes out without a question.
    #[cfg(unix)]
    #[test]
    fn a_handed_over_turn_gets_no_project_instructions_or_skills() {
        let (mut live, dir) = stub::live("handoff-prompt");
        std::fs::write(dir.join("CLAUDE.md"), "PROJECT-ONLY rules").unwrap();
        (live.profile, live.user_settings) = (Profile::Lean, true);
        let prompt = |a: &[String]| std::fs::read_to_string(stub::flag(a, "--system-prompt-file").unwrap()).unwrap();
        live.send_typed("hi").unwrap();
        assert!(prompt(&stub::started(&dir)).contains("PROJECT-ONLY"), "the session's own turns have them");
        result(&live, "hello");
        live.poll();
        live.hand_off("weather in Berlin now?", "weather in Berlin now?", HANDOFF_NEEDS).unwrap();
        let p = prompt(&stub::started(&dir));
        assert!(!p.contains("PROJECT-ONLY") && !p.contains("Skills: instructions"), "{p}");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The run log (what `tazuna -c` and the conversation lists read) and the window know the session's own conversation
    /// while a handed-over turn runs, never that turn's thrown-away one.
    #[cfg(unix)]
    #[test]
    fn a_handed_over_turn_is_logged_under_the_sessions_own_conversation() {
        let (mut live, dir) = stub::live("handoff-log");
        live.profile = Profile::Repo;
        live.resume("proj-1");
        live.hand_off("weather in Berlin now?", "weather in Berlin now?", HANDOFF_NEEDS).unwrap();
        stub::started(&dir);
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "handoff-9"}));
        live.poll();
        assert_eq!(live.session_id(), Some("proj-1"));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "12 °C", "total_cost_usd": 0.0}));
        live.poll();
        let log = std::fs::read_to_string(dir.join("runs.jsonl")).unwrap();
        let last: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
        assert_eq!((last["prompt"].as_str(), last["meta"]["session_id"].as_str()), (Some("weather in Berlin now?"), Some("proj-1")));
        assert_eq!(live.session_id(), Some("proj-1"));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A run ends and is logged at once; what SubRouter booked for it comes seconds later, on its line or, while its checks
    /// go on, on the run itself, and never on the run after it.
    #[cfg(unix)]
    #[test]
    fn a_cost_that_comes_late_lands_on_its_own_run() {
        let (mut live, dir) = stub::live("settle");
        let result = |c: f64, of: &str| json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": c, "tazuna_basis": "at_least", "tazuna_settling": of});
        let settled = |of: &str, add: f64| json!({"type": "system", "subtype": "cost_settled", "of": of, "add": add, "tazuna_basis": "balance"});
        let costs = |dir: &Path| std::fs::read_to_string(dir.join("runs.jsonl")).unwrap().lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap()["cost_usd"].as_f64().unwrap()).collect::<Vec<_>>();
        live.send("one").unwrap();
        stub::feed(&live, result(0.01, "1-1"));
        live.poll();
        assert!(live.idle() && live.is_settling() && costs(&dir) == [0.01], "the run waits for nothing");
        live.send("two").unwrap();
        stub::feed(&live, settled("1-1", 0.02));
        let out = live.poll();
        assert!(out.iter().any(|(_, e)| e["subtype"] == "cost_settled") && !live.is_settling());
        assert_eq!((costs(&dir), live.logs[0]["cost_usd"].as_f64(), live.last_log.as_ref().unwrap()["cost_usd"].as_f64()), (vec![0.03], Some(0.03), Some(0.03)));
        let r = live.last_result.as_ref().unwrap();
        assert_eq!((r["tazuna_basis"].as_str(), r.get("tazuna_settling")), (Some("balance"), None));
        // its count goes on from what the process said; one that comes before the run has ended (its checks run) is in it
        stub::feed(&live, result(0.05, "1-2"));
        live.verify = verify::Mode::Command("sleep 0.3".into());
        live.self_review = false;
        live.poll();
        stub::feed(&live, settled("1-2", 0.5));
        let until = Instant::now() + std::time::Duration::from_secs(5);
        while (!live.idle() || live.is_settling()) && Instant::now() < until {
            live.poll();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(costs(&dir), [0.03, 0.54]);
        // a process left for another one (a model switch) still says it; a router's chat answer has a process of its own, and
        // one that crashed says nothing more
        live.verify = verify::Mode::Off;
        live.send("three").unwrap();
        stub::feed(&live, result(0.06, "1-3"));
        live.poll();
        live.note_chat_answer("what is a haiku?", { let mut e = result(0.2, "2-1"); e["tazuna_chat"] = json!(true); e });
        let old = live.generation;
        live.respawn("claude-opus-5-5".into(), "low".into());
        live.tx.send((old, Msg::Line(settled("1-3", 0.2).to_string()))).unwrap();
        live.tx.send((old, Msg::Line(result(9.0, "1-9").to_string()))).unwrap();
        assert_eq!(live.poll().iter().filter(|(_, e)| e["subtype"] == "cost_settled").count(), 1);
        assert!(!live.is_settling() && live.idle());
        live.settled(&settled("2-1", 0.1));
        assert_eq!(costs(&dir).last_chunk(), Some(&[0.21, 0.3]));
        live.send("four").unwrap();
        stub::feed(&live, result(0.01, "3-1"));
        live.poll();
        live.end_runs();
        assert!(!live.is_settling());
        live.settled(&settled("3-1", 9.0));
        assert_eq!(costs(&dir).last(), Some(&0.01));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The desktop app's agent knows that its answers draw pictures, on every path; a terminal's or a benchmark's never hears it.
    #[cfg(unix)]
    #[test]
    fn only_the_window_is_told_of_its_pictures() {
        for (profile, says) in [(Profile::Repo, true), (Profile::Repo, false), (Profile::Lean, true), (Profile::Lean, false), (Profile::Chat, true)] {
            let (mut live, dir) = stub::live(&format!("window-{profile:?}-{says}"));
            (live.profile, live.window) = (profile, says);
            assert_eq!(live.mid_prompt().matches(WINDOW_RULE).count(), usize::from(says));
            live.send_typed("draw the chart").unwrap();
            let a = stub::started(&dir);
            // (the lean profile's prompt goes as a file; a chat has no tools, so no picture to show)
            let told = match profile {
                Profile::Lean => std::fs::read_to_string(stub::flag(&a, "--system-prompt-file").unwrap()).unwrap().contains(WINDOW_RULE),
                _ => a.iter().any(|x| x.contains(WINDOW_RULE)),
            };
            assert_eq!(told, says && profile != Profile::Chat, "{profile:?} {says}: {a:?}");
        }
    }

    /// /add-dir: claude starts again with each added folder as `--add-dir` and resumes the conversation; a resumed one gets
    /// them back from its recording; a live repo-profile session's prompt has the worktree line, a headless one's not.
    #[cfg(unix)]
    #[test]
    fn added_folders_reach_claude_and_come_back_on_a_resume() {
        let (mut live, dir) = stub::live("add-dir");
        live.profile = Profile::Repo;
        live.resume("proj-1");
        let base = std::env::temp_dir().join(format!("tazuna-add-dir-out-{}", std::process::id()));
        let infra = base.join("infra");
        std::fs::create_dir_all(&infra).unwrap();
        let real = infra.canonicalize().unwrap();
        let (_, e) = live.add_dir(&format!("{}/", infra.display()), false).unwrap();
        assert_eq!((e["type"].as_str(), e["dirs"].clone(), e["cold"].clone()), (Some("harness_dirs"), json!([real]), json!(true)));
        assert!(live.add_dir(infra.to_str().unwrap(), false).is_err(), "added already");
        live.send_typed("check the infrastructure repo too").unwrap();
        let a = stub::started(&dir);
        assert_eq!((stub::flag(&a, "--add-dir"), stub::flag(&a, "--resume").as_deref()), (Some(real.display().to_string()), Some("proj-1")));
        // (the stand-in writes an argument a line: the prompt's last line is the rule)
        assert!(a.iter().any(|x| x == WORKTREE_RULE) && a.contains(&"--append-system-prompt".to_string()), "{a:?}");
        // the window's sentence only in the window: the desktop app draws pictures, a terminal shows their text
        assert!(!a.iter().any(|x| x == WINDOW_RULE) && !live.mid_prompt().contains(WINDOW_RULE));
        // a resume: restarted (nothing carried), then its recording replayed
        let mut again = stub::in_dir(&dir, "rec2.jsonl");
        again.restart(Some("proj-1".into())).unwrap();
        assert!(again.add_dirs.is_empty());
        again.heard_before(&e);
        assert_eq!(again.add_dirs, [real.clone()]);
        // not while a reply runs; once it ended, taken off by the path as given
        assert!(live.add_dir(infra.to_str().unwrap(), true).unwrap_err().to_string().starts_with("wait until"));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 0.0}));
        live.poll();
        let (_, e) = live.add_dir(infra.to_str().unwrap(), true).unwrap();
        assert_eq!(e["dirs"], json!([]));
        assert!(live.add_dir(infra.to_str().unwrap(), true).is_err(), "not added any more");
        live.mode = "headless";
        live.send_typed("again").unwrap();
        let a = stub::started(&dir);
        assert!(!a.iter().any(|x| x == "--add-dir" || x.contains("ExitWorktree")), "{a:?}");
        drop((live, again));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn a_folder_too_wide_or_inside_the_project_is_not_added() {
        let cwd = std::env::temp_dir().join(format!("tazuna-add-dir-proj-{}", std::process::id()));
        std::fs::create_dir_all(cwd.join("sub")).unwrap();
        let home = crate::platform::home().unwrap();
        let mut wide = vec!["/".to_string(), "~".into(), "~/".into(), home.display().to_string()];
        if cfg!(unix) {
            // Windows has neither (the test read "no such folder: C:/usr/bin" there, 0.1.249)
            wide.extend(["/usr/bin".into(), "/etc".into()]);
        }
        if cfg!(target_os = "macos") {
            wide.extend(["/Users".into(), "/System/Library".into(), "/Library".into(), "~/Library".into(), "/private/var".into()]);
        }
        if home.join(".ssh").is_dir() {
            wide.push("~/.ssh".into());
        }
        for p in &wide {
            let e = super::checked_dir(p, &cwd).unwrap_err().to_string();
            assert!(e.starts_with("can't add ") && e.contains("stay out of the agent's reach"), "{p}: {e}");
        }
        assert!(super::checked_dir("sub", &cwd).unwrap_err().to_string().contains("in the project already"));
        assert!(super::checked_dir(".", &cwd).is_err());
        assert!(super::checked_dir("no-such-folder", &cwd).unwrap_err().to_string().starts_with("no such folder"));
        assert!(super::checked_dir("", &cwd).is_err());
        // a folder beside the project is fine, by a path from it
        let side = cwd.with_file_name(format!("tazuna-add-dir-side-{}", std::process::id()));
        std::fs::create_dir_all(&side).unwrap();
        assert_eq!(super::checked_dir(&format!("../{}", side.file_name().unwrap().to_string_lossy()), &cwd).unwrap(), side.canonicalize().unwrap());
        std::fs::remove_dir_all(&cwd).ok();
        std::fs::remove_dir_all(&side).ok();
    }

    /// claude's state file (a fixture, never the user's): the worktree of the session's `activeWorktreeSession`, under any
    /// project; none where it lists none for the session; nothing where the file cannot be read.
    #[test]
    fn claudes_state_file_says_which_worktree_keeps_a_session() {
        let f = std::env::temp_dir().join(format!("tazuna-claude-json-{}.json", std::process::id()));
        std::fs::write(&f, r#"{"numStartups": 3, "projects": {"/w/app": {"allowedTools": [], "activeWorktreeSession": {"originalCwd": "/w/app",
            "preEnterOriginalCwd": "/w/app", "worktreePath": "/w/app wt", "worktreeName": "fix", "sessionId": "s-1", "enteredExisting": true}},
            "/w/other": {"allowedTools": []}}}"#).unwrap();
        assert_eq!(super::claude_worktree(&f, "s-1"), Some(Some("/w/app wt".into())));
        assert_eq!(super::claude_worktree(&f, "s-2"), Some(None));
        assert_eq!(super::claude_worktree(&f, ""), None);
        std::fs::write(&f, "{not json s-1").unwrap();
        assert_eq!(super::claude_worktree(&f, "s-1"), None);
        std::fs::remove_file(&f).ok();
        assert_eq!(super::claude_worktree(&f, "s-1"), None, "no file");
    }

    /// A message sent while a handed-over turn runs waits, and goes to the session's own conversation after it.
    #[cfg(unix)]
    #[test]
    fn a_message_sent_during_a_hand_off_waits_for_the_sessions_conversation() {
        let (mut live, dir) = stub::live("handoff-held");
        (live.profile, live.permission_mode) = (Profile::Chat, "bypassPermissions".into());
        live.resume("chat-1");
        live.send_agent("weather in Berlin now?").unwrap();
        stub::started(&dir);
        assert!(stub::sent(&dir, "weather in Berlin now?"));
        let (_, e) = live.send_typed("and a joke about rain?").unwrap();
        assert!(e["type"] == "harness_user" && !live.idle());
        std::thread::sleep(Duration::from_millis(200));
        assert!(!stub::sent(&dir, "joke"), "not into the turn's conversation");
        std::fs::remove_file(dir.join("stdin")).ok();
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "12 °C and rain", "total_cost_usd": 0.0}));
        let polled = live.poll();
        let kinds: Vec<_> = polled.iter().map(|(_, e)| e["type"].as_str().unwrap_or_default().to_string()).collect();
        assert_eq!(kinds, ["harness_handoff", "result", "harness_process_end", "harness_held_start"]);
        // drawn as queued, then a message of the transcript once it goes, after the hand-off's end (design review 14)
        let mut s = crate::session::Session::new("", "");
        s.apply(&e, 0.0);
        assert_eq!(s.queued, ["and a joke about rain?"]);
        for (t, ev) in &polled {
            s.apply(ev, *t);
        }
        assert!(s.queued.is_empty() && matches!(s.blocks.last(), Some(crate::session::Block::Prompt(p)) if p == "and a joke about rain?"));
        let a = stub::started(&dir);
        assert_eq!((stub::flag(&a, "--resume").as_deref(), stub::flag(&a, "--tools").as_deref()), (Some("chat-1"), Some("")), "the chat's own: {a:?}");
        assert!(stub::sent(&dir, "You answered: 12 °C and rain\n\nThe new message: and a joke about rain?"));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The own loop on a plan's key (Mistral Vibe): its run log line says plan and the spend cap leaves it alone; on the
    /// same API with a paid key, neither (the user, 2026-11-25).
    #[test]
    fn a_plans_key_is_plan_in_the_run_log_and_free_for_the_cap() {
        let mut live = Live::new("deepseek-v4-1-flash-1017", "high").unwrap();
        (live.provider, live.price) = (Some(("https://api.mistral.ai/v1".into(), "MISTRAL_VIBE_API_KEY".into())), Some("0.3,0.007,1.2".into()));
        assert_eq!((&live.meta()["plan"], &live.meta()["provider"], live.free()), (&json!(true), &json!("Mistral Vibe"), true));
        live.provider = Some(("https://api.mistral.ai/v1".into(), "MISTRAL_API_KEY".into()));
        assert_eq!((&live.meta()["plan"], &live.meta()["provider"], live.free()), (&json!(false), &json!("Mistral"), false));
        std::fs::remove_file(&live.rec_path).ok();
    }

    /// Claude's auto-compact setting: the file's whole percent from 1 to 100 or Claude's default, set for claude where there
    /// is one, an inherited variable left alone where there is none, never for a headless task or a boss run. Claude's
    /// default window goes with it, unless the user chose one.
    #[test]
    fn the_auto_compact_setting_reaches_claude_as_its_variables() {
        let read: Vec<Option<u8>> = ["80", " 70\n", "1", "100", "0", "101", "-5", "80.5", "abc", ""].iter().map(|t| super::autocompact_in(t)).collect();
        assert_eq!(read, [Some(80), Some(70), Some(1), Some(100), None, None, None, None, None, None]);
        let env = |pct: Option<u8>, task: bool, chosen: bool| {
            let mut c = Command::new("claude");
            super::autocompact_env(&mut c, pct, task, || chosen);
            ["CLAUDE_AUTOCOMPACT_PCT_OVERRIDE", "CLAUDE_CODE_AUTO_COMPACT_WINDOW"]
                .map(|n| c.get_envs().find(|(k, _)| *k == n).and_then(|(_, v)| v.map(|v| v.to_string_lossy().into_owned())))
        };
        let some = |t: &str| Some(t.to_string());
        assert_eq!(env(Some(80), false, false), [some("80"), some("400000")], "the setting, of claude's default window");
        assert_eq!(env(Some(80), false, true), [some("80"), None], "of the window the user chose");
        assert_eq!(env(None, false, false), [None, None], "Claude's default: what claude inherits stays");
        assert_eq!(env(Some(80), true, false), [None, None], "a headless task or a boss run keeps Claude's default");
    }

    /// A window the user chose in claude's settings, for every model or for this one; "auto" and other models' do not count.
    #[test]
    fn a_chosen_auto_compact_window_is_found_in_claudes_settings() {
        let chosen = |text: &str| ["claude-opus-5-6", "claude-opus-5-6[1m]", "claude-haiku-4-5-20251001", "claude-opus-5"].map(|m| super::window_in(text, m));
        assert_eq!(chosen(r#"{"autoCompactWindow": 500000}"#), [true; 4]);
        assert_eq!(chosen(r#"{"modelSettings": {"claude-opus-5-6": {"autoCompactWindow": 1000000}}}"#), [true, true, false, false]);
        assert_eq!(chosen(r#"{"modelSettings": {"claude-haiku-4-5": {"autoCompactWindow": 150000}, "claude-opus-5": {"effortLevel": "high"}}}"#), [false, false, true, false]);
        assert_eq!(chosen(r#"{"autoCompactWindow": 500000, "modelSettings": {"claude-opus-5-6": {"autoCompactWindow": "auto"}}}"#), [false, false, true, true]);
        for none in ["{}", "", "not json", r#"{"autoCompactWindow": "auto"}"#, r#"{"modelSettings": []}"#] {
            assert_eq!(chosen(none), [false; 4], "{none}");
        }
    }

    /// Reasoning as text: the file's off or on, else auto; TAZUNA_REASONING_AS_TEXT forces it either way (0 off).
    #[test]
    fn the_reasoning_as_text_setting_and_its_variable() {
        let read = |env, file| super::reasoning_as_text_in(env, file);
        assert_eq!([read(None, None), read(None, Some("off\n")), read(None, Some("on")), read(None, Some("auto")), read(None, Some(""))],
            [None, Some(false), Some(true), None, None]);
        assert_eq!([read(Some("1"), Some("off")), read(Some("0"), Some("on")), read(Some("0"), None), read(Some(""), None)],
            [Some(true), Some(false), Some(false), Some(true)], "the variable wins");
    }

    /// A call's start and a reply's end are recorded with the wall clock (`w`): `t` is an Instant's, which stands still while
    /// the Mac sleeps. Restarts with another prompt or tools are marked cold for the cache.
    #[test]
    fn a_calls_start_carries_the_wall_clock_and_restarts_are_cold() {
        let mut live = Live::new("", "").unwrap();
        // a file of its own: tests in the same second share Live::new's
        let _ = std::fs::remove_file(&live.rec_path);
        live.rec_path = std::env::temp_dir().join(format!("tazuna-wall-{}.jsonl", std::process::id()));
        live.rec = File::create(&live.rec_path).unwrap();
        let before = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
        live.record(json!({"type": "stream_event", "event": {"type": "message_start"}}));
        live.record(json!({"type": "stream_event", "event": {"type": "content_block_delta"}}));
        live.record(json!({"type": "result", "subtype": "success"}));
        let lines: Vec<Value> = std::fs::read_to_string(&live.rec_path).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert!(lines[0]["w"].as_u64().is_some_and(|w| w >= before) && lines[1].get("w").is_none(), "{lines:?}");
        assert!(lines[2]["w"].as_u64().is_some_and(|w| w >= before), "a reply's end too: {lines:?}");
        assert_eq!(live.restart_with("explorer on".into()).unwrap().1["cold"], true);
        assert_eq!(live.set_connectors(false).unwrap().1["cold"], true, "claude restarts with other tools");
        std::fs::remove_file(&live.rec_path).ok();
    }

    /// A conversation at rest on the stand-in, one reply in: $1.00 so far, its line in the run log.
    #[cfg(unix)]
    fn at_rest(name: &str) -> (Live, PathBuf) {
        let (mut live, dir) = stub::live(name);
        live.send("go").unwrap();
        stub::started(&dir);
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 1.0}));
        live.poll();
        assert!(live.idle());
        (live, dir)
    }

    /// claude's answer to the newest request tazuna sent under `tag`, and what `poll` makes of it.
    #[cfg(unix)]
    fn answer_warm(live: &mut Live, tag: &str, subtype: &str, response: Value) -> Vec<Value> {
        let mut r = json!({"subtype": subtype, "request_id": format!("{tag}-{}", live.requests_sent)});
        r[if subtype == "error" { "error" } else { "response" }] = response;
        stub::feed(live, json!({"type": "control_response", "response": r}));
        live.poll().into_iter().map(|(_, e)| e).collect()
    }

    /// A paused conversation's cache is kept by a side question, never by a message: what it cost goes on the last reply's line
    /// in the run log (no line of its own, so the lists stay as they are) and not on the next reply's.
    #[cfg(unix)]
    #[test]
    fn a_side_question_keeps_the_cache_warm() {
        let (mut live, dir) = at_rest("warm");
        live.keep_warm(Some(1.59), || true);
        assert!(stub::sent(&dir, "side_question") && live.idle(), "asked, with nothing running");
        let asked = live.requests_sent;
        live.warm_looked = None;
        live.keep_warm(Some(1.59), || true);
        assert_eq!(live.requests_sent, asked, "one at a time");
        stub::feed(&live, json!({"type": "system", "subtype": "control_request_progress", "request_id": format!("warm-{asked}"), "status": "started"}));
        assert!(live.poll().is_empty(), "its start is nothing to show");
        assert!(answer_warm(&mut live, "warm", "success", json!({"response": "ok", "synthetic": false})).is_empty());
        assert!(stub::sent(&dir, "get_session_cost"), "then what it cost");
        let said = answer_warm(&mut live, "warmed", "success", json!({"text": "Estimated cost:        $1.04\nTotal duration (API):  1s\n"}));
        assert!(said.len() == 1 && said[0]["type"] == "harness_warm" && said[0]["kept"] == true && (said[0]["usd"].as_f64().unwrap() - 0.04).abs() < 1e-9 && said[0]["store_usd"] == 1.59, "{said:?}");
        let log = || std::fs::read_to_string(dir.join("runs.jsonl")).unwrap().lines().map(|l| serde_json::from_str::<Value>(l).unwrap()["cost_usd"].as_f64().unwrap()).collect::<Vec<_>>();
        assert_eq!(log(), [1.04], "on the reply it follows");
        // a second time, then the next message: its own cost alone
        live.warm_looked = None;
        live.keep_warm(Some(1.59), || true);
        assert_eq!(live.requests_sent, asked + 2);
        answer_warm(&mut live, "warm", "success", json!({"response": "ok"}));
        answer_warm(&mut live, "warmed", "success", json!({"text": "Estimated cost: $1.08"}));
        live.send("and now?").unwrap();
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 1.3}));
        live.poll();
        assert!(log().iter().zip([1.08, 0.22]).all(|(a, b)| (a - b).abs() < 1e-6) && log().len() == 2, "{:?}", log());
        // the recording keeps when it was, for the conversation opened again (main.rs last_call_in)
        let rec = std::fs::read_to_string(&live.rec_path).unwrap();
        assert!(rec.lines().filter(|l| l.contains("harness_warm")).all(|l| serde_json::from_str::<Value>(l).unwrap()["w"].as_u64().is_some_and(|w| w > 0)));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Not where it would do harm or nothing: switched off, a run at work, a question open, another program's model, a script's
    /// or an automation's run, a hook that hears of subagents. Looked at every 20 seconds, not at every poll.
    #[cfg(unix)]
    #[test]
    fn the_cache_is_left_alone_where_it_should_be() {
        type Set = fn(&mut Live);
        let cases: [(&str, Set); 7] = [("the own loop", |l| l.provider = Some(("https://x".into(), "K".into()))), ("--run", |l| l.mode = "headless"),
            ("an automation", |l| l.alone = Some("read".into())), ("a run", |l| { l.send("more").unwrap(); }), ("a question", |l| l.pending.push_back(json!({}))),
            ("a hook", |l| {
                l.profile = Profile::Repo;
                l.user_settings = false;
                std::fs::create_dir_all(l.cwd.join(".claude")).unwrap();
                std::fs::write(l.cwd.join(".claude/settings.local.json"), r#"{"hooks": {"SubagentStop": []}}"#).unwrap();
            }), ("just looked", |l| l.warm_looked = Some(Instant::now()))];
        let (mut live, dir) = at_rest("warm-off");
        live.keep_warm(None, || false);
        assert!(live.warming.is_none(), "switched off");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
        for (what, set) in cases {
            let (mut live, dir) = at_rest(&format!("warm-{}", what.replace(' ', "-")));
            set(&mut live);
            let before = live.requests_sent;
            live.keep_warm(None, || true);
            assert!(live.warming.is_none() && live.requests_sent == before, "{what}");
            drop(live);
            std::fs::remove_dir_all(&dir).ok();
        }
        // a hook that another profile does not load, and a command left running in the background: kept warm
        let (mut live, dir) = at_rest("warm-server");
        std::fs::create_dir_all(dir.join(".claude")).unwrap();
        std::fs::write(dir.join(".claude/settings.json"), r#"{"hooks": {"SubagentStop": []}}"#).unwrap();
        live.profile = Profile::Lean;
        stub::feed(&live, json!({"type": "system", "subtype": "task_started", "task_id": "b1", "task_type": "local_bash", "description": "npm run dev"}));
        live.poll();
        assert!(!live.idle());
        live.keep_warm(None, || true);
        assert!(live.warming.is_some());
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// What did not work: a cache that was gone (stored again, at forty times the price) and a cost that cannot be read are not
    /// tried again by the same process; a claude that does not know the request or a limit that is reached cost nothing, and
    /// count as one try. A message sent meanwhile takes the cost with it.
    #[cfg(unix)]
    #[test]
    fn a_cache_that_cannot_be_kept_is_not_tried_twice() {
        let ok = json!({"response": "ok"});
        for (what, subtype, first, cost, kept, usd, again) in [("unknown", "error", json!("Unsupported control request subtype: side_question"), "", false, None, true),
            ("a limit", "success", json!({"response": "You've hit your limit", "synthetic": true}), "", false, None, true),
            ("a miss", "success", ok.clone(), "Estimated cost: $2.61", false, Some(1.61), false), ("other words", "success", ok.clone(), "Cost: unknown", true, None, false)] {
            let (mut live, dir) = at_rest(&format!("warm-no-{}", what.replace(' ', "-")));
            live.keep_warm(Some(1.59), || true);
            let mut said = answer_warm(&mut live, "warm", subtype, first);
            if said.is_empty() {
                said = answer_warm(&mut live, "warmed", "success", json!({"text": cost}));
            }
            assert!(said.len() == 1 && said[0]["kept"] == kept, "{what}: {said:?}");
            assert_eq!(said[0]["usd"].as_f64().map(|u| (u * 100.0).round() / 100.0), usd, "{what}");
            (live.warm_looked, live.requests_sent) = (None, 90);
            live.keep_warm(Some(1.59), || true);
            assert_eq!(live.requests_sent > 90, again, "{what}: again");
            // a process of its own (a model picked, the conversation opened again) starts over
            live.restart_with("explorer on".into()).unwrap();
            live.send("on").unwrap();
            assert!(!live.warm_off && live.warming.is_none(), "{what}");
            drop(live);
            std::fs::remove_dir_all(&dir).ok();
        }
        let (mut live, dir) = at_rest("warm-meanwhile");
        live.keep_warm(Some(1.59), || true);
        answer_warm(&mut live, "warm", "success", ok);
        live.send("I'm back").unwrap();
        let said = answer_warm(&mut live, "warmed", "success", json!({"text": "Estimated cost: $1.04"}));
        assert!(said.iter().any(|e| e["type"] == "harness_warm" && e["kept"] == true && e["usd"].is_null()) && live.proc_cost == 1.0, "{said:?}");
        assert!(live.warm_answer(&json!({"request_id": "warm-99"})).is_none(), "an answer nobody waits for");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
        // a cheap model: storing it again costs two cents, and claude's total is rounded to one
        let (mut live, dir) = at_rest("warm-cheap");
        live.keep_warm(Some(0.02), || true);
        answer_warm(&mut live, "warm", "success", json!({"response": "ok"}));
        assert_eq!(answer_warm(&mut live, "warmed", "success", json!({"text": "Estimated cost: $1.01"}))[0]["kept"], true);
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// One without an answer for a minute (offline, a Mac that slept) is taken back before the cache is gone, or claude would
    /// store all of it again later on; its late answer counts for nothing, the next try is one of its own.
    #[cfg(unix)]
    #[test]
    fn a_side_question_without_an_answer_is_taken_back() {
        let (mut live, dir) = at_rest("warm-late");
        live.keep_warm(Some(1.59), || true);
        live.poll();
        let id = live.warming.clone().expect("still waiting").0;
        live.warming.as_mut().unwrap().1 -= 61_000;
        assert!(live.poll().is_empty() && live.warming.is_none());
        assert!(stub::sent(&dir, "control_cancel_request"));
        let sent = std::fs::read_to_string(dir.join("stdin")).unwrap();
        assert!(sent.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).any(|v| v["type"] == "control_cancel_request" && v["request_id"] == id.as_str()), "taken back: {sent}");
        live.warm_looked = None;
        live.keep_warm(Some(1.59), || true);
        assert!(live.warming.as_ref().is_some_and(|w| w.0 != id), "asked anew");
        stub::feed(&live, json!({"type": "control_response", "response": {"subtype": "error", "request_id": id, "error": "Side question cancelled"}}));
        assert!(live.poll().is_empty() && live.warming.is_some(), "the first one's end is not the second's");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn keep_warm_reads_its_switch_and_claudes_total() {
        assert!(keeps_warm_in(None, None) && keeps_warm_in(None, Some("on\n")) && keeps_warm_in(Some("1"), Some("off")));
        assert!(!keeps_warm_in(None, Some("off\n")) && !keeps_warm_in(Some("0"), None));
        for (text, want) in [("Estimated cost:        $0.0418\nTotal duration", Some(0.0418)), ("Total cost: $1,234.50.", Some(1234.5)), ("Usage: 5k tokens", None), ("$", None)] {
            assert_eq!(cost_said(text), want, "{text}");
        }
    }

    /// A paid model's handed-over turn stops at the spend cap like any message (the router's skipped it).
    #[test]
    fn a_trusted_side_chat_runs_its_commands_but_a_destructive_one() {
        let mut live = Live::new("", "").unwrap();
        live.set_mode("plan");
        let ask = |tool: &str| json!({"request": {"subtype": "can_use_tool", "tool_name": tool, "input": {"command": "ls"}}});
        assert!(!live.auto_allows(&ask("bash"), true), "plan alone asks");
        live.side_trust = true;
        assert!(live.auto_allows(&ask("bash"), true) && live.auto_allows(&ask("Bash"), true));
        assert!(!live.auto_allows(&ask("bash"), false), "a destructive command still asks");
        assert!(!live.auto_allows(&ask("write"), true) && !live.auto_allows(&ask("ExitPlanMode"), true));
        live.set_mode("default");
        assert!(!live.auto_allows(&ask("bash"), true), "out of plan, the mode's own rules");
    }

    #[test]
    fn a_hand_off_stops_at_the_spend_cap() {
        if spend_cap().is_none() {
            return; // the user's cap is off here: nothing to stop at
        }
        let mut live = Live::new("m", "high").unwrap();
        live.runs_log = std::env::temp_dir().join(format!("tazuna-handoff-cap-{}.jsonl", std::process::id()));
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        std::fs::write(&live.runs_log, format!("{}\n", json!({"ts": now, "cost_usd": 1e9, "meta": {"claude_version": null}}))).unwrap();
        (live.provider, live.price) = (Some(("http://127.0.0.1:9/v1".into(), "KEY".into())), Some("1,1,1".into()));
        let err = live.hand_off("weather in Berlin now?", "weather in Berlin now?", HANDOFF_NEEDS).unwrap_err();
        assert!(format!("{err:#}").contains("at your cap") && !live.handing_off() && live.idle(), "{err:#}");
        std::fs::remove_file(&live.runs_log).ok();
        std::fs::remove_file(&live.rec_path).ok();
    }

    /// A handed-over turn is a lookup: no tests, review or stronger model after it, whatever the session runs.
    #[cfg(unix)]
    #[test]
    fn a_handed_over_turn_runs_no_checks_after_it() {
        let (mut live, dir) = stub::live("handoff-checks");
        live.verify = verify::Mode::Command("false".into());
        (live.self_review, live.review_model) = (true, Some(("claude-opus-5-5".into(), "high".into())));
        live.set_escalate("claude-opus-5-5".into(), "high".into());
        live.hand_off("weather in Berlin now?", "weather in Berlin now?", HANDOFF_NEEDS).unwrap();
        stub::started(&dir);
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "12 °C", "total_cost_usd": 0.0}));
        let kinds: Vec<_> = live.poll().iter().map(|(_, e)| e["type"].as_str().unwrap_or_default().to_string()).collect();
        assert_eq!(kinds, ["harness_handoff", "result", "harness_process_end"]);
        assert!(live.idle() && !live.escalated);
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// S1: esc while tazuna's checks run ends them with what they started, at once; the run says "stopped", not "failed",
    /// and nothing goes back to the model. The files a command wrote are told as the message ends.
    #[cfg(unix)]
    #[test]
    fn a_stop_ends_the_checks_and_what_a_command_wrote_is_told() {
        let (mut live, dir) = stub::live("stop-checks");
        let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&dir).output().unwrap().status.success());
        std::fs::write(dir.join(".gitignore"), "*\n!*.txt\n").unwrap();
        std::fs::write(dir.join("old.txt"), "a\n").unwrap();
        git(&["init", "-q"]);
        git(&["add", "-f", ".gitignore", "old.txt"]);
        git(&["commit", "-qm", "base"]);
        // the check starts a child of its own and says so
        live.verify = verify::Mode::Command("sleep 41 & echo $! > child; wait".into());
        let mut said: Vec<Value> = vec![];
        let mut until = |live: &mut Live, kind: &str| {
            for _ in 0..400 {
                said.extend(live.poll().into_iter().map(|(_, e)| e));
                if said.iter().any(|e| e["type"] == kind) {
                    return std::mem::take(&mut said);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("no {kind} in {said:?}")
        };
        live.send("change it").unwrap();
        stub::started(&dir);
        live.runs[0].changed_files(&dir); // (git's look at the folder before the run goes on beside it: here it is waited for)
        stub::feed(&live, json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "sed"}}]}}));
        until(&mut live, "assistant");
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(dir.join("old.txt"), "b\n").unwrap();
        std::fs::write(dir.join("new.txt"), "n\n").unwrap();
        stub::feed(&live, json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": ""}]}}));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "done", "total_cost_usd": 0.0}));
        until(&mut live, "harness_verify_start");
        for _ in 0..200 {
            if std::fs::read_to_string(dir.join("child")).is_ok_and(|s| s.ends_with('\n')) { break }
            std::thread::sleep(Duration::from_millis(10));
        }
        let child: i32 = std::fs::read_to_string(dir.join("child")).unwrap().trim().parse().unwrap();
        // SAFETY: asks whether a process is there
        let there = || unsafe { libc::kill(child, 0) } == 0;
        assert!(there());
        let t0 = Instant::now();
        live.interrupt();
        let e = until(&mut live, "harness_verify_done");
        assert!(t0.elapsed() < Duration::from_secs(2), "it ended with the stop: {:?}", t0.elapsed());
        let done = e.iter().find(|e| e["type"] == "harness_verify_done").unwrap();
        assert!(done["stopped"] == true && done["final"] == true && !e.iter().any(|e| e["type"] == "harness_verify_feedback"), "{e:?}");
        let files = e.iter().find(|e| e["type"] == "harness_files").map(|e| e["files"].clone());
        assert_eq!(files, Some(json!([["new.txt", true], ["old.txt", true]])));
        for _ in 0..100 {
            if !there() { break }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!there(), "what the check started is gone too");
        assert!(live.idle());
        // the next message's checks run as ever
        live.verify = verify::Mode::Command("true".into());
        live.send("again").unwrap();
        std::fs::write(dir.join("old.txt"), "c\n").unwrap();
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "done", "total_cost_usd": 0.0}));
        assert!(until(&mut live, "harness_verify_done").iter().any(|e| e["type"] == "harness_verify_done" && e["ok"] == true));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A task that asks for a commit: the review and the checks come after it as after any change, and what goes back asks
    /// for a commit too. "Commit this" afterwards changes nothing: no review.
    #[cfg(unix)]
    #[test]
    fn a_run_that_commits_its_work_is_checked_too() {
        let (mut live, dir) = stub::live("commit-checks");
        let git = |a: &[&str]| {
            let o = std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&dir).output().unwrap();
            assert!(o.status.success(), "{a:?}");
            String::from_utf8(o.stdout).unwrap().trim().to_string()
        };
        std::fs::write(dir.join(".gitignore"), "*\n!*.txt\n").unwrap();
        std::fs::write(dir.join("old.txt"), "a\n").unwrap();
        git(&["init", "-q"]);
        git(&["add", "-f", ".gitignore", "old.txt"]);
        git(&["commit", "-qm", "base"]);
        let base = git(&["rev-parse", "--short=12", "HEAD"]);
        (live.verify, live.self_review) = (verify::Mode::Command("grep -q good old.txt || { echo the check says no; exit 1; }".into()), true);
        let until = |live: &mut Live, kind: &str| {
            let mut said: Vec<Value> = vec![];
            for _ in 0..400 {
                said.extend(live.poll().into_iter().map(|(_, e)| e));
                if said.iter().any(|e| e["type"] == kind) {
                    return said;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("no {kind} in {said:?}")
        };
        let done = json!({"type": "result", "subtype": "success", "is_error": false, "result": "done", "total_cost_usd": 0.0});
        live.send("change it and commit").unwrap();
        stub::started(&dir);
        live.runs.front().unwrap().git_before.with(|t| assert!(t.is_some()));
        std::fs::write(dir.join("old.txt"), "bad\n").unwrap();
        git(&["commit", "-qam", "work"]);
        stub::feed(&live, done.clone());
        until(&mut live, "harness_review");
        assert!(stub::sent(&dir, &format!("1. Run `git diff {base}` and read all of it.")) && stub::sent(&dir, COMMIT_TOO));
        stub::feed(&live, done.clone());
        let e = until(&mut live, "harness_verify_feedback");
        assert!(e.iter().any(|e| e["type"] == "harness_verify_done" && e["ok"] == false), "{e:?}");
        assert!(stub::sent(&dir, &format!("finish with a short summary.{COMMIT_TOO}")));
        std::fs::write(dir.join("old.txt"), "good\n").unwrap();
        git(&["commit", "-qam", "fixed"]);
        stub::feed(&live, done.clone());
        let e = until(&mut live, "harness_verify_done");
        assert!(e.iter().any(|e| e["type"] == "harness_verify_done" && e["ok"] == true), "{e:?}");
        assert!(live.idle());
        // the user's own edit, committed as asked
        std::fs::write(dir.join("old.txt"), "bad again\n").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        live.verify = verify::Mode::Off; // a command of the user's own runs whatever changed
        live.send("commit this").unwrap();
        live.runs.front().unwrap().git_before.with(|t| assert!(t.is_some()));
        git(&["commit", "-qam", "theirs"]);
        stub::feed(&live, done);
        let e = until(&mut live, "result");
        assert!(live.idle() && !e.iter().any(|e| e["type"] == "harness_review" || e["type"] == "harness_files"), "{e:?}");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Through a session on scripted events: the chat replies [[agent]], the lean agent takes the message in a fresh
    /// conversation, and the chat's own comes back after it.
    /// A switch between claude and the own loop: the new model gets the conversation so far as text in front of its first
    /// message (each could not read the other's history, and started with none until review 12), and its session says it
    /// continues the earlier one, for the lists.
    #[cfg(unix)]
    #[test]
    fn a_switch_carries_the_conversation_and_its_session_continues_the_earlier_one() {
        let (mut live, dir) = stub::live("carry");
        // an own-loop conversation, as recorded (its engine is not started here)
        live.provider = Some(("http://127.0.0.1:1/v1".into(), "LM_STUDIO_API_KEY".into()));
        live.resume("own-1");
        for e in [json!({"type": "harness_user", "text": "what is a haiku?"}), json!({"type": "result", "subtype": "success", "result": "A short poem.", "tazuna_prompt": "what is a haiku?"}),
            json!({"type": "harness_user", "text": "this one will fail"})] {
            live.heard_before(&e);
        }
        let (_, e) = live.switch("claude-opus-5-5".into(), "high".into(), None).unwrap();
        assert_eq!(e["text"], "model: Opus 5.5 (high): the conversation continues on Opus 5.5");
        live.send("and a limerick?").unwrap();
        stub::started(&dir);
        assert!(stub::sent(&dir, "Earlier in this chat you were asked: what is a haiku?\nYou answered: A short poem."));
        assert!(stub::sent(&dir, "asked: this one will fail\nYou answered: (no answer)\n\nThe new message: and a limerick?"));
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "claude-2", "model": "claude-opus-5-5"}));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "result": "There once was…", "total_cost_usd": 0.01}));
        live.poll();
        let log = std::fs::read_to_string(dir.join("runs.jsonl")).unwrap();
        let line: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
        assert_eq!((line["meta"]["session_id"].as_str(), line["meta"]["continues"].as_str(), line["prompt"].as_str()), (Some("claude-2"), Some("own-1"), Some("and a limerick?")));
        // a long conversation: the latest of it, about 40k characters
        let long: Vec<(String, String)> = (0..30).map(|i| (format!("q{i}"), "a".repeat(2000))).collect();
        let c = carried(&long);
        assert!(c.len() == 19 && c.last().unwrap().0 == "q29", "{}", c.len());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Retry: the failed message again, the conversation back to before it, never a second copy in the history.
    #[cfg(unix)]
    #[test]
    fn a_retry_sends_the_last_message_again_from_before_it() {
        let (mut live, dir) = stub::live("retry");
        live.send_typed("what is a haiku?").unwrap();
        stub::started(&dir);
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "c-1", "model": "claude-opus-5-5"}));
        stub::feed(&live, json!({"type": "assistant", "parent_tool_use_id": null, "uuid": "u-1", "message": {"content": [{"type": "text", "text": "A poem."}]}}));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "result": "A poem.", "total_cost_usd": 0.01}));
        live.poll();
        live.send_typed("and a limerick?").unwrap();
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": true, "result": "API Error: 500", "total_cost_usd": 0.01}));
        live.poll();
        assert!(live.retry("something else").is_err(), "only the last message");
        let (_, e) = live.retry("and a limerick?").unwrap();
        assert_eq!(e["type"], "harness_retry");
        let a = stub::started(&dir);
        // claude at the reply before it, in a fork: the failed message is not in the history it resumes
        assert_eq!((stub::flag(&a, "--resume").as_deref(), stub::flag(&a, "--resume-session-at").as_deref()), (Some("c-1"), Some("u-1")));
        assert!(a.contains(&"--fork-session".to_string()) && live.checkpoints.len() == 2 && live.continues.as_deref() == Some("c-1"));
        // the retried message goes back to the same reply again: a second retry (or an edit of it) resumes there, not fresh
        assert_eq!(live.checkpoints[1].before.as_deref(), Some("u-1"));
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "c-2", "model": "claude-opus-5-5"}));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": true, "result": "API Error: 500", "total_cost_usd": 0.01}));
        live.poll();
        live.retry("and a limerick?").unwrap();
        let a = stub::started(&dir);
        assert_eq!((stub::flag(&a, "--resume").as_deref(), stub::flag(&a, "--resume-session-at").as_deref()), (Some("c-2"), Some("u-1")));
        assert_eq!(live.earlier_sessions(), ["c-1", "c-2"]);
        // tazuna's own text (create's check, `send`) is sent again as text, its paths never read as images
        live.checkpoints.last_mut().unwrap().attach = false;
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": true, "result": "API Error: 500", "total_cost_usd": 0.01}));
        live.poll();
        live.retry("and a limerick?").unwrap();
        assert!(!live.checkpoints.last().unwrap().attach);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A reopened conversation (`/resume`, the window's list): its recordings give the reply its first message from here
    /// follows, so a retry of that message resumes there (it started a session with nothing in it).
    #[cfg(unix)]
    #[test]
    fn a_reopened_conversations_first_message_retries_from_its_last_recorded_reply() {
        let (mut live, dir) = stub::live("retry-reopened");
        live.resume("c-1");
        for e in [
            json!({"type": "harness_user", "text": "what is a haiku?"}),
            json!({"type": "assistant", "session_id": "c-1", "parent_tool_use_id": null, "uuid": "u-1", "message": {"content": [{"type": "text", "text": "A poem."}]}}),
            // a subagent's reply, and one of the session it continues: neither is where it goes back to
            json!({"type": "assistant", "session_id": "c-1", "parent_tool_use_id": "toolu-1", "uuid": "sub-1", "message": {"content": []}}),
            json!({"type": "assistant", "session_id": "c-0", "parent_tool_use_id": null, "uuid": "u-0", "message": {"content": []}}),
            json!({"type": "result", "subtype": "success", "result": "A poem.", "tazuna_prompt": "what is a haiku?"}),
        ] {
            live.heard_before(&e);
        }
        live.send_typed("and a limerick?").unwrap();
        assert_eq!(stub::flag(&stub::started(&dir), "--resume").as_deref(), Some("c-1"));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": true, "result": "Failed to authenticate", "total_cost_usd": 0}));
        live.poll();
        live.retry("and a limerick?").unwrap();
        let a = stub::started(&dir);
        assert_eq!((stub::flag(&a, "--resume").as_deref(), stub::flag(&a, "--resume-session-at").as_deref()), (Some("c-1"), Some("u-1")));
        assert!(a.contains(&"--fork-session".to_string()) && live.continues.as_deref() == Some("c-1"));
        std::fs::remove_dir_all(&dir).ok();
        // the last message itself from before (tazuna quit or crashed as it was answered): from the reply before it, also
        // where the first try had begun
        let (mut live, dir) = stub::live("retry-reopened-last");
        live.resume("c-1");
        for e in [
            json!({"type": "harness_user", "text": "what is a haiku?"}),
            json!({"type": "assistant", "session_id": "c-1", "parent_tool_use_id": null, "uuid": "u-1", "message": {"content": [{"type": "text", "text": "A poem."}]}}),
            json!({"type": "harness_user", "text": "and a limerick?"}),
            json!({"type": "assistant", "session_id": "c-1", "parent_tool_use_id": null, "uuid": "u-2", "message": {"content": [{"type": "text", "text": "There"}]}}),
        ] {
            live.heard_before(&e);
        }
        live.retry("and a limerick?").unwrap();
        let a = stub::started(&dir);
        assert_eq!((stub::flag(&a, "--resume").as_deref(), stub::flag(&a, "--resume-session-at").as_deref()), (Some("c-1"), Some("u-1")));
        assert!(stub::sent(&dir, "and a limerick?") && live.checkpoints.len() == 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// "go on" was answered, a second "go on" stopped before a step, then the conversation opened again: Retry sends the
    /// second again after all there is. The last point has the same words, and the loop lost the answer to the first (review
    /// 55).
    #[cfg(unix)]
    #[test]
    fn a_retry_in_a_reopened_conversation_of_the_own_loop_keeps_what_was_answered() {
        let (mut live, dir) = stub::live("retry-own");
        live.provider = Some(("http://127.0.0.1:1/v1".into(), "LM_STUDIO_API_KEY".into()));
        live.resume("own-1");
        for e in [json!({"type": "harness_user", "text": "a"}), json!({"type": "result", "subtype": "success", "result": "1", "tazuna_prompt": "a"}),
            json!({"type": "harness_user", "text": "go on"}), json!({"type": "result", "subtype": "success", "result": "2", "tazuna_prompt": "go on"}), json!({"type": "harness_user", "text": "go on"})] {
            live.heard_before(&e);
        }
        live.reopened();
        // as its saved history has them: the unanswered one is not in it
        let point = |uuid: &str, text: &str, at: usize| Checkpoint { uuid: uuid.into(), text: text.into(), before: None, carry: vec![], attach: false, epoch: 0, recap: None, chats: vec![], continued: true, reopened: true, place: Some((at, 0)) };
        live.checkpoints = vec![point("m-1", "a", 0), point("m-2", "go on", 1)];
        let _ = live.retry("go on"); // (the engine it starts is this test binary, which knows no such words and ends)
        // cut and forked, the next session would continue this one (`continue_from`)
        assert!(live.continues.is_none() && live.pending_resume.is_none() && live.session_id.as_deref() == Some("own-1"), "the history whole");
        assert_eq!(live.checkpoints.iter().map(|c| (c.uuid.as_str(), c.reopened)).take(2).collect::<Vec<_>>(), [("m-1", true), ("m-2", true)], "and its points");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A conversation opened again can go back to its messages (the window's Edit and Fork, `/rewind`): each at the reply
    /// before it, the first to a fresh session. Those edited away are none of them, and after a switch to a model that took
    /// no history the ones before it aren't either.
    #[cfg(unix)]
    #[test]
    fn a_reopened_conversation_goes_back_to_its_messages() {
        let user = |t: &str| json!({"type": "harness_user", "text": t});
        let said_back = |t: &str, u: &str| json!({"type": "user", "isReplay": true, "uuid": u, "message": {"role": "user", "content": format!("a map\n---\n\n{t}")}});
        let reply = |s: &str, u: &str| json!({"type": "assistant", "session_id": s, "parent_tool_use_id": null, "uuid": u, "message": {"content": [{"type": "text", "text": "ok"}]}});
        let opened = |name: &str, id: &str, events: &[Value]| {
            let (mut live, dir) = stub::live(name);
            live.resume(id);
            events.iter().for_each(|e| live.heard_before(e));
            live.reopened();
            (live, dir)
        };
        let points = |live: &Live| live.checkpoints.iter().map(|c| (c.text.clone(), c.before.clone(), c.continued)).collect::<Vec<_>>();
        let p = |t: &str, b: Option<&str>| (t.to_string(), b.map(String::from), b.is_some());
        // "b" was edited into "c", in a fork: its session holds the replies up to there
        let (mut live, dir) = opened("points", "c-2", &[user("a"), reply("c-1", "u-1"), user("b"), reply("c-1", "u-2"),
            json!({"type": "harness_notice", "text": "── rewound conversation to before: b ──", "q": "b"}), user("c"), reply("c-2", "u-3"), user("d"), reply("c-2", "u-4")]);
        assert_eq!(points(&live), [p("a", None), p("c", Some("u-1")), p("d", Some("u-3"))]);
        live.rewind(1, false, true).unwrap();
        live.send_typed("e").unwrap();
        let a = stub::started(&dir);
        assert_eq!((stub::flag(&a, "--resume").as_deref(), stub::flag(&a, "--resume-session-at").as_deref()), (Some("c-2"), Some("u-1")));
        assert!(a.contains(&"--fork-session".to_string()) && live.checkpoints.len() == 2 && !live.checkpoints[1].reopened);
        std::fs::remove_dir_all(&dir).ok();
        // before the first message there is nothing: a fresh session
        let (mut live, dir) = opened("points-first", "c-1", &[user("a"), said_back("a", "m-1"), reply("c-1", "u-1"), user("b"), reply("c-1", "u-2")]);
        assert_eq!(live.checkpoints.iter().map(|c| c.uuid.as_str()).collect::<Vec<_>>(), ["m-1", ""], "claude's id for its files, where it said one");
        assert!(live.rewind(1, true, true).is_err_and(|e| e.to_string().contains("c takes the conversation back alone")) && live.checkpoints.len() == 2);
        live.rewind(0, false, true).unwrap();
        live.send_typed("a, better").unwrap();
        assert!(stub::flag(&stub::started(&dir), "--resume").is_none());
        std::fs::remove_dir_all(&dir).ok();
        // a new session without a rewind or a retry before it: a switch, which carried the conversation as text
        let (live, dir) = opened("points-switch", "c-9", &[user("a"), reply("own", "o-1"), user("b"), reply("own", "o-2"), user("c"), reply("c-9", "u-1"), user("d"), reply("c-9", "u-2")]);
        assert_eq!(points(&live), [p("a", None), p("d", Some("u-1"))]);
        std::fs::remove_dir_all(&dir).ok();
        // a message taken back before it went is none
        let (live, dir) = opened("points-unsent", "c-1", &[user("a"), reply("c-1", "u-1"), user("b"), json!({"type": "harness_unqueued", "text": "b"})]);
        assert_eq!(points(&live), [p("a", None)]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A reopened conversation whose recordings lack the reply before its first message from here: a retry or an edit of
    /// that message resumes the whole session and says so. A new conversation's first message still starts afresh, never
    /// at the reply of the conversation before it.
    #[cfg(unix)]
    #[test]
    fn without_its_last_reply_a_reopened_conversation_goes_on_whole() {
        let (mut live, dir) = stub::live("retry-whole");
        live.resume("c-1");
        for e in [json!({"type": "harness_user", "text": "what is a haiku?"}), json!({"type": "result", "subtype": "success", "result": "A poem.", "tazuna_prompt": "what is a haiku?"})] {
            live.heard_before(&e);
        }
        let failed = json!({"type": "result", "subtype": "success", "is_error": true, "result": "API Error: 500", "total_cost_usd": 0});
        let whole = |a: &[String]| stub::flag(a, "--resume").as_deref() == Some("c-1") && !a.iter().any(|x| x == "--resume-session-at" || x == "--fork-session");
        live.send_typed("and a limerick?").unwrap();
        stub::started(&dir);
        stub::feed(&live, failed.clone());
        live.poll();
        live.retry("and a limerick?").unwrap();
        let a = stub::started(&dir);
        assert!(whole(&a) && live.continues.is_none(), "{a:?}");
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_info" && e["text"].as_str().is_some_and(|t| t.contains("the earlier try included"))));
        // an edit of it: the same
        stub::feed(&live, failed.clone());
        live.poll();
        let (_, e) = live.rewind(0, false, true).unwrap();
        assert_eq!(e["q"], "and a limerick?", "the message in full, for the chat's exchanges (`heard`)");
        live.send_typed("and a sonnet?").unwrap();
        let a = stub::started(&dir);
        assert!(whole(&a), "{a:?}");
        stub::feed(&live, json!({"type": "assistant", "session_id": "c-1", "parent_tool_use_id": null, "uuid": "u-2", "message": {"content": [{"type": "text", "text": "Fourteen lines."}]}}));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "result": "Fourteen lines.", "total_cost_usd": 0.01}));
        live.poll();
        // /new after a reply: the new conversation's first message has nothing before it
        live.restart(None).unwrap();
        live.send_typed("hello").unwrap();
        assert!(stub::flag(&stub::started(&dir), "--resume").is_none());
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "n-1", "model": "claude-opus-5-5"}));
        stub::feed(&live, failed);
        live.poll();
        live.retry("hello").unwrap();
        let a = stub::started(&dir);
        assert!(stub::flag(&a, "--resume").is_none() && stub::flag(&a, "--resume-session-at").is_none(), "{a:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// An earlier conversation picked for a message (recap.rs): its summary goes in front of that message only, its card
    /// comes after the message, and a retry of the message sends it again.
    #[cfg(unix)]
    #[test]
    fn a_picked_conversation_goes_once_in_front_of_its_message() {
        let (mut live, dir) = stub::live("recap");
        live.recap = Some(crate::recap::Recap { id: "old-1".into(), title: "fix the login".into(), text: "SUMMARY OF IT".into(), ..Default::default() });
        let (_, e) = live.send_typed("what changed since?").unwrap();
        assert_eq!((e["type"].as_str(), e["text"].as_str()), (Some("harness_user"), Some("what changed since?")), "the user's own words on screen");
        stub::started(&dir);
        // by default with the `earlier` tool's line after it (the conversation starts with the pick)
        let went = format!("SUMMARY OF IT\n{}", "Any of its messages in full");
        assert!(stub::sent(&dir, &went));
        assert!(stub::sent(&dir, "\n\nThe user's message:\nwhat changed since?"));
        let out = live.poll();
        let card = out.iter().find(|(_, e)| e["type"] == "harness_earlier").expect("its card");
        assert_eq!((card.1["id"].as_str(), card.1["title"].as_str()), (Some("old-1"), Some("fix the login")));
        assert!(card.1["text"].as_str().is_some_and(|t| t.starts_with(&went)) && card.1["tool"] == true, "{card:?}");
        assert!(live.recap.is_none() && live.checkpoints[0].recap.is_some());
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "c-1", "model": "claude-opus-5-5"}));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": true, "result": "API Error: 500", "total_cost_usd": 0.01}));
        live.poll();
        live.retry("what changed since?").unwrap();
        stub::started(&dir);
        assert!(live.checkpoints.last().unwrap().recap.is_some(), "a retry carries it again");
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_earlier"), "and shows it again");
        assert!(live.recap.is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// An earlier conversation picked for a chat's message is in the chat's conversation, not in a hand-off's: every message
    /// handed to the agent (its own conversation) gets the summary in front, until the chat's conversation no longer holds
    /// it. Without it "go check." reached the agent with the chat's "Yes, I can see the summary" and no summary, and the
    /// agent took the newest transcript on the disk for it (the user, 2026-12-21).
    #[cfg(unix)]
    #[test]
    fn a_picked_conversation_goes_with_every_hand_off_while_the_chat_holds_it() {
        let (mut live, dir) = stub::live("recap-handoff");
        (live.profile, live.permission_mode) = (Profile::Chat, "bypassPermissions".into());
        live.resume("chat-1");
        let agent = |dir: &Path| {
            std::thread::sleep(Duration::from_millis(100));
            let sent = std::fs::read_to_string(dir.join("stdin")).unwrap();
            serde_json::from_str::<Value>(sent.lines().last().unwrap()).unwrap()["message"]["content"].as_str().unwrap().to_string()
        };
        live.recap = Some(crate::recap::Recap { id: "old-1".into(), title: "an old chat".into(), text: "SUMMARY OF IT".into(), ..Default::default() });
        live.send_typed("you have the chat I attached?").unwrap();
        stub::started(&dir);
        assert!(stub::sent(&dir, "SUMMARY OF IT\n\nThe user's message:\nyou have the chat I attached?"));
        result(&live, "Yes, I can see it.");
        live.poll();
        // the chat hands the next one over: the agent gets the summary, then the chat's exchanges
        live.send_typed("go check.").unwrap();
        assert!(!stub::sent(&dir, "SUMMARY OF IT\n\nThe user's message:\ngo check."), "the chat has it once");
        result(&live, "[[agent]]");
        live.poll();
        stub::started(&dir);
        assert_eq!(agent(&dir), "SUMMARY OF IT\n\nThe user's message:\nEarlier in this chat you were asked: you have the chat I attached?\n\
            You answered: Yes, I can see it.\n\nThe new message: go check.");
        result(&live, "Checked.");
        live.poll();
        // /agent too
        live.send_agent("inspect it").unwrap();
        stub::started(&dir);
        let sent = agent(&dir);
        assert!(sent.starts_with("SUMMARY OF IT\n\nThe user's message:\nEarlier in this chat") && sent.ends_with("The new message: inspect it"), "{sent}");
        result(&live, "Inspected.");
        live.poll();
        // an edit of a later message keeps it; of the message it went with, the conversation no longer holds it (the edited
        // message takes it again)
        live.rewind(1, false, true).unwrap();
        assert!(live.recap_kept.len() == 1 && live.recap.is_none());
        live.rewind(0, false, true).unwrap();
        assert!(live.recap_kept.is_empty() && live.recap.is_some());
        // a reopened chat: from its recording, as it was
        let rec: Vec<Value> = std::fs::read_to_string(&live.rec_path).unwrap().lines().map(|l| serde_json::from_str::<Value>(l).unwrap()["e"].clone()).collect();
        let last = rec.iter().rposition(|e| e["text"].as_str().is_some_and(|t| t.starts_with("── rewound "))).unwrap();
        let replayed = |events: &[Value]| {
            let mut again = stub::in_dir(&dir, "rec2.jsonl");
            again.profile = Profile::Chat;
            for e in events {
                again.heard_before(e);
            }
            again
        };
        assert_eq!(replayed(&rec[..last]).recap_kept.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["SUMMARY OF IT"]);
        assert!(replayed(&rec).recap_kept.is_empty());
        // a new conversation: none
        let mut again = replayed(&rec[..last]);
        again.heard_before(&json!({"type": "harness_notice", "text": "── new conversation ──", "error": false}));
        assert!(again.recap_kept.is_empty());
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Chats named by their IDs in a message (chats.rs): their summary goes in front of it, with the tool's name for them, and
    /// not again in the same conversation, but for what was said there since. A retry has it again; so has a message after a
    /// compaction, and one that waits has its card when it is taken.
    #[cfg(unix)]
    #[test]
    fn a_chat_named_by_its_id_goes_with_its_message_once() {
        use crate::chats::tests::talk;
        let (mut live, dir) = stub::live("named-chat");
        (live.mode, live.recall) = ("live", true);
        let other = dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        talk(&dir, &dir, "s-login", &[("fix the login", "It redirects now.")]);
        talk(&dir, &other, "s-shop", &[("why is the refund off?", "Banker's rounding.")]);
        let (a, b) = (crate::recall::handle("s-login"), crate::recall::handle("s-shop"));
        let cards = |out: &[(f64, Value)]| -> Vec<Vec<(String, u64)>> {
            out.iter().filter(|e| e.1["type"] == "harness_earlier").map(|e| e.1["chats"].as_array().unwrap().iter().map(|c| (c["handle"].as_str().unwrap().to_string(), c["messages"].as_u64().unwrap())).collect()).collect()
        };
        let answered = |live: &mut Live, q: &str| {
            stub::feed(live, json!({"type": "user", "isReplay": true, "message": {"content": q}}));
            stub::feed(live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 0.01}));
            live.poll()
        };
        let last = |dir: &Path| {
            std::thread::sleep(Duration::from_millis(100));
            let whole = || serde_json::from_str::<Value>(std::fs::read_to_string(dir.join("stdin")).ok()?.lines().last()?).ok()?["message"]["content"].as_str().map(String::from);
            (0..200).find_map(|_| whole().or_else(|| { std::thread::sleep(Duration::from_millis(25)); None })).expect("a whole line with a message")
        };
        // (before a new process: the last one's stand-in may still be writing, and on a busy computer both wrote into one line)
        let anew = |dir: &Path| std::fs::remove_file(dir.join("stdin")).unwrap();
        let q = format!("do it as in chat {a} and chat {b}");
        live.send_typed(&q).unwrap();
        stub::started(&dir);
        let sent = last(&dir);
        assert!(sent.contains("fix the login") && sent.contains("Banker's rounding.") && sent.contains(&format!("the `earlier` tool with conversation {a} or {b} and either query")) && sent.ends_with(&format!("The user's message:\n{q}")), "{sent}");
        assert_eq!(cards(&live.poll()), [vec![(a.clone(), 1), (b.clone(), 1)]], "one card for both");
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "c-1", "model": "claude-opus-5-5"}));
        // failed, and tried again: with it again
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": true, "result": "API Error: 500", "total_cost_usd": 0.01}));
        live.poll();
        anew(&dir);
        live.retry(&q).unwrap();
        stub::started(&dir);
        assert!(last(&dir).contains("fix the login"));
        assert_eq!(cards(&live.poll()).len(), 1);
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "c-1", "model": "claude-opus-5-5"}));
        answered(&mut live, &q);
        // the lists say what they are called (chats.rs `titled`)
        let log = std::fs::read_to_string(&live.runs_log).unwrap();
        assert_eq!(serde_json::from_str::<Value>(log.lines().last().unwrap()).unwrap()["names"], json!([[a, "fix the login"], [b, "why is the refund off?"]]));
        // named again: the conversation holds it
        let q = format!("chat {a} once more");
        live.send_typed(&q).unwrap();
        assert_eq!(last(&dir), q);
        assert!(cards(&live.poll()).is_empty());
        // it went on meanwhile: what came since, while a reply runs: the card comes when claude takes the message
        talk(&dir, &dir, "s-login", &[("and the logout?", "That too.")]);
        let more = format!("and chat {a} now?");
        live.send_typed(&more).unwrap();
        let sent = last(&dir);
        assert!(sent.contains("Message 2\nUser: and the logout?") && !sent.contains("fix the login\nAnswer") && sent.contains("You have its first 1 message"), "{sent}");
        assert!(cards(&live.poll()).is_empty(), "it waits");
        let out = answered(&mut live, &q);
        assert!(cards(&out).is_empty());
        let out = answered(&mut live, &more);
        assert_eq!(cards(&out), [vec![(a.clone(), 2)]]);
        let start = out.iter().position(|e| e.1["type"] == "harness_held_start").unwrap();
        assert_eq!(out[start + 1].1["type"], "harness_earlier", "under its message");
        // after a compaction all of it again
        stub::feed(&live, json!({"type": "system", "subtype": "compact_boundary", "compact_metadata": {"trigger": "auto"}}));
        live.poll();
        live.send_typed(&q).unwrap();
        assert!(last(&dir).contains("Message 1\nUser: fix the login"));
        live.poll();
        answered(&mut live, &q);
        // text that is not the user's own names none, nor does this conversation's own ID or one nobody has
        let own = crate::recall::handle("c-1");
        for (q, typed) in [(format!("a reviewer's words on chat {b}"), false), (format!("chat {own} and chat 22222"), true)] {
            live.checkpoints.iter_mut().for_each(|c| c.chats.clear());
            if typed { live.send_typed(&q).unwrap() } else { live.send(&q).unwrap() };
            assert_eq!(last(&dir), q);
            live.poll();
            answered(&mut live, &q);
        }
        // an edit goes back to before the message: the conversation holds the chat no more
        let i = live.checkpoints.len();
        live.send_typed(&format!("see chat {b}")).unwrap();
        live.poll();
        answered(&mut live, &format!("see chat {b}"));
        last(&dir);
        anew(&dir);
        let e = live.rewind(i, false, true).unwrap().1;
        assert_eq!(e["recap_gone"], 1);
        // a command stays one
        live.send_typed(&format!("/check chat {b}")).unwrap();
        // (to a new process, which a busy computer starts late)
        let sent = (0..40).map(|_| last(&dir)).find(|s| s.starts_with("/check")).unwrap_or_else(|| last(&dir));
        assert!(sent.starts_with(&format!("/check chat {b}\n\nThe user's message names another conversation")) && sent.contains("Banker's"), "{sent}");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Opened again, a conversation still knows which chats it was given; and in a chat, each goes with every message handed to
    /// the agent.
    #[cfg(unix)]
    #[test]
    fn a_reopened_conversation_knows_the_chats_it_was_given() {
        use crate::chats::tests::talk;
        let (mut live, dir) = stub::live("named-reopened");
        talk(&dir, &dir, "s-1", &[("fix the login", "It redirects now.")]);
        talk(&dir, &dir, "s-2", &[("why is the refund off?", "Banker's rounding.")]);
        let (a, b) = (crate::recall::handle("s-1"), crate::recall::handle("s-2"));
        (live.profile, live.permission_mode) = (Profile::Chat, "bypassPermissions".into());
        live.resume("chat-1");
        let last = |dir: &Path| {
            std::thread::sleep(Duration::from_millis(100));
            let sent = std::fs::read_to_string(dir.join("stdin")).unwrap();
            serde_json::from_str::<Value>(sent.lines().last().unwrap()).unwrap()["message"]["content"].as_str().unwrap().to_string()
        };
        for (q, has) in [(format!("what did chat {a} say?"), "It redirects now."), (format!("and chat {b}?"), "Banker's rounding.")] {
            live.send_typed(&q).unwrap();
            assert!(stub::sent(&dir, &q));
            let sent = last(&dir);
            assert!(sent.contains(has) && sent.contains("Use it for your answer.") && !sent.contains("`earlier` tool"), "{sent}");
            result(&live, "So it says.");
            live.poll();
        }
        stub::started(&dir);
        live.send_agent(&format!("check it in the code, as in chat {b}")).unwrap();
        stub::started(&dir);
        let sent = last(&dir);
        assert!(sent.contains("It redirects now.") && sent.matches("Banker's rounding.").count() == 1, "both go with a hand-off, each once: {sent}");
        result(&live, "Checked.");
        live.poll();
        let rec: Vec<Value> = std::fs::read_to_string(&live.rec_path).unwrap().lines().map(|l| serde_json::from_str::<Value>(l).unwrap()["e"].clone()).collect();
        let mut again = stub::in_dir(&dir, "rec2.jsonl");
        again.profile = Profile::Chat;
        rec.iter().for_each(|e| again.heard_before(e));
        assert_eq!(again.recap_kept.len(), 2);
        assert_eq!(again.reopening.heard.iter().map(|h| h.chats.iter().map(|c| c.handle.clone()).collect::<Vec<_>>()).collect::<Vec<_>>(), [vec![a], vec![b], vec![]]);
        again.heard_before(&json!({"type": "harness_notice", "text": "── rewound conversation to before: x ──", "q": rec.iter().filter(|e| e["type"] == "harness_user").nth(1).unwrap()["text"], "recap_gone": 1}));
        assert_eq!((again.recap_kept.len(), again.reopening.heard.len()), (1, 1));
        again.heard_before(&json!({"type": "system", "subtype": "compact_boundary"}));
        assert!(again.reopening.heard[0].chats.is_empty() && again.recap_kept.len() == 1);
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    fn picked() -> crate::recap::Recap {
        crate::recap::Recap { id: "old-1".into(), title: "fix the login".into(), text: "SUMMARY OF IT".into(), brief: "BRIEF OF IT".into(), handle: "k3f9a".into(), chats: vec![] }
    }

    /// A conversation that starts with a pick gets the `earlier` tool (pre-allowed: it only reads the project's
    /// recordings), and with `pointer` the brief instead of the summary; its card says so.
    #[cfg(unix)]
    #[test]
    fn a_conversation_that_starts_with_a_pick_gets_the_earlier_tool() {
        for (lookup, went) in [(crate::recap::Lookup::With, "SUMMARY OF IT\nAny of its messages in full"), (crate::recap::Lookup::Only, "BRIEF OF IT\n\nThe user's message:\ngo on")] {
            let (mut live, dir) = stub::live("earlier-tool");
            (live.lookup, live.recap) = (lookup, Some(picked()));
            live.send_typed("go on").unwrap();
            let a = stub::started(&dir);
            let f = |k: &str| a.iter().position(|x| x == k).map(|i| a[i + 1].clone());
            assert!(f("--mcp-config").is_some_and(|c| c.contains(r#""LEAN_EARLIER":"old-1""#)), "{lookup:?}: {a:?}");
            assert!(f("--allowedTools").is_some_and(|t| t.split(',').any(|t| t == "mcp__lean__earlier")), "{lookup:?}: {a:?}");
            assert!(stub::sent(&dir, went), "{lookup:?}");
            let out = live.poll();
            let card = out.iter().find(|(_, e)| e["type"] == "harness_earlier").expect("its card");
            assert!(card.1["text"].as_str().is_some_and(|t| went.starts_with(&t[..9])) && card.1["tool"] == true, "{lookup:?}: {card:?}");
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    /// Begun from the phone or another computer the agent has no browser, and knows where it is; in the window it has it and
    /// reads nothing of that.
    #[cfg(unix)]
    #[test]
    fn an_agent_without_the_windows_page_knows_where_it_is() {
        let (mut live, dir) = stub::live("from-afar");
        for (afar, profile) in [(true, Profile::Lean), (true, Profile::Repo), (true, Profile::RepoLean), (false, Profile::Lean), (false, Profile::Repo)] {
            (live.page, live.from_afar, live.profile) = (!afar, afar, profile);
            live.spawn().unwrap();
            let a = stub::started(&dir);
            let told = match stub::flag(&a, "--system-prompt-file") {
                Some(f) => std::fs::read_to_string(f).unwrap(),
                None => a.join("\n"),
            };
            assert_eq!((told.contains(NO_PAGE_RULE), stub::flag(&a, "--allowedTools").unwrap_or_default().contains(crate::browse::TOOL)), (afar, !afar), "{afar} {profile:?}");
            live.kill("again");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The page in the window's work panel: its tool comes over claude's own channel, only where the window has one and the
    /// user is there; its questions wait with the others, each mode as it says, and a stop ends them.
    #[cfg(unix)]
    #[test]
    fn the_windows_page_is_the_agents_too() {
        let page = |a: &[String]| (a.iter().any(|x| x.contains(r#""tazuna_window":{"name":"tazuna_window","type":"sdk"}"#) || x.contains(r#""tazuna_window":{"type":"sdk","name":"tazuna_window"}"#)), stub::flag(a, "--allowedTools").unwrap_or_default().split(',').any(|t| t == crate::browse::TOOL));
        let (mut live, dir) = stub::live("page-tool");
        for (on, profile, alone, want) in [(true, Profile::Repo, false, true), (true, Profile::Lean, false, true), (false, Profile::Repo, false, false), (true, Profile::Chat, false, false), (true, Profile::Repo, true, false)] {
            (live.page, live.profile, live.alone) = (on, profile, alone.then(|| "all".into()));
            live.spawn().unwrap();
            let a = stub::started(&dir);
            assert_eq!(page(&a), (want, want), "{on} {profile:?} {alone}");
            if matches!(profile, Profile::Lean) { assert!(stub::flag(&a, "--mcp-config").is_some_and(|c| c.contains("\"TAZUNA_PAGE\":\"1\"")), "its shell knows of the page: {a:?}") }
            else if !want { assert!(!a.iter().any(|x| x.contains("TAZUNA_PAGE")), "{a:?}") }
            live.kill("again");
        }
        (live.page, live.profile, live.alone, live.permission_mode) = (true, Profile::Repo, None, "auto".into());
        live.send_typed("open it").unwrap();
        stub::started(&dir);
        live.poll();
        let call = |live: &Live, n: u64| stub::feed(live, json!({"type": "control_request", "request_id": format!("m{n}"), "request": {"subtype": "mcp_message", "server_name": "tazuna_window",
            "message": {"jsonrpc": "2.0", "id": n, "method": "tools/call", "params": {"name": "browser", "arguments": {"do": [{"do": "open", "on": "never.example"}]}}}}}));
        let until = |live: &mut Live, f: &dyn Fn(&Live) -> bool| (0..200).any(|_| { live.poll(); f(live) || { std::thread::sleep(Duration::from_millis(10)); false } });
        // auto asks about a new site; the answer goes to the page, and what comes of it to claude
        call(&live, 1);
        assert!(until(&mut live, &|l| l.pending.len() == 1), "asked");
        let q = live.pending[0].clone();
        assert!(q["request"]["page"] == json!({"kind": "site", "host": "never.example"}) && q["asked"].as_str().is_some_and(|a| a.starts_with("page-")), "{q}");
        live.set_mode("acceptEdits");
        assert!(live.answer_for_mode().is_empty() && live.pending.len() == 1, "no other mode answers for them");
        live.answer(false, false);
        assert!(until(&mut live, &|_| std::fs::read_to_string(dir.join("stdin")).is_ok_and(|s| s.contains(r#""request_id":"m1""#) && s.contains("does not want you on never.example"))));
        assert!(!std::fs::read_to_string(dir.join("stdin")).unwrap().contains(r#""request_id":"page-"#), "claude knows nothing of the question");
        // full: not asked, now or when it is picked while one waits; a sign-in stays the user's
        call(&live, 2);
        assert!(until(&mut live, &|l| l.pending.len() == 1));
        let login = |live: &Live| live.tx.send((live.generation, Msg::Page(json!({"ask": {"request_id": "page-x", "request": {"tool_name": crate::browse::TOOL, "input": {}, "page": {"kind": "login", "host": "a.example"}}}})))).unwrap();
        login(&live);
        assert!(until(&mut live, &|l| l.pending.len() == 2));
        live.set_mode("bypassPermissions");
        assert_eq!((live.answer_for_mode().len(), live.pending.len()), (1, 1));
        // seen on the page: taken back
        live.tx.send((live.generation, Msg::Page(json!({"gone": "page-x"})))).unwrap();
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_permission_gone") && live.pending.is_empty());
        login(&live);
        live.poll();
        assert_eq!(live.pending.len(), 1, "asked in full too");
        // a stop answers it, and what is asked under it is not shown
        live.interrupt();
        assert!(live.pending.is_empty());
        login(&live);
        call(&live, 3);
        assert!(until(&mut live, &|_| std::fs::read_to_string(dir.join("stdin")).is_ok_and(|s| s.contains(r#""request_id":"m3""#))) && live.pending.is_empty());
        // a line of claude's own cannot pose as the page's
        let before = live.pending.len();
        stub::feed(&live, json!({"ask": {"request_id": "page-y"}, "gone": "page-y"}));
        live.poll();
        assert_eq!(live.pending.len(), before);
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Somebody makes pictures (make.rs): the tool where `hear` is, the price asked in every mode, and the user's own pictures
    /// without the agent, listed as a conversation and found again.
    #[cfg(unix)]
    #[test]
    fn who_makes_pictures_is_there_for_the_agent_and_the_user() {
        let makes = |a: &[String]| (a.iter().any(|x| x.contains(r#""tazuna_window""#)), stub::flag(a, "--allowedTools").unwrap_or_default().split(',').any(|t| t == crate::make::TOOL));
        let (mut live, dir) = stub::live("make-tool");
        for (on, profile, alone, mode, want) in [(true, Profile::Repo, false, "live", true), (true, Profile::Lean, false, "live", true), (false, Profile::Repo, false, "live", false),
            (true, Profile::Chat, false, "live", false), (true, Profile::Repo, true, "live", false), (true, Profile::Repo, false, "headless", false)] {
            crate::make::makes(on.then_some(("http://127.0.0.1:9", Some(0.01))));
            (live.profile, live.alone, live.mode) = (profile, alone.then(|| "all".into()), mode);
            live.spawn().unwrap();
            assert_eq!(makes(&stub::started(&dir)), (want, want), "{on} {profile:?} {alone} {mode}");
            live.kill("again");
        }
        (live.profile, live.alone, live.mode) = (Profile::Repo, None, "live");
        // a helper of a /build has none: its lead does
        live.helper = Some("helper-1".into());
        crate::make::makes(Some(("http://127.0.0.1:9", Some(0.01))));
        live.spawn().unwrap();
        assert_eq!(makes(&stub::started(&dir)), (false, false), "a helper");
        live.kill("again");
        live.helper = None;
        // what it may cost is asked in full too; the answer goes to the call, not to claude
        live.permission_mode = "bypassPermissions".into();
        let q = |id: &str, kind: &str| json!({"ask": {"request_id": id, "request": {"tool_name": crate::make::TOOL, "input": {"url": "Make it?"}, "page": {"kind": kind, "title": "Make it?"}}}});
        live.tx.send((live.generation, Msg::Page(q("page-1", "price")))).unwrap();
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_permission" && e["tool"] == crate::make::TOOL && e["scope"] == "once only") && live.pending.len() == 1);
        assert!(live.answer(false, false).is_some() && live.pending.is_empty());
        // the user's own: a conversation of its own name, a line in the run log at no cost, and what comes later is kept,
        // though the process it began beside is another by then
        crate::make::makes(None);
        assert!(live.make_own(&json!({"words": "a fox"})).unwrap_err().starts_with("no model makes pictures yet"));
        live.session_id = None;
        crate::make::makes(Some(("http://127.0.0.1:9", Some(0.01))));
        let (_, e) = live.make_own(&json!({"words": "a fox", "said": "/image a fox", "want": 1})).unwrap();
        let id = live.conversation_id().unwrap().to_string();
        assert!(Live::is_chat_session(&id) && e["type"] == "harness_make" && e["text"] == "/image a fox" && e["tazuna_session_id"] == id.as_str() && live.idle(), "{e}");
        let log = std::fs::read_to_string(dir.join("runs.jsonl")).unwrap();
        let row: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
        assert!(row["meta"]["session_id"] == id.as_str() && row["meta"]["mode"] == "make" && row["prompt"] == "/image a fox" && row["cost_usd"] == 0.0 && row["meta"]["recording"].is_string(), "{row}");
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("conversations.json")).unwrap()).unwrap();
        assert!(kept[&id]["pick"]["model"] == live.model.as_str() && kept[&id]["pick"]["effort"] == live.effort.as_str(), "no agent ran on it, so the model picked is kept by itself: {kept}");
        live.generation += 1;
        let start = Instant::now();
        let mut got = vec![];
        while !got.iter().any(|e: &Value| e["made"]["state"] == "failed") { assert!(start.elapsed().as_secs() < 15); got.extend(live.poll().into_iter().map(|x| x.1)); std::thread::sleep(Duration::from_millis(10)) }
        assert!(got.iter().all(|e| e["type"] == "harness_made" && e["tazuna_session_id"] == id.as_str()) && got.last().unwrap()["made"]["why"].is_string(), "{got:?}");
        // a question of a process that is gone stays unasked
        live.tx.send((live.generation - 1, Msg::Page(q("page-2", "price")))).unwrap();
        live.poll();
        assert!(live.pending.is_empty());
        // a card used in a process that has logged nothing yet: one line, so that its recording is found
        let lines = |d: &Path| std::fs::read_to_string(d.join("runs.jsonl")).unwrap().lines().count();
        let n = lines(&dir);
        let mut later = stub::in_dir(&dir, "later.jsonl");
        later.resume(&id);
        let card = json!({"id": "made-1", "title": "Fox"});
        later.note_card(&card);
        later.note_card(&card);
        assert_eq!(lines(&dir), n + 1);
        crate::make::makes(None);
        drop((live, later));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A model picked in the middle of a conversation reaches the agent with the next message, whatever it is for; one switched off
    /// costs no new process. A recording that is named goes with how to have it written down, for the agent alone.
    #[cfg(unix)]
    #[test]
    fn what_is_picked_meanwhile_is_there_from_the_next_message_on() {
        use crate::make::Job;
        let (mut live, dir) = stub::live("maker-later");
        let over = |live: &mut Live| { stub::feed(live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 0.01})); live.poll(); };
        let made = |dir: &Path| stub::flag(&stub::started(dir), "--allowedTools").unwrap_or_default().split(',').any(|t| t == crate::make::TOOL);
        crate::make::does(&[]);
        live.send_typed("hello").unwrap();
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "c-1", "model": "claude-opus-5-5"}));
        over(&mut live);
        assert!(!made(&dir));
        let mut n = live.generation;
        for (on, anew) in [(&[Job::Picture][..], true), (&[Job::Picture], false), (&[Job::Picture, Job::Write], true), (&[Job::Write], false), (&[Job::Write, Job::Music], true), (&[], false), (&[Job::Write], false)] {
            crate::make::does(on);
            live.send_typed("go on").unwrap();
            assert_eq!(live.generation != n, anew, "{on:?}");
            n = live.generation;
            over(&mut live);
        }
        assert!(made(&dir));
        let call = dir.join("my call.wav");
        std::fs::write(&call, "x").unwrap();
        let text = format!("What do they want? \"{}\"", call.display());
        let (_, e) = live.send_typed(&text).unwrap();
        assert_eq!(e["text"], text.as_str(), "on screen as it was typed");
        let sent = |w: &str| (0..200).any(|_| std::fs::read_to_string(dir.join("stdin")).is_ok_and(|s| s.contains(w)) || { std::thread::sleep(Duration::from_millis(10)); false });
        assert!(sent("[tazuna: this is a recording that you cannot hear."));
        over(&mut live);
        crate::make::does(&[]);
        live.send_typed(&format!("And here? {}", dir.join("other.wav").display())).unwrap();
        assert!(sent("And here?") && std::fs::read_to_string(dir.join("stdin")).unwrap().matches("that you cannot hear").count() == 1);
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Somebody looks at pictures (see.rs): a model that takes none, or may not, has the tool, and one that takes none for sure
    /// gets a picture's path instead of the picture. Claude sees, and where nobody was picked all is as it was.
    #[cfg(unix)]
    #[test]
    fn who_looks_at_pictures_is_there_for_a_model_that_takes_none() {
        let (mut live, dir) = stub::live("see-tool");
        let own = Some(("https://api.example".to_string(), "KEY".to_string()));
        let given = |live: &mut Live| {
            let mut c = Command::new("x");
            live.eyes_env(&mut c);
            let set = |k: &str| c.get_envs().any(|(n, v)| n == k && v.is_some());
            assert_eq!(live.eyes, set("TAZUNA_EYES"));
            (set("TAZUNA_EYES"), set("TAZUNA_BLIND"))
        };
        for (on, blind, provider, profile, alone, mode, want) in [(true, Some(true), &own, Profile::Repo, false, "live", (true, true)), (true, Some(true), &own, Profile::Chat, false, "live", (true, true)), (true, Some(false), &own, Profile::Repo, false, "live", (false, false)),
            (false, Some(true), &own, Profile::Repo, false, "live", (false, false)), (true, Some(true), &None, Profile::Repo, false, "live", (false, false)), (true, Some(true), &own, Profile::Repo, true, "live", (false, false)), (true, Some(true), &own, Profile::Repo, false, "headless", (false, false)),
            (true, None, &own, Profile::Repo, false, "live", (true, false))] {
            crate::see::looks(on, blind);
            (live.provider, live.profile, live.alone, live.mode) = (provider.clone(), profile, alone.then(|| "all".into()), mode);
            assert_eq!(given(&mut live), want, "{on} {blind:?} {provider:?} {profile:?} {alone} {mode}");
        }
        // what a message with a picture in it says then: the stand-in runs, as if it were the own loop's
        (live.provider, live.alone, live.mode) = (None, None, "live");
        std::fs::write(dir.join("shot.png"), b"\x89PNG\r\n\x1a\nx").unwrap();
        live.send_typed("hello").unwrap();
        stub::started(&dir);
        let over = |live: &mut Live| { stub::feed(live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 0.01})); live.poll(); };
        over(&mut live);
        let sent = |w: &str| (0..200).any(|_| std::fs::read_to_string(dir.join("stdin")).is_ok_and(|s| s.contains(w)) || { std::thread::sleep(Duration::from_millis(10)); false });
        let pictures = || std::fs::read_to_string(dir.join("stdin")).unwrap().matches(r#""type":"image""#).count();
        live.provider = own.clone();
        for (on, blind, note, images) in [(true, Some(true), true, 0), (true, None, false, 1), (false, Some(true), false, 2)] {
            crate::see::looks(on, blind);
            live.eyes = live.looks();
            let words = format!("what is in @shot.png ? {on} {blind:?}");
            live.send_typed(&words).unwrap();
            assert!(sent(&words), "{words}");
            assert_eq!((sent(&format!("{words}\\n\\n[shot.png did not come along: you take no pictures.")) == note, pictures()), (true, images), "{words}");
            over(&mut live);
        }
        // one that sends a picture back is known from then on, whatever its list says
        crate::see::looks(true, None);
        assert!(live.sees().is_none() && !live.sent_back());
        stub::feed(&live, json!({"type": "system", "subtype": "images_dropped", "message": "x"}));
        live.poll();
        assert!(live.sees() == Some(false) && live.sent_back());
        // what a look cost is the conversation's, by what it was for
        live.tx.send((live.generation, Msg::Page(json!({"heard": {"cost": 0.02, "model": "m", "via": "X", "mode": "see"}})))).unwrap();
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_heard" && e["what"] == "see"));
        crate::see::looks(false, None);
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Somebody listens to recordings (hear.rs): its tool is claude's over the same channel, without a page too, from the next
    /// message on in a conversation that runs; not where nobody is there or in a chat. What it cost is the conversation's.
    #[cfg(unix)]
    #[test]
    fn who_listens_is_there_from_the_next_message_on() {
        let hears = |a: &[String]| (a.iter().any(|x| x.contains(r#""tazuna_window""#)), stub::flag(a, "--allowedTools").unwrap_or_default().split(',').any(|t| t == crate::hear::TOOL));
        let (mut live, dir) = stub::live("hear-tool");
        for (on, profile, alone, mode, want) in [(true, Profile::Repo, false, "live", true), (true, Profile::Lean, false, "live", true), (true, Profile::RepoLean, false, "live", true), (false, Profile::Repo, false, "live", false),
            (true, Profile::Chat, false, "live", false), (true, Profile::Repo, true, "live", false), (true, Profile::Repo, false, "headless", false)] {
            crate::hear::listens(on);
            (live.profile, live.alone, live.mode) = (profile, alone.then(|| "all".into()), mode);
            live.spawn().unwrap();
            assert_eq!(hears(&stub::started(&dir)), (want, want), "{on} {profile:?} {alone} {mode}");
            live.kill("again");
        }
        crate::hear::listens(false);
        (live.profile, live.alone, live.mode) = (Profile::Repo, None, "live");
        let over = |live: &mut Live| { stub::feed(live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 0.01})); live.poll(); };
        live.send_typed("make a sound").unwrap();
        assert_eq!(hears(&stub::started(&dir)), (false, false));
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "c-1", "model": "claude-opus-5-5"}));
        over(&mut live);
        // picked meanwhile: with the next message, in the same conversation; a background command is not ended for it
        crate::hear::listens(true);
        live.tasks.insert("t1".into(), None);
        let n = live.generation;
        live.send_typed("go on").unwrap();
        assert_eq!(live.generation, n, "not while something runs behind");
        live.tasks.clear();
        over(&mut live);
        live.send_typed("how does it sound?").unwrap();
        let a = stub::started(&dir);
        assert_eq!((hears(&a), stub::flag(&a, "--resume").as_deref()), ((true, true), Some("c-1")), "{a:?}");
        over(&mut live);
        // its list has the one tool; a call is answered on the same channel, whatever became of it
        let ask = |live: &Live, m: Value| stub::feed(live, json!({"type": "control_request", "request_id": format!("m{}", m["id"]), "request": {"subtype": "mcp_message", "server_name": "tazuna_window", "message": m}}));
        ask(&live, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
        ask(&live, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "hear", "arguments": {"path": "https://a.example/x.wav"}}}));
        let said = |live: &mut Live, w: &str| (0..200).any(|_| { live.poll(); std::fs::read_to_string(dir.join("stdin")).is_ok_and(|s| s.contains(w)) || { std::thread::sleep(Duration::from_millis(10)); false } });
        assert!(said(&mut live, "Not heard: path is a file here: save it first"));
        let s = std::fs::read_to_string(dir.join("stdin")).unwrap();
        assert!(s.contains(r#""name":"hear""#) && !s.contains(r#""name":"browser""#), "{s}");
        // what it cost
        live.tx.send((live.generation, Msg::Page(json!({"heard": {"cost": 0.02, "model": "m", "via": "X"}})))).unwrap();
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_heard" && e["cost"] == 0.02));
        // switched off again: the process and its cache stay
        crate::hear::listens(false);
        let n = live.generation;
        live.send_typed("thanks").unwrap();
        assert_eq!(live.generation, n);
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// With TAZUNA_EARLIER_TOOL=off, and for a pick in a conversation already under way (its tools are part of its cached
    /// prompt), the summary goes alone; the repo profile gets the tool from a lean server of its own.
    #[cfg(unix)]
    #[test]
    fn the_earlier_tool_comes_only_with_a_new_conversation() {
        let (mut live, dir) = stub::live("earlier-off");
        (live.lookup, live.recap) = (crate::recap::Lookup::Off, Some(picked()));
        live.send_typed("go on").unwrap();
        let a = stub::started(&dir);
        assert!(!a.iter().any(|x| x.contains("LEAN_EARLIER") || x.contains("mcp__lean__earlier")), "off: {a:?}");
        assert!(stub::sent(&dir, "SUMMARY OF IT\n\nThe user's message:\ngo on"));
        assert!(live.poll().iter().any(|(_, e)| e["type"] == "harness_earlier" && e["tool"].is_null()));
        std::fs::remove_dir_all(&dir).ok();

        let (mut live, dir) = stub::live("earlier-late");
        live.lookup = crate::recap::Lookup::Only;
        live.send_typed("first").unwrap();
        let a = stub::started(&dir);
        assert!(!a.iter().any(|x| x.contains("LEAN_EARLIER")));
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "c-1", "model": "claude-opus-5-5"}));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 0.01}));
        live.poll();
        live.recap = Some(picked());
        live.send_typed("and now this").unwrap();
        assert!(stub::sent(&dir, "SUMMARY OF IT\n\nThe user's message:\nand now this"), "under way: the summary, not the brief");
        std::fs::remove_dir_all(&dir).ok();

        let (mut live, dir) = stub::live("earlier-repo");
        (live.lookup, live.profile, live.recap, live.permission_mode) = (crate::recap::Lookup::With, Profile::Repo, Some(picked()), "default".into());
        live.send_typed("go on").unwrap();
        let a = stub::started(&dir);
        assert!(a.iter().any(|x| x.contains(r#""LEAN_EARLIER":"old-1""#) && x.contains(r#""LEAN_TOOLS":"earlier""#)), "{a:?}");
        let f = |k: &str| a.iter().position(|x| x == k).map(|i| a[i + 1].clone());
        assert_eq!(f("--allowedTools").as_deref(), Some("mcp__tazuna_history__earlier"), "it alone, where nothing else is pre-allowed");
        assert!(a.iter().any(|x| x.contains(r#"{"tazuna_history":{"#)), "{a:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A live session can look up the project's earlier conversations on its own from its first message on, in every profile
    /// but a chat, and after a restart too: the tools its cached prompt starts with never change. A headless run, and one with
    /// the setting off, has none.
    #[cfg(unix)]
    #[test]
    fn a_live_session_can_look_up_earlier_conversations_from_its_start() {
        let offered = |a: &[String], p: Profile| (a.iter().any(|x| x.contains(r#""LEAN_RECALL":"1""#) && x.contains(r#""LEAN_HERE":""#)),
            a.iter().position(|x| x == "--allowedTools").is_some_and(|i| a[i + 1].split(',').any(|t| t == if p == Profile::Lean { "mcp__lean__earlier" } else { "mcp__tazuna_history__earlier" })));
        for (profile, mode, on, want) in [(Profile::Repo, "live", true, true), (Profile::RepoLean, "live", true, true), (Profile::Lean, "live", true, true),
            (Profile::Chat, "live", true, false), (Profile::Repo, "headless", true, false), (Profile::Repo, "live", false, false)]
        {
            let (mut live, dir) = stub::live("recall");
            (live.profile, live.mode, live.recall) = (profile, mode, on);
            live.send_typed("do you remember yesterday?").unwrap();
            assert_eq!(offered(&stub::started(&dir), profile), (want, want), "{} {mode} {on}", profile.name());
            stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "c-1", "model": "claude-opus-5-5"}));
            stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 0.01}));
            live.poll();
            // claude again in the same conversation (another model): the same tools
            let (m, e) = (live.model.clone(), live.effort.clone());
            live.respawn(m, e);
            live.send_typed("go on").unwrap();
            assert_eq!(offered(&stub::started(&dir), profile), (want, want), "resumed: {} {mode} {on}", profile.name());
            drop(live);
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    /// The machine's number: made once, the same for all that start at once, made again only where its file is damaged.
    #[test]
    fn a_machine_keeps_the_number_it_was_given() {
        let dir = std::env::temp_dir().join(format!("tazuna-machine-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ids: Vec<String> = std::thread::scope(|s| (0..16).map(|_| s.spawn(|| super::machine_in(&dir).unwrap())).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect());
        assert!(ids[0].len() == 16 && ids.iter().all(|i| *i == ids[0]), "{ids:?}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing else is left");
        std::fs::write(dir.join("machine"), "").unwrap();
        let again = super::machine_in(&dir).unwrap();
        assert!(again != ids[0] && super::machine_in(&dir) == Some(again));
        assert_eq!(super::machine_in(&dir.join("nowhere")), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A pick in a conversation under way that can look up any: the summary, and what to call that conversation.
    #[cfg(unix)]
    #[test]
    fn a_later_pick_names_its_conversation_for_the_tool() {
        let (mut live, dir) = stub::live("recall-pick");
        (live.mode, live.recall) = ("live", true);
        live.send_typed("first").unwrap();
        stub::started(&dir);
        stub::feed(&live, json!({"type": "system", "subtype": "init", "session_id": "c-1", "model": "claude-opus-5-5"}));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 0.01}));
        live.poll();
        live.recap = Some(picked());
        live.send_typed("and now this").unwrap();
        assert!(stub::sent(&dir, "SUMMARY OF IT\nAny of its messages in full") && stub::sent(&dir, "the `earlier` tool with conversation k3f9a."));
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A retry of a message from before a switch to a model that could not take the history: a fresh session with the
    /// conversation before it carried (the switch's carry was dropped, and a Claude reply's id went to the own loop, review
    /// 12); the message is not carried twice.
    #[cfg(unix)]
    #[test]
    fn a_retry_across_a_switch_starts_afresh_with_the_conversation_before_it() {
        let (mut live, dir) = stub::live("retry-switch");
        live.provider = Some(("http://127.0.0.1:1/v1".into(), "LM_STUDIO_API_KEY".into()));
        live.resume("own-1");
        for e in [json!({"type": "harness_user", "text": "what is a haiku?"}), json!({"type": "result", "subtype": "success", "result": "A short poem.", "tazuna_prompt": "what is a haiku?"}),
            json!({"type": "harness_user", "text": "and a limerick?"})] {
            live.heard_before(&e);
        }
        live.checkpoints.push(Checkpoint { uuid: "m-2".into(), text: "and a limerick?".into(), before: None, carry: vec![], attach: true, epoch: 0, recap: None, chats: vec![], continued: true, reopened: false, place: None });
        live.switch("claude-opus-5-5".into(), "high".into(), None).unwrap();
        live.retry("and a limerick?").unwrap();
        let a = stub::started(&dir);
        assert!(stub::flag(&a, "--resume").is_none() && !a.contains(&"--resume-session-at".to_string()), "{a:?}");
        assert!(stub::sent(&dir, "Earlier in this chat you were asked: what is a haiku?\nYou answered: A short poem.\n\nThe new message: and a limerick?"));
        assert!(!stub::sent(&dir, "asked: and a limerick?"));
        assert_eq!((live.continues.as_deref(), live.earlier_sessions()), (Some("own-1"), &["own-1".to_string()][..]));
        // the other way: a Claude message's reply id never reaches the own loop
        live.checkpoints.push(Checkpoint { uuid: "m-3".into(), text: "x".into(), before: Some("claude-reply".into()), carry: vec![], attach: true, epoch: 1, recap: None, chats: vec![], continued: true, reopened: false, place: None });
        live.switches = 2;
        live.provider = Some(("http://127.0.0.1:1/v1".into(), "LM_STUDIO_API_KEY".into()));
        let cp = live.checkpoints.last().cloned().unwrap();
        live.back_before(&cp);
        assert_eq!(live.pending_resume, Some(Back::Fresh));
        live.resume_before();
        assert!(live.resume_at.is_none() && live.session_id.is_none() && !live.mapped);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_chat_hands_its_message_to_the_lean_agent_and_takes_the_session_back() {
        let (mut live, dir) = stub::live("handoff");
        (live.profile, live.permission_mode) = (Profile::Chat, "bypassPermissions".into());
        live.resume("chat-1");
        let kinds = |out: &[(f64, Value)]| out.iter().map(|(_, e)| e["type"].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>();
        // the chat's run on the question ends with the hand-off
        live.runs.push_back(Run::new("weather in Berlin now?", 0.0, &live.cwd));
        live.task = "weather in Berlin now?".into();
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": " [[agent]]\n", "total_cost_usd": 0.001}));
        let out = live.poll();
        assert_eq!(kinds(&out), ["result", "harness_handoff"]);
        assert_eq!(out[1].1["text"], HANDOFF_NEEDS);
        assert!(live.profile == Profile::Lean && live.handing_off() && live.session_id.is_none() && live.runs.len() == 1 && live.checkpoints.is_empty());
        let a = stub::started(&dir);
        assert_eq!(stub::flag(&a, "--permission-mode").as_deref(), Some("default"), "asks, though the session runs in auto");
        // the agent's answer ends the turn: the chat again, its conversation resumed by the next message
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "12 °C and rain", "total_cost_usd": 0.02}));
        let out = live.poll();
        assert_eq!(kinds(&out), ["result", "harness_process_end"]);
        assert!(live.profile == Profile::Chat && !live.handing_off() && live.session_id.as_deref() == Some("chat-1") && live.idle());
        // an answer that mentions the marker later stays an answer
        live.runs.push_back(Run::new("what is [[agent]]?", 0.0, &live.cwd));
        stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": "The text [[agent]] is tazuna's hand-off.", "total_cost_usd": 0.001}));
        assert_eq!(kinds(&live.poll()), ["result"]);
        assert!(live.profile == Profile::Chat && !live.handing_off());
        // one that says it does not know what is past its training goes there too; the agent's own answer may open so
        let late = "I don't know about it from memory, since my knowledge stops in 2026.";
        for (said, kind) in [(late, vec!["result", "harness_handoff"]), ("I hadn't heard, it came after my training: the web says it was fixed.", vec!["result", "harness_process_end"])] {
            if live.idle() {
                live.runs.push_back(Run::new("did you hear of the exploit?", 0.0, &live.cwd));
            }
            stub::feed(&live, json!({"type": "result", "subtype": "success", "is_error": false, "result": said, "total_cost_usd": 0.001}));
            assert_eq!(kinds(&live.poll()), kind);
        }
        assert!(live.profile == Profile::Chat && live.idle());
        // /agent and "send to agent" there: the same agent, under its own line
        let (_, e) = live.send_agent("how full is my disk?").unwrap();
        assert!(e["type"] == "harness_user" && live.handing_off() && live.profile == Profile::Lean);
        assert_eq!(live.poll()[0].1["text"], HANDOFF_SENT);
        stub::started(&dir);
        // stopped: the chat again too
        let _ = live.kill("stopped");
        assert!(live.profile == Profile::Chat && !live.handing_off() && live.session_id.as_deref() == Some("chat-1"));
        // (and its subagents ended with the killed process)
        assert_eq!(kinds(&live.poll()), ["harness_process_end", "harness_tasks_end"]);
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }
}

/// A claude.ai artifact's link ("https://claude.ai/artifact/…", "…/code/artifact/…").
fn artifact_link(text: &str) -> bool {
    text.contains("claude.ai/artifact/") || text.contains("claude.ai/code/artifact/")
}

#[cfg(all(test, unix))]
#[test]
fn an_artifact_link_brings_claudes_artifact_tool() {
    for (name, text, tools, env) in [("artifact-none", "hello", "Grep,Glob", ""), ("artifact-link", "read https://claude.ai/artifact/TBgFC9m3 please", "Grep,Glob,Artifact", "1")] {
        let (mut live, dir) = stub::live(name);
        live.profile = Profile::Lean;
        live.artifacts = false; // whatever the test's own environment says
        live.send(text).unwrap();
        let a = stub::started(&dir);
        assert_eq!(stub::flag(&a, "--tools").as_deref(), Some(tools), "{name}");
        assert_eq!(std::fs::read_to_string(dir.join("artifact_env")).unwrap_or_default(), env, "{name}");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }
    let (mut live, dir) = stub::live("artifact-chat");
    (live.profile, live.artifacts) = (Profile::Chat, true);
    assert_eq!(live.with_artifact(""), "Artifact", "a chat's empty tool list gets it alone");
    drop(live);
    std::fs::remove_dir_all(&dir).ok();
}

/// Test support: a stand-in for claude (the real one is a paid call) and a session that runs it in a folder of its own.
#[cfg(all(test, unix))]
pub(crate) mod stub {
    use super::*;

    /// The stand-in, first on PATH for the whole test run and never removed (no test may reach the real claude): in a folder
    /// with a `stub` file it writes its arguments to `args` and what it is sent to `stdin` there. It says nothing itself:
    /// a test gives its events (`feed`). With a `replies` file there as it starts it answers each message with that file's
    /// lines, each answer to a question with those of `replies2`, and a stop with those of `stops` (a helper's own agent:
    /// nobody can feed it).
    fn claude() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            use std::os::unix::fs::PermissionsExt;
            let bin = std::env::temp_dir().join(format!("tazuna-stub-claude-{}", std::process::id()));
            std::fs::create_dir_all(&bin).unwrap();
            // (whether it plays `replies` is settled before it says that it started: a test writes them then, for the next one)
            std::fs::write(bin.join("claude"), "#!/bin/sh\n[ -e stub ] || exec cat > /dev/null\nprintf '%s' \"$CLAUDE_CODE_ARTIFACT\" > artifact_env\n[ -e replies ] && plays=1\nprintf '%s\\n' \"$@\" > args.$$ && mv args.$$ args\n[ -n \"$plays\" ] || exec cat >> stdin\nwhile IFS= read -r l; do printf '%s\\n' \"$l\" >> stdin; case \"$l\" in *'\"type\":\"user\"'*) cat replies;; *control_response*) cat replies2;; *'\"interrupt\"'*) [ -e stops ] && cat stops;; esac; done\n[ -e ends ] && echo $$ >> ends\n").unwrap();
            std::fs::set_permissions(bin.join("claude"), std::fs::Permissions::from_mode(0o755)).unwrap();
            // SAFETY: set once, and only prepended: everything else is found as before
            unsafe { std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default())) };
        });
    }

    /// A session on Opus in a fresh folder of its own (`name`), where the stand-in writes, with its run log there.
    pub fn live(name: &str) -> (Live, PathBuf) {
        claude();
        let dir = std::env::temp_dir().join(format!("tazuna-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("stub"), "").unwrap();
        (in_dir(&dir, "rec.jsonl"), dir)
    }

    /// Another session in `dir` (a later tazuna there), recording to `rec` in it.
    pub fn in_dir(dir: &Path, rec: &str) -> Live {
        let mut live = Live::new("claude-opus-5-5", "high").unwrap();
        (live.cwd, live.runs_log, live.verify, live.checks_ok) = (dir.to_path_buf(), dir.join("runs.jsonl"), verify::Mode::Off, true);
        // the recording: in the folder too, not in the user's sessions
        let _ = std::fs::remove_file(&live.rec_path);
        live.rec_path = dir.join(rec);
        live.rec = File::create(&live.rec_path).unwrap();
        // not the user's own setting: a test that wants it on says so
        live.recall = false;
        live
    }

    /// The arguments the stand-in last started with in `dir` (waited for), taken.
    pub fn started(dir: &Path) -> Vec<String> {
        for _ in 0..600 {
            if let Ok(a) = std::fs::read_to_string(dir.join("args")) && !a.is_empty() {
                let _ = std::fs::remove_file(dir.join("args"));
                return a.lines().map(String::from).collect();
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("claude did not start in {}", dir.display());
    }

    /// Whether the stand-ins in `dir` were sent `text` by now.
    pub fn has(dir: &Path, text: &str) -> bool {
        let want = serde_json::to_string(text).unwrap();
        std::fs::read_to_string(dir.join("stdin")).is_ok_and(|s| s.contains(&want[1..want.len() - 1]))
    }

    /// The same, waited for up to 5 s: with all the tests at once on a small machine 2 s were too short now and then.
    pub fn sent(dir: &Path, text: &str) -> bool {
        for _ in 0..200 {
            if has(dir, text) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        false
    }

    /// A line of claude's output, as the running process would write it.
    pub fn feed(live: &Live, e: Value) {
        live.tx.send((live.generation, Msg::Line(e.to_string()))).unwrap();
    }

    /// The value after `flag` in `args`.
    pub fn flag(args: &[String], flag: &str) -> Option<String> {
        args.iter().position(|x| x == flag).and_then(|i| args.get(i + 1).cloned())
    }
}
