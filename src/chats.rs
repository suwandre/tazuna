//! A chat named in a message by its ID ("as in chat k7m2p"): copied from the chat's menu, `/id` or `/resume`. The ID is what
//! the `earlier` tool calls a conversation (recall.rs `handle`), so it means one chat whatever its title says.
//!
//! What goes to the model is what a picked conversation sends (recap.rs): a summary made without a model call, in front of the
//! message, and for what it leaves out the `earlier` tool with that ID. Measured for picks (0.9.0): the tool alone missed facts
//! of real conversations, with the summary none was missed. A chat of any project, as many as a message names; one this
//! conversation has been given already goes no second time, only what was said in it since. A message without an ID costs
//! nothing, and an agent sees no other chat by it: an ID cannot be guessed.

use crate::recap::{self, ROOM, Recap};
use crate::{Earlier, recall::{first_id, handle}, runlog};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

/// A chat a message names, as its card and the recordings keep it. `messages`: how many of its messages have gone to the model
/// with this one or before it, those still being answered left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chat {
    pub handle: String,
    pub id: String,
    pub title: String,
    pub messages: usize,
}

impl Chat {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({"handle": self.handle, "id": self.id, "title": self.title, "messages": self.messages})
    }

    /// The chats an event or a view lists.
    pub fn all(v: &serde_json::Value) -> Vec<Chat> {
        let s = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
        v.as_array().into_iter().flatten().map(|c| Chat { handle: s(&c["handle"]), id: s(&c["id"]), title: s(&c["title"]), messages: c["messages"].as_u64().unwrap_or(0) as usize }).collect()
    }
}

/// At most this many of one message's chats go as summaries; the rest are named.
const MOST: usize = 8;

/// What may be an ID in a text, each once, in order (`places`).
pub fn named_in(text: &str) -> Vec<String> {
    let mut out = vec![];
    for (_, id, _) in places(text) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// Where a text may name a chat, the ID in lower case, and whether "chat" stands before it. After "chat" or "conversation" any that could be one; alone it needs a
/// digit (else it is a word) and stands in no path, address or file name. Which of them are chats, `find` says. The window's
/// box and messages follow the same rule (desktop/src/lib/chats.tsx `chatsIn`).
fn places(text: &str) -> Vec<(std::ops::Range<usize>, String, bool)> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let (mut out, mut said) = (vec![], None); // `said`: where the word before began, if it was "chat"
    let mut at = 0;
    while let Some(i) = text[at..].find(word).map(|i| at + i) {
        let end = text[i..].find(|c| !word(c)).map_or(text.len(), |n| i + n);
        let (gap, w) = (&text[at..i], &text[i..end]);
        let bracket = gap.ends_with('[');
        let gap = if bracket { &gap[..gap.len() - 1] } else { gap };
        let named = said.filter(|_| !gap.is_empty() && gap.chars().all(|c| matches!(c, ' ' | '\u{a0}')));
        if w.len() == 5 && w.bytes().all(|b| crate::recall::ABC.contains(&b.to_ascii_lowercase())) {
            let before = if bracket { text[..i - 1].chars().next_back() } else { text[..i].chars().next_back() };
            let after = text[end..].strip_prefix(']').unwrap_or(&text[end..]);
            let mut next = after.chars();
            let in_name = before.is_some_and(|c| "/.#@:-\\".contains(c))
                || match next.next() { Some('/' | '-' | '\\') => true, Some('.') => next.next().is_some_and(word), _ => false };
            if named.is_some() || (!in_name && w.bytes().any(|b| b.is_ascii_digit())) {
                // (a bracket with no other one is the sentence's)
                let closed = bracket && text[end..].starts_with(']');
                out.push((named.unwrap_or(if closed { i - 1 } else { i })..end + usize::from(closed), w.to_ascii_lowercase(), named.is_some()));
            }
        }
        said = (w.eq_ignore_ascii_case("chat") || w.eq_ignore_ascii_case("conversation")).then_some(i);
        at = end;
    }
    out
}

/// What the terminal shows for a chat's ID, by the chats looked up so far: "chat “Fix the retry loop”". None: there was none at
/// that time.
static KNOWN: Mutex<BTreeMap<String, (Option<&'static str>, Instant)>> = Mutex::new(BTreeMap::new());

fn known() -> std::sync::MutexGuard<'static, BTreeMap<String, (Option<&'static str>, Instant)>> {
    KNOWN.lock().unwrap_or_else(|e| e.into_inner())
}

