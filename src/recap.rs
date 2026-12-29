//! An earlier conversation's summary for a new message (the desktop's `@` and "Continue from…", the terminal's `c` in
//! /resume): built from its replayed recordings with no model call. Its messages, the final answers, the files changed
//! and the commands run, and how it ended. It goes once, in front of the message it was picked for, and is shown there as
//! a card, so the user sees what was sent. In a chat it also goes in front of each message handed to the agent while the
//! chat's conversation holds it (live.rs `handed_text`): the agent's conversation is its own. Nothing goes without being
//! picked: every conversation still starts clean (ROADMAP: always-on memory layers cost 1.2 judge points).
//!
//! The summary's framing turns on where it goes (`summary`'s `chat`): a repo/agent conversation is told it is background to
//! check against the code (it has the tool and the files), as its benchmarks ran it; a chat, which has neither, is told the
//! summary is the earlier part of this conversation, so the model does not answer as if it were untrusted (a chat read the
//! repo wording back to the user, 2026-12-24).
//!
//! With the summary, an `earlier` tool that reads any of its messages in full, for what the summary leaves out (the
//! middle of a long conversation, the middle of a long answer, command output). Offered only to a conversation that
//! starts with the pick: the tool list is part of the cached prompt, so a running conversation keeps its own and gets the
//! summary alone. bench/earlier measured it (0.9.0): every fact the summary lacks found, on four models and on real
//! conversations, at the summary's own cost where the summary answers. TAZUNA_EARLIER_TOOL: `off` the summary alone,
//! `pointer` a few lines naming the conversation and the tool (cheaper on Opus, but it missed facts the summary holds).

use crate::session::{Block, Session};
use serde_json::{Value, json};

/// The summary picked for a message: the conversation it is from (any of its session ids), its title, and the text sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recap {
    pub id: String,
    pub title: String,
    pub text: String,
    /// What `Lookup::Only` sends instead of `text`: the conversation named, its contents left to the tool.
    pub brief: String,
    /// The conversation's name in the `earlier` tool (recall.rs), for a pick the tool was not started with.
    pub handle: String,
    /// The chats the message names by their IDs, which this is a summary of (chats.rs); empty for a picked conversation.
    pub chats: Vec<crate::chats::Chat>,
}

/// How a picked conversation reaches the model (TAZUNA_EARLIER_TOOL).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Lookup {
    /// The summary alone (`off`).
    Off,
    /// The summary, and the `earlier` tool for what it left out (the default).
    #[default]
    With,
    /// The brief and the tool: the model reads what it needs (`pointer`).
    Only,
}

impl Lookup {
    pub fn from_env() -> Self {
        Self::parse(&std::env::var("TAZUNA_EARLIER_TOOL").unwrap_or_default())
    }

    fn parse(v: &str) -> Self {
        match v.trim() {
            "0" | "off" => Lookup::Off,
            "pointer" => Lookup::Only,
            _ => Lookup::With,
        }
    }
}

const TOOL_HINT: &str = "Any of its messages in full (the steps, command output, whole answers, and messages left out above): the `earlier` tool.";

impl Recap {
    /// As recorded after its message, for the card under it (`of` reads it back).
    pub fn card(&self) -> Value {
        let mut e = json!({"type": "harness_earlier", "id": self.id, "title": self.title, "text": self.text});
        if !self.chats.is_empty() {
            e["chats"] = self.chats.iter().map(crate::chats::Chat::json).collect();
        }
        e
    }

    pub fn of(e: &Value) -> Recap {
        let s = |k: &str| e[k].as_str().unwrap_or_default().to_string();
        Recap { id: s("id"), title: s("title"), text: s("text"), chats: crate::chats::Chat::all(&e["chats"]), ..Default::default() }
    }

    /// What goes to an agent that has the tool for any conversation of the project (recall.rs) but was not started with this
    /// one: the summary, and the tool with the conversation's name.
    pub fn sent_named(&self) -> Recap {
        let hint = TOOL_HINT.replace("the `earlier` tool", &format!("the `earlier` tool with conversation {}", self.handle));
        Recap { text: format!("{}\n{hint}", self.text), ..self.clone() }
    }

    /// What goes to the model; `tool`: the agent has the `earlier` tool for this conversation.
    pub fn sent(&self, lookup: Lookup, tool: bool) -> Recap {
        let text = match (lookup, tool) {
            (Lookup::Only, true) if !self.brief.is_empty() => self.brief.clone(),
            (Lookup::With | Lookup::Only, true) => format!("{}\n{TOOL_HINT}", self.text),
            _ => self.text.clone(),
        };
        Recap { text, ..self.clone() }
    }
}

