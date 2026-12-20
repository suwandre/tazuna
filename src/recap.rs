//! An earlier conversation's summary for a new message (the desktop's `@` and "Continue from…", the terminal's `c` in
//! /resume): built from its replayed recordings with no model call. Its messages, the final answers, the files changed
//! and the commands run, and how it ended. It goes once, in front of the message it was picked for, and is shown there as
//! a card, so the user sees what was sent. In a chat it also goes in front of each message handed to the agent while the
//! chat's conversation holds it (live.rs `handed_text`): the agent's conversation is its own. Nothing goes without being
//! picked: every conversation still starts clean (ROADMAP: always-on memory layers cost 1.2 judge points).

use crate::session::{Block, Session};

/// The summary picked for a message: the conversation it is from (any of its session ids), its title, and the text sent.
#[derive(Clone, Debug, PartialEq)]
pub struct Recap {
    pub id: String,
    pub title: String,
    pub text: String,
}

/// The whole summary at most, in characters (some 4,000 tokens); past it the messages in the middle are left out.
const ROOM: usize = 16_000;
const ASKED: usize = 1_500;
const ANSWER: usize = 2_500;
const COMMANDS: usize = 8;
const FILES: usize = 20;

/// One message of the earlier conversation, and what came of it.
#[derive(Default)]
struct Exchange {
    asked: String,
    answer: String,
    files: Vec<String>,
    commands: Vec<String>,
    ended: Option<&'static str>,
    error: Option<String>,
}

impl Exchange {
    fn text(&self, n: usize) -> String {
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
    matches!(t.name.strip_prefix("mcp__lean__").unwrap_or(&t.name), "Bash" | "bash")
        .then(|| t.input["command"].as_str().map(|c| c.lines().next().unwrap_or_default().trim().to_string()))
        .flatten().filter(|c| !c.is_empty())
}

fn exchanges(s: &Session) -> Vec<Exchange> {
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
                x.ended = Some(if d.stopped { "was stopped by the user" } else if d.ok { "finished" } else { "did not finish" });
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

/// The summary of a replayed conversation: `title` and `when` (e.g. "2d ago") as the lists show it, `model` the one it
/// ran on last.
pub fn summary(s: &Session, title: &str, when: &str, model: &str) -> String {
    let xs = exchanges(s);
    let texts: Vec<String> = xs.iter().enumerate().map(|(i, x)| x.text(i + 1)).collect();
    // the first message (what it was about) and the latest ones that fit
    let mut keep = vec![false; texts.len()];
    let mut room = ROOM;
    for i in std::iter::once(0).chain((1..texts.len()).rev()) {
        let Some(t) = texts.get(i) else { break };
        let n = t.chars().count();
        if n > room && i != 0 {
            break;
        }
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
    if xs.is_empty() {
        body = "(no messages were recorded)\n".into();
    }
    let on = if model.is_empty() { String::new() } else { format!(", on {}", crate::ui::model_short(model)) };
    format!("The user picked an earlier conversation of this project for this message: “{}” ({when}{on}, {} message{}). \
        tazuna wrote this summary from its saved messages; it is not in your history. Use it as background, and check the \
        code before you rely on it: things may have changed since.\n\n<earlier-conversation>\n{}</earlier-conversation>",
        title.trim(), xs.len(), if xs.len() == 1 { "" } else { "s" }, body)
}

/// What the model gets: the summary, then the user's message.
pub fn with_recap(recap: &Recap, text: &str) -> String {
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
        let t = summary(&s, "fix the login", "2d ago", "");
        assert!(t.contains("“fix the login” (2d ago, 1 message)"), "{t}");
        assert!(t.contains("User: fix the login\nAnswer: Fixed: the token was read twice.\n"), "the last answer, not the words between steps: {t}");
        assert!(!t.contains("Looking."), "{t}");
        assert!(t.contains("Commands run: `cargo test`"), "{t}");
        assert!(t.contains("It finished."), "{t}");
        assert!(t.ends_with("</earlier-conversation>"));
    }

    #[test]
    fn a_long_conversation_keeps_its_first_and_latest_messages() {
        let mut events = vec![];
        for i in 0..40 {
            events.push(json!({"type": "harness_user", "text": format!("question {i} {}", "x".repeat(1400))}));
            events.push(json!({"type": "assistant", "message": {"content": [{"type": "text", "text": format!("answer {i}")}]}}));
        }
        let t = summary(&played(&events), "long", "now", "");
        assert!(t.chars().count() < ROOM + 1_000, "{}", t.chars().count());
        assert!(t.contains("User: question 0 ") && t.contains("User: question 39 "));
        assert!(!t.contains("User: question 1 ") && t.contains("messages in between left out"));
        assert!(t.contains("(now, 40 messages)"));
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
        let r = Recap { id: "s1".into(), title: "t".into(), text: "SUMMARY".into() };
        assert_eq!(with_recap(&r, "go on"), "SUMMARY\n\nThe user's message:\ngo on");
    }
}