/// This ID is the chat with this title.
pub fn know(handle: &str, title: &str) {
    // (a backtick would end the style it is shown in)
    let label = format!("chat “{}”", short(&title.replace('`', "'")));
    let mut all = known();
    if all.get(handle).is_none_or(|k| k.0 != Some(label.as_str())) {
        // ponytail: kept for good, some 60 bytes for each chat a message names
        all.insert(handle.into(), (Some(Box::leak(label.into_boxed_str())), Instant::now()));
    }
}

/// Where a message names a chat whose title is known, and how it is shown there.
pub fn shown_in(text: &str) -> Vec<(std::ops::Range<usize>, &'static str)> {
    let all = known();
    if all.is_empty() || text.len() > LONG {
        return vec![];
    }
    places(text).into_iter().filter_map(|(at, id, _)| Some((at, all.get(&id)?.0?))).collect()
}

/// A message's words as a title: the chats it names by their titles (`names`: runlog.rs), not by IDs that say nothing in a list.
pub fn titled(text: &str, names: &[(String, String)]) -> String {
    let mut out = text.to_string();
    if !names.is_empty() {
        for (at, id, _) in places(text).into_iter().rev() {
            if let Some((_, t)) = names.iter().find(|(h, _)| *h == id) {
                out.replace_range(at, &format!("“{}”", short(t)));
            }
        }
    }
    out
}

fn short(title: &str) -> String {
    let t = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > 36 { t.chars().take(35).collect::<String>().trim_end().to_string() + "…" } else { t }
}

/// A text this long is a paste, not read for IDs at each key.
const LONG: usize = 200_000;

/// The IDs in a message being written that were not looked up yet, or were no chat's a while ago.
pub fn unknown_in(text: &str) -> Vec<String> {
    if text.len() > LONG {
        return vec![];
    }
    let (ids, all) = (named_in(text), known());
    ids.into_iter().filter(|id| all.get(id).is_none_or(|k| k.0.is_none() && k.1.elapsed().as_secs() > 5)).collect()
}

/// Looks these up for `shown_in`.
pub fn learn(base: &Path, ids: &[String], cwd: &Path) {
    let found = find(base, ids, cwd);
    found.iter().for_each(|f| know(&f.handle, &title(&f.e)));
    let mut all = known();
    for id in ids.iter().filter(|id| !found.iter().any(|f| f.handle == **id)) {
        all.insert(id.clone(), (None, Instant::now()));
    }
}

/// An ID after the word "chat" that no chat of this computer has: said while the message is written.
pub fn missing_in(text: &str) -> Option<String> {
    let all = known();
    if all.is_empty() || text.len() > LONG {
        return None;
    }
    places(text).into_iter().find(|(_, id, named)| *named && id.bytes().any(|b| b.is_ascii_digit()) && id.bytes().any(|b| b.is_ascii_alphabetic()) && all.get(id).is_some_and(|k| k.0.is_none())).map(|p| p.1)
}

/// The chat whose ID this is ("k7m2p", "chat k7m2p"), for `--resume` and `/resume`.
pub fn one(base: &Path, text: &str, cwd: &Path) -> Option<Found> {
    let ids = match text.trim() { t if t.len() == 5 => named_in(&format!("chat {t}")), t => named_in(t) };
    find(base, &ids, cwd).into_iter().next().filter(|_| ids.len() == 1)
}

/// A chat found by its ID, and the folder it is of.
pub struct Found {
    pub handle: String,
    pub e: Earlier,
    pub folder: PathBuf,
}