/// The whole summary at most, in characters (some 4,000 tokens); past it the messages in the middle are left out.
pub const ROOM: usize = 16_000;
const ASKED: usize = 1_500;
const ANSWER: usize = 2_500;
const COMMANDS: usize = 8;
const FILES: usize = 20;
/// A recording that ends before its reply does: tazuna went away, or another window is still at it.
const UNFINISHED: &str = "did not finish, or is still running";

/// One message of the earlier conversation, and what came of it.
#[derive(Default)]
pub struct Exchange {
    asked: String,
    answer: String,
    files: Vec<String>,
    commands: Vec<String>,
    ended: Option<&'static str>,
    error: Option<String>,
}

impl Exchange {
    /// Its reply is over: nothing more comes to it.
    pub fn over(&self) -> bool {
        self.ended.is_some_and(|how| how != UNFINISHED)
    }

    pub fn text(&self, n: usize) -> String {
        let mut t = format!("Message {n}\nUser: {}\n", cut(&self.asked, ASKED));
        if !self.answer.trim().is_empty() {
            t += &format!("Answer: {}\n", cut(&self.answer, ANSWER));
        }
        if !self.files.is_empty() {
            let more = self.files.len().saturating_sub(FILES);
            t += &format!("Files changed: {}{}\n", self.files.iter().take(FILES).cloned().collect::<Vec<_>>().join(", "),
                if more > 0 { format!(" and {more} more") } else { String::new() });
        }
        if !self.commands.is_empty() {
            let more = self.commands.len().saturating_sub(COMMANDS);
            t += &format!("Commands run: {}{}\n", self.commands.iter().take(COMMANDS).map(|c| format!("`{}`", cut(c, 160))).collect::<Vec<_>>().join(", "),
                if more > 0 { format!(" and {more} more") } else { String::new() });
        }
        match (&self.error, self.ended) {
            (Some(e), _) => t += &format!("It ended on an error: {}\n", cut(e, 300)),
            (None, Some(how)) => t += &format!("It {how}.\n"),
            (None, None) => {}
        }
        t
    }
}

/// `text` whole up to `max` characters, else its start and end with the cut said.
fn cut(text: &str, max: usize) -> String {
    let text = text.trim();
    let n = text.chars().count();
    if n <= max {
        return text.to_string();
    }
    let head: String = text.chars().take(max * 2 / 3).collect();
    let tail: String = text.chars().skip(n - max / 3).collect();
    format!("{head} […{} characters left out…] {tail}", n - head.chars().count() - tail.chars().count())
}

/// The command a tool call ran (claude's Bash, the own loop's bash), if it is one.
fn command(t: &crate::session::Tool) -> Option<String> {
    matches!(crate::session::own_name(&t.name), "Bash" | "bash")
        .then(|| t.input["command"].as_str().map(|c| c.lines().next().unwrap_or_default().trim().to_string()))
        .flatten().filter(|c| !c.is_empty())
}

pub fn exchanges(s: &Session) -> Vec<Exchange> {
    let mut out: Vec<Exchange> = vec![];
    for (i, b) in s.blocks.iter().enumerate() {
        if let Block::Prompt(p) = b {
            out.push(Exchange { asked: p.clone(), ..Default::default() });
            continue;
        }
        let Some(x) = out.last_mut() else { continue };
        match b {
            // the answer is the text after the turn's last step: what it said between steps is not
            Block::Text { text, .. } => {
                if !x.answer.is_empty() && !x.answer.ends_with('\n') {
                    x.answer.push('\n');
                }
                x.answer.push_str(text);
            }
            Block::Tool(t) => {
                x.answer.clear();
                if let Some(c) = command(t).filter(|c| !x.commands.contains(c)) {
                    x.commands.push(c);
                }
            }
            Block::Done(d) => {
                let undone = s.changes.iter().any(|c| c.at_block == i && c.undone);
                for f in &d.changes {
                    let name = if undone { format!("{} (undone)", f.path) } else { f.path.clone() };
                    if !x.files.contains(&name) {
                        x.files.push(name);
                    }
                }
                x.ended = Some(if d.stopped { "was stopped by the user" } else if d.ok { "finished" } else { UNFINISHED });
                if d.ok {
                    x.error = None;
                }
            }
            Block::Notice { text, error: true, .. } => x.error = Some(text.clone()),
            _ => {}
        }
    }
    out
}