/// The chats with these IDs, in their order, of any folder and also one taken off the lists; an ID no chat has is left out. Two
/// chats with one ID (one in 33 million for any two): that of `cwd`, else the one used last.
pub fn find(base: &Path, ids: &[String], cwd: &Path) -> Vec<Found> {
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    if wanted.is_empty() {
        return vec![];
    }
    // the folders their first sessions ran in, or were moved to
    let names = crate::conversation_names(base);
    let (mut known, mut folders): (HashSet<String>, Vec<PathBuf>) = Default::default();
    for r in runlog::rows::<runlog::Row>(&base.join("runs.jsonl")) {
        let (Some(sid), Some(ran)) = (r.meta.session_id, r.meta.cwd) else { continue };
        if wanted.contains(handle(&sid).as_str()) && !known.contains(&sid) {
            let folder = crate::session_folder(Path::new(names[&sid]["folder"].as_str().unwrap_or(&ran)));
            if !folders.contains(&folder) {
                folders.push(folder);
            }
            known.insert(sid);
        }
    }
    let here = crate::session_folder(cwd);
    let mut found: HashMap<String, Found> = HashMap::new();
    for removed in [false, true] {
        // (most often all are found in the lists: the log is read again only for one that is in none)
        if folders.is_empty() || (removed && found.len() == wanted.len()) {
            break;
        }
        for (folder, list) in crate::sessions_by_folder(base, &folders, removed) {
            for e in list {
                let h = handle(first_id(&e));
                let rank = |f: &Path, e: &Earlier| (f == here, e.last_at);
                if wanted.contains(h.as_str()) && found.get(&h).is_none_or(|f| rank(folder, &e) > rank(&f.folder, &f.e)) {
                    found.insert(h.clone(), Found { handle: h, e, folder: folder.to_path_buf() });
                }
            }
        }
    }
    ids.iter().filter_map(|h| found.remove(h)).collect()
}

/// These chats as the window's lists have theirs, with their folder: for one that stands in none of them.
pub fn reply(base: &Path, ids: &[String], cwd: &Path) -> Vec<serde_json::Value> {
    find(base, ids, cwd).iter().map(|f| serde_json::json!({"handle": f.handle, "id": f.e.id, "first": crate::opening(&f.e.first), "named": f.e.named, "last_at": f.e.last_at, "model": f.e.model, "dir": crate::platform::plain(&f.folder)})).collect()
}

/// Whether a message names a chat of this computer.
pub fn any_in(text: &str, cwd: &Path) -> bool {
    let ids = named_in(text);
    !ids.is_empty() && crate::labels::dir().is_ok_and(|base| !find(&base, &ids, cwd).is_empty())
}

fn title(e: &Earlier) -> String {
    // (a picture that came along is not its name: its path, cut short, took the end of a title that names this one with it)
    let first = if e.named { &e.first } else { crate::phone::host::without_files(&e.first) };
    first.lines().next().unwrap_or_default().trim().chars().take(120).collect()
}

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// What a named chat may take, in characters (some 2,000 tokens), where the `earlier` tool reads the rest. Without the tool:
/// `ROOM`, as for a picked one.
const LEAN: usize = 6_000;

/// Room for twice `most` characters shared out: each gets what it needs, `most` at most, and what a short one leaves goes to
/// the others.
fn shares(needs: &[usize], most: usize) -> Vec<usize> {
    let total = 2 * most;
    let mut by: Vec<usize> = (0..needs.len()).collect();
    by.sort_by_key(|&i| needs[i]);
    let (mut out, mut left) = (vec![0; needs.len()], total);
    for (done, &i) in by.iter().enumerate() {
        out[i] = needs[i].min(left / (needs.len() - done)).min(most);
        left -= out[i];
    }
    out
}