/// The messages after the first `from` in at most `room` characters: the first of them (what it was about) and the latest
/// ones that fit, with what was left out said. In a small room those two are shortened: how it ended is never left out.
pub fn body(xs: &[Exchange], from: usize, room: usize) -> String {
    if xs.len() <= from {
        return "(no messages were recorded)\n".into();
    }
    let mut texts: Vec<String> = xs.iter().enumerate().skip(from).map(|(i, x)| x.text(i + 1)).collect();
    let last = texts.len() - 1;
    if last > 0 && texts[0].chars().count() > room / 2 && texts.iter().map(|t| t.chars().count()).sum::<usize>() > room {
        texts[0] = cut(&texts[0], room / 2) + "\n";
    }
    let mut keep = vec![false; texts.len()];
    let mut room = room;
    for i in std::iter::once(0).chain((1..texts.len()).rev()) {
        if i == last && i != 0 && texts[i].chars().count() > room {
            texts[i] = cut(&texts[i], room) + "\n";
        } else if i != 0 && texts[i].chars().count() > room {
            break;
        }
        let n = texts[i].chars().count();
        room = room.saturating_sub(n);
        keep[i] = true;
    }
    let mut body = String::new();
    let mut left_out = 0;
    for (t, k) in texts.iter().zip(&keep) {
        if *k {
            if left_out > 0 {
                body += &format!("({left_out} message{} in between left out)\n\n", if left_out == 1 { "" } else { "s" });
                left_out = 0;
            }
            body += t;
            body.push('\n');
        } else {
            left_out += 1;
        }
    }
    body
}

/// A long conversation by its outline, in about `room` characters: how it began and how it ended as in `body`, and a line for
/// each message between them, so that the one a question is about can be read by its number. A short one is whole. It goes
/// where the `earlier` tool reads the rest: beside `body`'s 16,000 characters it had every answer right too, at half the cost
/// (bench/earlier/named.py).
pub fn outline(xs: &[Exchange], from: usize, room: usize) -> String {
    let texts: Vec<String> = xs.iter().enumerate().skip(from).map(|(i, x)| x.text(i + 1)).collect();
    let size = |t: &str| t.chars().count();
    if texts.iter().map(|t| size(t)).sum::<usize>() <= room {
        return body(xs, from, room);
    }
    let last = texts.len() - 1;
    if last == 0 {
        return cut(&texts[0], room) + "\n";
    }
    // three fifths for the lines at most; the others for the first message and the latest ones that fit (the last one
    // always, shortened if it has to be)
    let ends = room - (room * 3 / 5).min((last - 1) * LINE);
    let first = cut(&texts[0], ends / 3) + "\n\n";
    let mut left = ends.saturating_sub(size(&first));
    let mut end = cut(&texts[last], left) + "\n";
    left = left.saturating_sub(size(&end));
    let mut to = last;
    while to > 1 && size(&texts[to - 1]) < left {
        to -= 1;
        left -= size(&texts[to]) + 1;
        end = format!("{}\n{end}", texts[to]);
    }
    // a line for each between them: the more there are, the shorter, and past that for the latest ones
    let list = room - ends;
    let each = (list / (to - 1).max(1)).saturating_sub(10).clamp(60, LINE);
    let shown = (list / (each + 10)).min(to - 1); // (its number and the arrow)
    let mut out = first;
    if to - 1 > shown {
        out += &format!("(Messages {} to {}: the `earlier` tool lists them.)\n", from + 2, from + to - shown);
    }
    if shown > 0 {
        out += "The beginning of each message and its answer (the `earlier` tool has them whole, by `message` number):\n";
        for (i, x) in xs.iter().enumerate().take(from + to).skip(from + to - shown) {
            let asked = start(&x.asked, each * 3 / 5);
            let answer = start(&x.answer, each.saturating_sub(size(&asked)).max(20));
            out += &format!("{}. {asked}{}\n", i + 1, if answer.is_empty() { String::new() } else { format!(" -> {answer}") });
        }
        out.push('\n');
    }
    out + &end
}

/// A line of `outline` at most: a message's beginning and its answer's.
const LINE: usize = 220;

/// The first `max` characters of `text` on one line.
fn start(text: &str, max: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > max { line.chars().take(max).collect::<String>().trim_end().to_string() + "…" } else { line }
}

/// The summary of a replayed conversation: `title` and `when` (e.g. "2d ago") as the lists show it, `model` the one it
/// ran on last. `chat`: the conversation it goes into is a chat (no tools, no code), so the summary is framed as the
/// earlier part of this conversation, not as repo background to check against the code (a chat model read the repo wording
/// back and answered as if the summary were untrusted: the user, 2026-12-24). A repo/agent conversation keeps the wording
/// its benchmarks ran on.
pub fn summary(s: &Session, title: &str, when: &str, model: &str, chat: bool) -> String {
    let xs = exchanges(s);
    let body = body(&xs, 0, ROOM);
    let framing = if chat {
        "tazuna wrote this from the saved messages of that conversation (long answers shortened, command output left out). \
Treat it as the earlier part of this conversation. If a specific detail matters and you are not sure of it, say so and it \
can be looked up — things may have changed since."
    } else {
        "tazuna wrote this summary from its saved messages; it is not in your history. Use it as background, and check \
the code before you rely on it: things may have changed since."
    };
    format!("{} {framing}\n\n<earlier-conversation>\n{}</earlier-conversation>", picked(title, when, model, xs.len()), body)
}

/// The sentence both the summary and the brief start with.
fn picked(title: &str, when: &str, model: &str, n: usize) -> String {
    let on = if model.is_empty() { String::new() } else { format!(", on {}", crate::ui::model_short(model)) };
    format!("The user picked an earlier conversation of this project for this message: “{}” ({when}{on}, {n} message{}).",
        title.trim(), if n == 1 { "" } else { "s" })
}

/// `Lookup::Only`'s text: which conversation, not what is in it.
pub fn brief(s: &Session, title: &str, when: &str, model: &str) -> String {
    format!("{} It is not in your history. Read what you need from it with the `earlier` tool: without a message number it \
        lists the messages, with one it gives that message in full. Check the code before you rely on it: things may have \
        changed since.", picked(title, when, model, exchanges(s).len()))
}

/// The `earlier` tool, in the lean tools' shape (mcp.rs `tools`; the own loop maps it as it maps those).
pub fn tool() -> Value {
    json!({"name": "earlier", "description": "Read the earlier conversation the user picked for this one, as tazuna recorded it. Without message: its messages, numbered, one line each. With message N: that message in full: what the user wrote, each step (commands and their output, files read, edited or written) and the whole answer. Output and file contents are as they were then: the files may have changed since.",
           "inputSchema": {"type": "object", "properties": {"message": {"type": "integer"}}}})
}

/// A step's output in `message` at most, in characters.
const STEP: usize = 2_000;

/// The tool without a message number: each message on a line, with what came of it.
pub fn index(s: &Session) -> String {
    let xs = exchanges(s);
    if xs.is_empty() {
        return "(no messages were recorded)".into();
    }
    let n = |k: usize, one: &str| format!("{k} {one}{}", if k == 1 { "" } else { "s" });
    let mut t = format!("{}; give `message` N for one in full.\n", n(xs.len(), "message"));
    for (i, x) in xs.iter().enumerate() {
        let line = x.asked.split_whitespace().collect::<Vec<_>>().join(" ");
        let asked = if line.chars().count() > 200 { line.chars().take(200).collect::<String>() + "…" } else { line };
        let mut what = vec![];
        if !x.files.is_empty() {
            what.push(format!("{} changed", n(x.files.len(), "file")));
        }
        if !x.commands.is_empty() {
            what.push(n(x.commands.len(), "command"));
        }
        match (&x.error, x.ended) {
            (Some(_), _) => what.push("ended on an error".into()),
            (None, Some(how)) if how != "finished" => what.push(how.into()),
            _ => {}
        }
        t += &format!("{}. {asked}{}\n", i + 1, if what.is_empty() { String::new() } else { format!(" ({})", what.join(", ")) });
    }
    t
}