/// What goes with a message in `cwd` that names the chats `ids`: none where no chat has one of them, or the conversation holds
/// all that was said there. `here`: the sessions of the conversation it is said in. `held`: how many messages of a chat it was
/// given before. `chat`: it has no tools and no code (recap.rs `summary`). `tool`: the agent can look any up (recall.rs).
pub fn tell(base: &Path, cwd: &Path, ids: &[String], here: &[&str], held: impl Fn(&str) -> Option<usize>, chat: bool, tool: bool) -> Option<Recap> {
    struct Told { f: Found, xs: Vec<recap::Exchange>, from: usize }
    let mut found = find(base, ids, cwd);
    found.retain(|f| !f.e.ids.iter().any(|i| here.contains(&i.as_str())));
    let rest = found.split_off(found.len().min(MOST));
    let told: Vec<Told> = found.into_iter().filter_map(|f| {
        let (xs, from) = (recap::exchanges(&crate::replayed(&f.e)), held(&f.handle).unwrap_or(0));
        (from == 0 || xs.len() > from).then_some(Told { f, xs, from })
    }).collect();
    if told.is_empty() && rest.is_empty() {
        return None;
    }
    let place = crate::session_folder(cwd);
    let line = |f: &Found, n: Option<usize>, from: usize| {
        let mut what = vec![f.e.ago()];
        if !f.e.model.is_empty() {
            what.push(format!("on {}", crate::ui::model_short(&f.e.model)));
        }
        what.extend(n.map(|n| count(n, "message")));
        // (a plain chat has no folder worth a word: it ran in the home folder)
        if f.folder != place && crate::platform::home().is_none_or(|h| crate::session_folder(&h) != f.folder) {
            what.push(format!("in another project: its files are in {}", crate::platform::plain(&f.folder)));
        }
        format!("chat {}: “{}” ({}){}", f.handle, title(&f.e), what.join(", "), if from > 0 { format!(". You have its first {}; what was said since is below", count(from, "message")) } else { String::new() })
    };
    let lines: Vec<String> = told.iter().map(|t| line(&t.f, Some(t.xs.len()), t.from)).chain(rest.iter().map(|f| line(f, None, 0))).collect();
    let one = lines.len() == 1;
    let mut text = if one { format!("The user's message names another conversation by its ID, {}.", lines[0]) } else { format!("The user's message names other conversations by their IDs:\n- {}\n", lines.join("\n- ")) };
    let (these, its, they, them) = if one { ("this summary", "its", "it is", "it") } else { ("these summaries", "their", "they are", "them") };
    text += &if chat {
        format!("{}tazuna wrote {these} from {its} saved messages (long answers shortened, command output left out); {they} not in your history. Use {them} for your answer. If a detail that matters is missing, say so: it can be looked up.", if one { " " } else { "" })
    } else {
        format!("{}tazuna wrote {these} from {its} saved messages; {they} not in your history. Use {them} as background, and check the code before you rely on {them}: things may have changed since.", if one { " " } else { "" })
    };
    let needs: Vec<usize> = told.iter().map(|t| t.xs[t.from.min(t.xs.len())..].iter().enumerate().map(|(i, x)| x.text(t.from + i + 1).chars().count()).sum()).collect();
    let write = if tool { recap::outline } else { recap::body };
    for (t, room) in told.iter().zip(shares(&needs, if tool { LEAN } else { ROOM })) {
        text += &format!("\n\n<earlier-conversation id=\"{}\">\n{}</earlier-conversation>", t.f.handle, write(&t.xs, t.from, room));
    }
    if tool {
        let names: Vec<&str> = told.iter().map(|t| t.f.handle.as_str()).chain(rest.iter().map(|f| f.handle.as_str())).collect();
        text += &format!("\nMore of {them}: the `earlier` tool with conversation {} and either query (words: the places that have them, short) or message (a number: that one in full, each step with its output, often long).", names.join(" or "));
    }
    // (a reply still under way is not all there yet: it goes again with the chat's next mention)
    let chats: Vec<Chat> = told.iter().map(|t| Chat { handle: t.f.handle.clone(), id: t.f.e.id.clone(), title: title(&t.f.e), messages: t.xs.iter().rposition(recap::Exchange::over).map_or(0, |i| i + 1) })
        .chain(rest.iter().map(|f| Chat { handle: f.handle.clone(), id: f.e.id.clone(), title: title(&f.e), messages: 0 })).collect();
    Some(Recap { id: chats[0].id.clone(), title: chats[0].title.clone(), text, chats, ..Default::default() })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// A conversation in `folder`'s list, in the log of `base`: these messages and answers, after those it has. The latest is
    /// two hours old.
    pub fn talk(base: &Path, folder: &Path, id: &str, said: &[(&str, &str)]) {
        use std::io::Write;
        let log = base.join("runs.jsonl");
        let n = std::fs::read_to_string(&log).unwrap_or_default().lines().count();
        let rec = base.join(format!("{}-{n}.jsonl", crate::session::unix_now() - 7_200));
        let mut e = vec![json!({"type": "system", "subtype": "init", "session_id": id, "model": "claude-opus-5-5"})];
        for (q, a) in said {
            e.push(json!({"type": "harness_user", "text": q}));
            if !a.is_empty() {
                e.extend([json!({"type": "assistant", "message": {"content": [{"type": "text", "text": a}]}}), json!({"type": "result", "subtype": "success", "is_error": false, "result": a, "total_cost_usd": 0.01, "session_id": id})]);
            }
        }
        std::fs::write(&rec, e.iter().enumerate().map(|(i, e)| json!({"t": i * 1000, "e": e}).to_string() + "\n").collect::<String>()).unwrap();
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap();
        for (q, _) in said {
            writeln!(f, "{}", json!({"prompt": q, "ts": crate::session::unix_now() - 7_200, "meta": {"session_id": id, "cwd": folder, "recording": rec, "model": "claude-opus-5-5"}})).unwrap();
        }
    }

    fn store(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("tazuna-chats-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&base).ok();
        let (here, there) = (base.join("here"), base.join("there"));
        [&here, &there].iter().for_each(|d| std::fs::create_dir_all(d).unwrap());
        (base, here, there)
    }

    fn told(base: &Path, cwd: &Path, text: &str) -> Option<Recap> {
        tell(base, cwd, &named_in(text), &[], |_| None, false, true)
    }

    /// A list says the title of a chat that a message names, not its ID; a line that has none, or something else there, is as before.
    #[test]
    fn a_title_names_the_chat_and_not_its_id() {
        let names = [("k7m2p".to_string(), "Fix the retry loop, and then the tests of it too".to_string()), ("9xw3t".into(), "Refund".into())];
        assert_eq!(titled("Do it as in chat K7M2P and [9xw3t], not q8w3z", &names), "Do it as in “Fix the retry loop, and then the te…” and “Refund”, not q8w3z");
        assert_eq!((titled("chat k7m2p", &[]), titled("again", &names)), ("chat k7m2p".into(), "again".into()));
        let (base, here, _) = store("in-titles");
        let row = |id: &str, names: Value| json!({"prompt": "Do it as in chat 9xw3t", "ts": 5, "names": names, "meta": {"session_id": id, "cwd": here}}).to_string() + "\n";
        std::fs::write(base.join("runs.jsonl"), row("a", json!([["9xw3t", "Refund"]])) + &row("b", Value::Null) + &row("c", json!("odd")) + &row("d", json!([["9xw3t"], 3]))).unwrap();
        let mut got: Vec<(String, String)> = crate::sessions_of(&base, &here).into_iter().map(|e| (e.id, e.first)).collect();
        got.sort();
        assert_eq!(got.iter().map(|g| g.1.as_str()).collect::<Vec<_>>(), ["Do it as in “Refund”", "Do it as in chat 9xw3t", "Do it as in chat 9xw3t", "Do it as in chat 9xw3t"]);
        // one whose first message carried a picture: a name without it, whole in the title of the one that names it
        for (id, first, name) in [("s-pic", "Why is this red? \"/x/shots of today/a long name of a picture.png\" \"/x/notes.txt\"", "Why is this red?"), ("s-only", "\"/x/shot.png\"", "shot.png")] {
            talk(&base, &here, id, &[(first, "It is not.")]);
            let t = title(&find(&base, &[handle(id)], &here)[0].e);
            assert_eq!((t.as_str(), titled(&format!("as in chat {}", handle(id)), &[(handle(id), t.clone())])), (name, format!("as in “{name}”")));
        }
        std::fs::remove_dir_all(&base).ok();
    }

    /// The rule the window's box and messages follow too (desktop/src/lib/chats.tsx `demo`).
    #[test]
    fn what_may_be_an_id() {
        for (text, want) in [
            ("as in chat k7m2p.", "k7m2p"), ("Chat K7M2P and 9xw3t", "k7m2p 9xw3t"), ("see [k7m2p] (and [9xw3t)", "k7m2p 9xw3t"), ("chat [k7m2p]", "k7m2p"), ("conversation k7m2p", "k7m2p"),
            ("chat\u{a0}abcde", "abcde"), ("do it again", ""), ("chat again", "again"), ("chat about it", ""), ("chat style", ""), ("chat\nagain", ""), ("chat, again", ""),
            ("src/k7m2p.ts a-k7m2p k7m2p.rs https://x.y/k7m2p #k7m2p xk7m2p k7m2p/x k7m2p-x C:\\k7m2p k7m2p\\x", ""), ("k7m2p: that one, k7m2p?", "k7m2p"), ("chat k7m2p/chat 9xw3t.Then", "k7m2p 9xw3t"),
            ("asinchat k7m2p", "k7m2p"), ("chat k7m2pq", ""), ("chat k7m2", ""), ("chat k7m2o", ""), ("ünchat abcde", ""), ("日本 chat k7m2p 日本", "k7m2p"), ("", ""),
        ] {
            assert_eq!(named_in(text).join(" "), want, "{text}");
        }
    }

    /// A chat of this project and one of another, in one text: which they are, where the other's files are, and what the tool
    /// calls them. An ID no chat has, and this conversation's own, bring nothing.
    #[test]
    fn a_message_brings_the_chats_it_names() {
        let (base, here, there) = store("tell");
        talk(&base, &here, "s-1", &[("fix the login\nplease", "It redirects now."), ("thanks", "Any time.")]);
        talk(&base, &there, "s-2", &[("why is the refund off?", "Banker's rounding.")]);
        let (a, b) = (handle("s-1"), handle("s-2"));
        let one = told(&base, &here, &format!("as in chat {a}")).unwrap();
        assert!(one.text.starts_with(&format!("The user's message names another conversation by its ID, chat {a}: “fix the login” (2h ago, on Opus 5.5, 2 messages). tazuna wrote this summary")), "{}", one.text);
        assert!(one.text.contains(&format!("<earlier-conversation id=\"{a}\">\nMessage 1\nUser: fix the login")) && one.text.contains(&format!("\nMore of it: the `earlier` tool with conversation {a} and either query (words: ")) && one.text.ends_with("often long).") && !one.text.contains("project"), "{}", one.text);
        assert_eq!(one.chats, [Chat { handle: a.clone(), id: "s-1".into(), title: "fix the login".into(), messages: 2 }]);
        let both = told(&base, &here, &format!("chat {b} like {a} or chat {b}, not chat 22222")).unwrap();
        assert!(both.text.contains(&format!("\n- chat {b}: “why is the refund off?” (2h ago, on Opus 5.5, 1 message, in another project: its files are in {})\n- chat {a}: ", crate::platform::plain(&there.canonicalize().unwrap()))), "{}", both.text);
        assert!(both.text.find("Banker's").unwrap() < both.text.find("It redirects now.").unwrap() && both.text.contains(&format!("\nMore of them: the `earlier` tool with conversation {b} or {a} and either query")));
        assert_eq!(both.chats.iter().map(|c| c.handle.as_str()).collect::<Vec<_>>(), [&b, &a]);
        assert!(told(&base, &here, "chat 22222").is_none() && told(&base, &here, "chat about it").is_none());
        // its own, by any of its sessions; without the tool nothing is said of it
        let ids = [a.clone()];
        assert!(tell(&base, &here, &ids, &["s-1"], |_| None, false, true).is_none());
        assert!(!tell(&base, &here, &ids, &[], |_| None, true, false).unwrap().text.contains("`earlier` tool"));
        // held: nothing, or what came since (its last reply was still running: that message again)
        assert!(tell(&base, &here, &ids, &[], |_| Some(2), false, true).is_none());
        talk(&base, &here, "s-1", &[("and the logout?", "")]);
        let since = tell(&base, &here, &ids, &[], |_| Some(2), false, true).unwrap();
        assert!(since.text.contains("3 messages). You have its first 2 messages; what was said since is below.") && since.text.contains("Message 3\nUser: and the logout?") && !since.text.contains("Message 1\n"), "{}", since.text);
        assert_eq!(since.chats[0].messages, 2, "its reply is not there yet");
        std::fs::remove_dir_all(&base).ok();
    }

    /// Taken off the lists, moved to another folder, gone on in a later session, or two with one ID: still the right one.
    #[test]
    fn a_chat_is_found_wherever_it_is() {
        let (base, here, there) = store("find");
        for (id, folder) in [("s-1", &here), ("s-2", &there), ("s-3", &there)] {
            talk(&base, folder, id, &[(id, "Done.")]);
        }
        let ids: Vec<String> = ["s-3", "s-1", "s-2"].iter().map(|i| handle(i)).chain(["22222".into()]).collect();
        let got = |cwd: &Path| find(&base, &ids, cwd).into_iter().map(|f| (f.e.id, f.folder.file_name().unwrap().to_string_lossy().into_owned())).collect::<Vec<_>>();
        let want = |a: &str, b: &str, c: &str| vec![("s-3".to_string(), a.to_string()), ("s-1".into(), b.into()), ("s-2".into(), c.into())];
        assert_eq!(got(&here), want("there", "here", "there"));
        std::fs::write(base.join("conversations.json"), json!({"s-1": {"hidden": true, "title": "Mine"}, "s-2": {"folder": here}}).to_string()).unwrap();
        assert_eq!(got(&here), want("there", "here", "here"));
        assert_eq!(title(&find(&base, &ids[1..2], &here)[0].e), "Mine", "the name the user gave it");
        // a later session of it: the ID stays its first one's
        let rec = base.join("later.jsonl");
        std::fs::write(&rec, "").unwrap();
        let row = json!({"prompt": "go on", "ts": 5, "meta": {"session_id": "s-9", "continues": "s-3", "cwd": there, "recording": rec}});
        let log = std::fs::read_to_string(base.join("runs.jsonl")).unwrap() + &format!("{row}\nnot a line\n");
        std::fs::write(base.join("runs.jsonl"), log).unwrap();
        assert_eq!(got(&here)[0].0, "s-9");
        let row = &reply(&base, &ids, &here)[1];
        assert_eq!((&row["first"], &row["named"], &row["dir"], &row["handle"]), (&json!("Mine"), &json!(true), &json!(crate::platform::plain(&here.canonicalize().unwrap())), &json!(ids[1])));
        assert!(find(&base, &[], &here).is_empty() && find(&base.join("nowhere"), &ids, &here).is_empty());
        std::fs::remove_dir_all(&base).ok();
    }

    /// What the terminal knows of an ID: looked up once, one that no chat had a while later again; `--resume` takes it too.
    #[test]
    fn titles_are_looked_up_for_the_box() {
        let (base, here, _) = store("titles");
        talk(&base, &here, "s-title-1", &[("rename the login page", "Done.")]);
        let id = handle("s-title-1");
        let text = format!("chat {id} and chat 2z2z2");
        assert_eq!((unknown_in(&text), shown_in(&text).len(), missing_in(&text)), (vec![id.clone(), "2z2z2".into()], 0, None));
        learn(&base, &unknown_in(&text), &here);
        assert!(unknown_in(&text).is_empty());
        assert_eq!((shown_in(&text), missing_in(&text).as_deref()), (vec![(0..10, "chat “rename the login page”")], Some("2z2z2")));
        assert!(shown_in(&"x ".repeat(LONG)).is_empty() && unknown_in(&format!("{}chat 3z3z3", "x ".repeat(LONG))).is_empty(), "a long paste is not read at each key");
        for t in [id.clone(), format!("chat {id}"), id.to_uppercase()] {
            assert_eq!(one(&base, &t, &here).unwrap().e.id, "s-title-1", "{t}");
        }
        assert!(["", "s-title-1", "2z2z2", "0123456789"].iter().all(|t| one(&base, t, &here).is_none()));
        std::fs::remove_dir_all(&base).ok();
    }

    /// Two chats with one ID (found by trying): this folder's, else the one used last.
    #[test]
    fn of_two_with_one_id_the_nearer() {
        let mut seen = HashMap::new();
        let (a, b, h) = (0..).find_map(|i: u32| { let id = format!("s-{i}"); let h = handle(&id); seen.insert(h.clone(), id.clone()).map(|was| (was, id, h)) }).unwrap();
        let (base, here, there) = store("two");
        talk(&base, &here, &a, &[("mine", "Yes.")]);
        talk(&base, &there, &b, &[("theirs", "Yes.")]);
        let one = |cwd: &Path| title(&find(&base, std::slice::from_ref(&h), cwd)[0].e);
        assert_eq!((one(&here).as_str(), one(&there).as_str()), ("mine", "theirs"));
        std::fs::remove_dir_all(&base).ok();
    }

    /// Many or long chats stay in the room of two; past eight they are named and left to the tool.
    #[test]
    fn many_chats_share_the_room() {
        assert_eq!(shares(&[100, 50_000, 9_000], 16_000), [100, 16_000, 9_000]);
        assert_eq!(shares(&[50_000, 50_000, 50_000, 50_000], 16_000), [8_000; 4]);
        assert_eq!(shares(&[0], 16_000), [0]);
        assert!(shares(&[], 16_000).is_empty());
        let (base, here, _) = store("many");
        let long = "word ".repeat(400);
        let said: Vec<(&str, &str)> = (0..12).map(|_| ("go on", long.as_str())).collect();
        let ids: Vec<String> = (0..10).map(|i| { let id = format!("s-{i}"); talk(&base, &here, &id, &said); format!("chat {}", handle(&id)) }).collect();
        let r = told(&base, &here, &ids.join(", ")).unwrap();
        assert!((11_000..16_000).contains(&r.text.chars().count()), "{}", r.text.chars().count());
        assert!(r.text.contains("Message 1\n") && r.text.contains("Message 12\n") && r.text.contains("\n11. go on -> word"), "how each began and ended, and what came between");
        let whole = tell(&base, &here, &named_in(&ids.join(", ")), &[], |_| None, true, false).unwrap().text;
        assert!((30_000..36_000).contains(&whole.chars().count()) && whole.contains("(10 messages in between left out)"), "{}: more where nothing can be read on", whole.chars().count());
        assert_eq!((r.text.matches("<earlier-conversation id=").count(), r.text.matches("\n- chat ").count(), r.chats.len()), (8, 10, 10));
        assert!(r.chats[..8].iter().all(|c| c.messages == 12) && r.chats[8..].iter().all(|c| c.messages == 0), "a named one goes when it is named again");
        let v: Value = json!(r.chats.iter().map(Chat::json).collect::<Vec<_>>());
        assert_eq!(Chat::all(&v), r.chats);
        std::fs::remove_dir_all(&base).ok();
    }
}

#[cfg(test)]
mod measure {
    /// On the log of the machine it runs on, read only: `cargo test --release --features page -- --ignored named_chats_on_this_machine --nocapture`.
    /// Prints times and sizes alone, never a title.
    #[test]
    #[ignore]
    fn named_chats_on_this_machine() {
        use super::*;
        let base = crate::platform::home().unwrap().join(".local/share/tazuna");
        let mut firsts: Vec<(String, String, usize)> = vec![];
        let folders: HashSet<PathBuf> = runlog::rows::<runlog::Row>(&base.join("runs.jsonl")).filter_map(|r| r.meta.cwd).map(|c| crate::session_folder(Path::new(&c))).collect();
        let folders: Vec<PathBuf> = folders.into_iter().collect();
        for (_, list) in crate::sessions_by_folder(&base, &folders, false) {
            firsts.extend(list.iter().filter(|e| !e.recordings.is_empty()).map(|e| (handle(first_id(e)), e.id.clone(), e.recordings.iter().map(|p| crate::rec::size(p) as usize).sum())));
        }
        let all: HashSet<&str> = firsts.iter().map(|f| f.0.as_str()).collect();
        println!("{} chats in {} folders, {} IDs, {} without a digit", firsts.len(), folders.len(), all.len(), all.iter().filter(|h| !h.bytes().any(|b| b.is_ascii_digit())).count());
        let cwd = std::env::temp_dir();
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        (0..1000).for_each(|_| assert!(named_in("please look at the parser again and fix the test that fails").is_empty()));
        println!("a message without an ID: {:.4} ms", ms(t) / 1000.0);
        let one = [firsts[0].0.clone()];
        (0..3).for_each(|_| { let t = Instant::now(); assert_eq!(find(&base, &one, &cwd).len(), 1); println!("find one: {:.0} ms", ms(t)); });
        let t = Instant::now();
        assert!(find(&base, &["22222".into()], &cwd).is_empty());
        println!("find none: {:.0} ms", ms(t));
        firsts.sort_by_key(|f| f.2);
        let mut rows = vec![];
        for k in 0..40 {
            let f = &firsts[(firsts.len() - 1) * k / 39];
            let t = Instant::now();
            let r = tell(&base, &cwd, std::slice::from_ref(&f.0), &[], |_| None, false, true).unwrap();
            rows.push((ms(t), f.2 as f64 / 1e6, r.text.chars().count(), r.chats[0].messages));
        }
        for (t, mb, n, m) in &rows { println!("{t:6.0} ms  {mb:7.1} MB recorded  {m:4} messages  {n:6} characters, about {} tokens", n.div_ceil(4)); }
        let mut by: Vec<f64> = rows.iter().map(|r| r.0).collect();
        by.sort_by(f64::total_cmp);
        println!("a summary: median {:.0} ms, most {:.0} ms", by[20], by[39]);
    }
}