/// The tool with message `n` (from 1): what the user wrote, each step with its output (up to STEP characters), what was
/// said between them and the whole answer; the whole up to the tool server's limit.
pub fn message(s: &Session, n: usize) -> Result<String, String> {
    let at: Vec<usize> = s.blocks.iter().enumerate().filter(|(_, b)| matches!(b, Block::Prompt(_))).map(|(i, _)| i).collect();
    let total = at.len();
    let Some((start, Block::Prompt(asked))) = n.checked_sub(1).and_then(|i| at.get(i)).map(|&i| (i, &s.blocks[i])) else {
        return Err(format!("no message {n}: the conversation has {total} (1 to {total})"));
    };
    let end = at.get(n).copied().unwrap_or(s.blocks.len());
    let mut t = format!("Message {n} of {total}\nUser: {}\n", asked.trim());
    for b in &s.blocks[start + 1..end] {
        match b {
            Block::Text { text, .. } if !text.trim().is_empty() => t += &format!("\nAssistant: {}\n", text.trim()),
            Block::Tool(tool) => t += &step(tool),
            Block::Done(d) => {
                let files: Vec<&str> = d.changes.iter().map(|c| c.path.as_str()).collect();
                if !files.is_empty() {
                    t += &format!("\nFiles changed: {}\n", files.join(", "));
                }
                t += if d.stopped { "It was stopped by the user.\n" } else if d.ok { "It finished.\n" } else { "It did not finish, or is still running.\n" };
            }
            Block::Notice { text, error: true, .. } => t += &format!("\nError: {}\n", cut(text, 1_000)),
            _ => {}
        }
    }
    Ok(cut(&t, crate::mcp::max_output()))
}

/// One step of `message`: the command, or the tool and its file and other input, then its output.
fn step(t: &crate::session::Tool) -> String {
    let name = crate::session::own_name(&t.name);
    let mut s = match command(t) {
        Some(_) => format!("\nStep: ran `{}`\n", t.input["command"].as_str().unwrap_or_default().trim()),
        None => {
            let mut input = t.input.clone();
            let path = ["file_path", "path"].iter().find_map(|k| input.as_object_mut()?.remove(*k)?.as_str().map(String::from));
            let mut s = format!("\nStep: {name}{}\n", path.map(|p| format!(" {p}")).unwrap_or_default());
            if input.as_object().is_some_and(|o| !o.is_empty()) {
                s += &format!("Input: {}\n", cut(&input.to_string(), 1_000));
            }
            s
        }
    };
    match t.result.as_deref().map(str::trim) {
        Some(r) if !r.is_empty() => s += &format!("{}: {}\n", if t.error { "Error" } else { "Output" }, cut(r, STEP)),
        _ => {}
    }
    s
}

/// The `earlier` tool's call in the tool server or the own loop: `id` the conversation the agent was started with
/// (LEAN_EARLIER), read again from its recordings; this process's folder is the project's (main.rs `earlier_session`).
pub fn lookup(id: &str, input: &Value) -> Result<String, String> {
    let base = crate::labels::dir().map_err(|e| format!("{e:#}"))?;
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let (_, s) = crate::earlier_session(&base, &[], &cwd, id).map_err(|e| format!("{e:#}"))?;
    read(&s, &input["message"])
}

/// The conversation's messages, or the one whose number `wanted` is, in full.
pub fn read(s: &Session, wanted: &Value) -> Result<String, String> {
    match wanted {
        Value::Null => Ok(index(s)),
        m => match m.as_u64().or_else(|| m.as_str()?.trim().parse().ok()) {
            Some(n) => message(s, n as usize),
            None => Err("message is a message's number, from 1; leave it out for the list".into()),
        },
    }
}

/// One message as a search reads it (recall.rs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    pub asked: String,
    /// everything said in reply, between the steps too, which a summary leaves out
    pub said: String,
    /// where in `said` the answer begins: what came after the last step
    pub answer: usize,
    /// the files changed and commands run, one a line
    pub did: String,
}

pub fn said(s: &Session) -> Vec<Words> {
    let mut text: Vec<String> = vec![];
    let mut answer: Vec<usize> = vec![];
    // the files its edits named: a receipt has them too, but not in a digest, which reads no tool results
    let mut edited: Vec<Vec<String>> = vec![];
    for b in s.blocks.iter() {
        match b {
            Block::Prompt(_) => {
                text.push(String::new());
                answer.push(0);
                edited.push(vec![]);
            }
            Block::Tool(t) if let (Some(files), Some(at), Some(x)) = (edited.last_mut(), answer.last_mut(), text.last()) => {
                *at = x.len();
                if !matches!(crate::ui::short_name(&t.name), "write" | "edit" | "NotebookEdit") {
                    continue;
                }
                let path = crate::ui::tool_arg(t, "path");
                let path = path.strip_prefix(s.cwd.as_str()).filter(|_| !s.cwd.is_empty()).unwrap_or(path).trim_start_matches(['/', '\\']).to_string();
                if !path.is_empty() && !files.contains(&path) {
                    files.push(path);
                }
            }
            Block::Text { text: t, .. } if let Some(x) = text.last_mut() => {
                if !x.is_empty() {
                    x.push('\n');
                }
                x.push_str(t.trim());
            }
            _ => {}
        }
    }
    exchanges(s).into_iter().zip(text).zip(answer).zip(edited).map(|(((x, said), answer), files)| {
        let ran = x.commands.iter().map(|c| cut(c, 300));
        Words { asked: x.asked, said, answer, did: files.into_iter().chain(ran).collect::<Vec<_>>().join("\n") }
    }).collect()
}

/// What the model gets: the summary, then the user's message. A command keeps its place at the start, or it would be none.
pub fn with_recap(recap: &Recap, text: &str) -> String {
    if text.starts_with('/') {
        return format!("{text}\n\n{}", recap.text);
    }
    format!("{}\n\nThe user's message:\n{text}", recap.text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn played(events: &[serde_json::Value]) -> Session {
        let mut s = Session::new("", "");
        for (i, e) in events.iter().enumerate() {
            s.apply(e, i as f64 * 100.0);
        }
        s
    }

    #[test]
    fn a_summary_has_the_messages_answers_files_and_commands() {
        let s = played(&[
            json!({"type": "harness_user", "text": "fix the login"}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Looking."}, {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "cargo test\necho more"}}]}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": "ok"}]}}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Fixed: the token was read twice."}]}}),
            json!({"type": "result", "subtype": "success", "is_error": false, "duration_ms": 1000, "num_turns": 2, "total_cost_usd": 0.01, "result": "Fixed: the token was read twice.", "usage": {}}),
        ]);
        let t = summary(&s, "fix the login", "2d ago", "", false);
        assert!(t.contains("“fix the login” (2d ago, 1 message)"), "{t}");
        assert!(t.contains("User: fix the login\nAnswer: Fixed: the token was read twice.\n"), "the last answer, not the words between steps: {t}");
        assert!(!t.contains("Looking."), "{t}");
        assert!(t.contains("Commands run: `cargo test`"), "{t}");
        assert!(t.contains("It finished."), "{t}");
        assert!(t.ends_with("</earlier-conversation>"));
    }

    #[test]
    fn a_chat_summary_is_framed_as_this_conversation_not_as_repo_background() {
        let s = played(&[
            json!({"type": "harness_user", "text": "what did we decide?"}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "To use the summary path."}]}}),
            json!({"type": "result", "subtype": "success", "is_error": false, "result": "To use the summary path.", "total_cost_usd": 0.01}),
        ]);
        let chat = summary(&s, "a plan", "1h ago", "", true);
        assert!(chat.contains("the earlier part of this conversation"), "{chat}");
        assert!(!chat.contains("check the code") && !chat.contains("not in your history"), "no repo wording in a chat: {chat}");
        // the same conversation, repo framing: the wording the agent benchmarks ran on
        let repo = summary(&s, "a plan", "1h ago", "", false);
        assert!(repo.contains("check the code before you rely on it") && repo.contains("it is not in your history"), "{repo}");
        // both still carry the body
        assert!(chat.contains("User: what did we decide?") && repo.contains("Answer: To use the summary path."));
    }

    #[test]
    fn a_long_conversation_keeps_its_first_and_latest_messages() {
        let mut events = vec![];
        for i in 0..40 {
            events.push(json!({"type": "harness_user", "text": format!("question {i} {}", "x".repeat(1400))}));
            events.push(json!({"type": "assistant", "message": {"content": [{"type": "text", "text": format!("answer {i}")}]}}));
        }
        let t = summary(&played(&events), "long", "now", "", false);
        assert!(t.chars().count() < ROOM + 1_000, "{}", t.chars().count());
        assert!(t.contains("User: question 0 ") && t.contains("User: question 39 "));
        assert!(!t.contains("User: question 1 ") && t.contains("messages in between left out"));
        assert!(t.contains("(now, 40 messages)"));
    }

    /// The parts of an outline: whole while it fits, both ends in full, a line for each between them, and always near its room.
    #[test]
    fn an_outline_has_both_ends_and_a_line_for_each_between() {
        let xs = |n: usize, asked: usize, answer: usize| -> Vec<Exchange> {
            (1..=n).map(|i| Exchange { asked: format!("question {i} {}", "x".repeat(asked)), answer: format!("answer {i}\n{}", "y".repeat(answer)), ended: Some("finished"), ..Default::default() }).collect()
        };
        assert_eq!(outline(&xs(3, 5, 5), 0, 6_000), body(&xs(3, 5, 5), 0, 6_000));
        assert_eq!(outline(&[], 0, 6_000), "(no messages were recorded)\n");
        let t = outline(&xs(26, 40, 600), 0, 6_000);
        assert!(t.starts_with("Message 1\nUser: question 1 ") && t.trim_end().ends_with("It finished.") && t.contains("\nMessage 26\nUser: question 26 ") && t.contains("\nMessage 25\n"), "{t}");
        assert!((2..=24).all(|i| t.contains(&format!("\n{i}. question {i} xxx")) && t.contains(&format!("-> answer {i} yyy"))) && !t.contains("\n25. "), "{t}");
        for (n, asked, answer, room) in [(1, 9_000, 9_000, 6_000), (2, 1_400, 9_000, 6_000), (3, 1_400, 9_000, 6_000), (26, 1_400, 9_000, 6_000), (400, 1_400, 9_000, 6_000), (400, 5, 5, 6_000), (30, 1_400, 9_000, 1_500), (2, 900, 900, 1_500)] {
            for from in [0, n / 2] {
                let t = outline(&xs(n, asked, answer), from, room);
                let size = t.chars().count();
                assert!((room / 2..room + 400).contains(&size) || from > 0 && size < room + 400, "{n} from {from} in {room}: {size}");
                assert!(t.contains(&format!("Message {n}\nUser: question {n} ")), "how it ended is never left out: {t}");
            }
        }
        // more than there are lines for: which ones are missing is said
        let t = outline(&xs(400, 5, 5), 0, 6_000);
        let listed: Vec<usize> = t.lines().filter_map(|l| l.split_once(". question ")).map(|(n, _)| n.parse().unwrap()).collect();
        let gone: usize = t.split_once("(Messages 2 to ").unwrap().1.split_once(':').unwrap().0.parse().unwrap();
        let whole = t.split("\nMessage ").nth(1).unwrap().split('\n').next().unwrap().parse::<usize>().unwrap();
        assert_eq!((listed[0], *listed.last().unwrap()), (gone + 1, whole - 1), "{t}");
        assert!(listed.windows(2).all(|w| w[1] == w[0] + 1) && listed.len() >= 50);
        assert_eq!((start("a\n b  c", 9), start("日本語です", 3), start("", 3)), ("a b c".into(), "日本語…".into(), String::new()));
    }

    #[test]
    fn a_cut_says_how_much_it_left_out() {
        let long = "a".repeat(100) + &"b".repeat(100);
        let c = cut(&long, 30);
        assert!(c.starts_with(&"a".repeat(20)) && c.ends_with(&"b".repeat(10)) && c.contains("[…170 characters left out…]"), "{c}");
        assert_eq!(cut(" short ", 30), "short");
    }

    #[test]
    fn its_card_comes_under_the_message_in_the_view() {
        let s = played(&[json!({"type": "harness_user", "text": "go on"}), json!({"type": "harness_earlier", "id": "s-1", "title": "fix the login", "text": "x".repeat(4001)})]);
        let v = s.view();
        assert_eq!(v["blocks"][0]["kind"], "prompt");
        assert_eq!((v["blocks"][1]["kind"].as_str(), v["blocks"][1]["title"].as_str(), v["blocks"][1]["tokens"].as_u64()), (Some("earlier"), Some("fix the login"), Some(1001)));
        // a summary of a conversation that picked one of its own: the card is not one of its messages
        assert_eq!(exchanges(&s).len(), 1);
    }

    #[test]
    fn the_message_follows_the_summary() {
        let r = Recap { id: "s1".into(), title: "t".into(), text: "SUMMARY".into(), ..Default::default() };
        assert_eq!(with_recap(&r, "go on"), "SUMMARY\n\nThe user's message:\ngo on");
    }

    /// TAZUNA_EARLIER_TOOL unset: the summary and the tool; `off` the summary alone, `pointer` the brief.
    #[test]
    fn the_summary_and_the_tool_by_default() {
        assert_eq!(Lookup::parse(""), Lookup::With);
        assert_eq!(Lookup::parse("1"), Lookup::With);
        assert_eq!(Lookup::parse(" off "), Lookup::Off);
        assert_eq!(Lookup::parse("0"), Lookup::Off);
        assert_eq!(Lookup::parse("pointer"), Lookup::Only);
        assert_eq!(Lookup::default(), Lookup::With);
    }

    /// TAZUNA_EARLIER_TOOL: the tool's hint after the summary, or the brief instead, only where the agent has the tool.
    #[test]
    fn what_goes_depends_on_the_lookup_and_the_tool() {
        let r = Recap { id: "s1".into(), title: "t".into(), text: "SUMMARY".into(), brief: "BRIEF".into(), ..Default::default() };
        assert_eq!(r.sent(Lookup::Off, true).text, "SUMMARY");
        assert_eq!(r.sent(Lookup::With, true).text, format!("SUMMARY\n{TOOL_HINT}"));
        assert_eq!(r.sent(Lookup::Only, true).text, "BRIEF");
        for l in [Lookup::With, Lookup::Only] {
            assert_eq!(r.sent(l, false).text, "SUMMARY", "{l:?} without the tool: the summary as before");
        }
        let no_brief = Recap { brief: String::new(), ..r.clone() };
        assert_eq!(no_brief.sent(Lookup::Only, true).text, format!("SUMMARY\n{TOOL_HINT}"));
        assert_eq!((r.sent(Lookup::Only, true).id, r.sent(Lookup::Only, true).title), (r.id.clone(), r.title.clone()));
    }

    fn worked() -> Session {
        played(&[
            json!({"type": "harness_user", "text": "why is refund rounding off?\nit fails on CI"}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Running the tests."}, {"type": "tool_use", "id": "t1", "name": "mcp__lean__bash", "input": {"command": "pytest -q"}}]}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": format!("FAILED test_refund_rounding seed=81731\n{}", "noise ".repeat(800))}]}}),
            json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t2", "name": "Edit", "input": {"file_path": "billing/refund.py", "old_string": "round(x)", "new_string": "quantize(x)"}}]}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t2", "content": "ok"}]}}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Fixed: banker's rounding."}]}}),
            json!({"type": "result", "subtype": "success", "is_error": false, "duration_ms": 1000, "num_turns": 3, "total_cost_usd": 0.01, "result": "Fixed: banker's rounding.", "usage": {}}),
            json!({"type": "harness_user", "text": "and the docs?"}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Updated."}]}}),
            json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "duration_ms": 1000, "num_turns": 1, "total_cost_usd": 0.01, "result": "", "usage": {}}),
        ])
    }

    /// The tool without a number: one line a message, numbered as the summary numbers them.
    #[test]
    fn the_index_lists_each_message_on_a_line() {
        let t = index(&worked());
        assert!(t.starts_with("2 messages; give `message` N for one in full.\n"), "{t}");
        assert!(t.contains("1. why is refund rounding off? it fails on CI (1 file changed, 1 command)\n"), "one line, and what came of it: {t}");
        assert!(t.contains("2. and the docs? (did not finish, or is still running)\n"), "{t}");
        assert_eq!(index(&Session::new("", "")), "(no messages were recorded)");
    }

    /// The tool with a number: every step with its output, the words between them and the whole answer.
    #[test]
    fn a_message_in_full_has_its_steps_and_their_output() {
        let s = worked();
        let t = message(&s, 1).unwrap();
        assert!(t.starts_with("Message 1 of 2\nUser: why is refund rounding off?\nit fails on CI\n"), "{t}");
        assert!(t.contains("Assistant: Running the tests.") && t.contains("Assistant: Fixed: banker's rounding."), "{t}");
        assert!(t.contains("Step: ran `pytest -q`\nOutput: FAILED test_refund_rounding seed=81731"), "the output that no summary has: {t}");
        assert!(t.contains("characters left out…]"), "a long output is cut: {t}");
        assert!(t.contains("Step: Edit billing/refund.py\nInput: {\"new_string\":\"quantize(x)\",\"old_string\":\"round(x)\"}\nOutput: ok"), "{t}");
        assert!(t.contains("It finished.") && !t.contains("and the docs?"), "{t}");
        assert!(message(&s, 2).unwrap().contains("It did not finish, or is still running."));
        for n in [0, 3] {
            assert_eq!(message(&s, n).unwrap_err(), format!("no message {n}: the conversation has 2 (1 to 2)"));
        }
    }

    #[test]
    fn the_brief_names_the_conversation_and_the_tool() {
        let t = brief(&worked(), "refund rounding", "2d ago", "");
        assert!(t.starts_with("The user picked an earlier conversation of this project for this message: “refund rounding” (2d ago, 2 messages)."), "{t}");
        assert!(t.contains("the `earlier` tool") && !t.contains("<earlier-conversation>"), "{t}");
    }
}
