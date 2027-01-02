use super::*;
use std::sync::mpsc::channel;

const PC: &str = "AgICAgICAgICAgICAgICAg";

/// The terminal with its own chat ("mine", a draft in its box, scrolled up), and the PC's `s1` opened over it.
struct Stage {
    a: Away,
    s: Session,
    ed: Editor,
    v: View,
    tx: Sender<Value>,
    now: f64,
    n: u64,
    /// the last pass's: news, a question that came, a list of models
    news: bool,
    asks: Option<String>,
    pick: Option<Picker>,
}

fn block(kind: &str, text: &str) -> Value {
    json!({"kind": kind, "text": text, "live": false, "error": false})
}

fn stage(name: &str, blocks: Value, top: Value) -> Stage {
    let b = std::env::temp_dir().join(format!("tz-term-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&b);
    std::fs::create_dir_all(&b).unwrap();
    let (mut s, mut ed, mut v) = (Session::new("mine", "high"), Editor::with_history(b.join("own.jsonl")), crate::view(ui::Design::Zen, true, 1.0));
    ed.set("half a thought".into());
    (v.input, v.cursor, v.scroll) = (ed.text.clone(), ed.cursor, 5);
    s.mode = "ask".into();
    let a = Away::open(&b, &format!("@{PC}|/work/shop"), Some("s1"), Editor::with_history(b.join("far.jsonl")), 0.0).unwrap();
    let mut g = Stage { a, s, ed, v, tx: channel().0, now: 0.0, n: 0, news: false, asks: None, pick: None };
    g.state(true, "write");
    g.view(blocks, top);
    g.turn();
    g.asked();
    g
}

impl Stage {
    fn state(&mut self, on: bool, may: &str) {
        self.a.hear(&json!({"t": "state", "pc": PC, "name": "Suwandre's PC 1", "on": on, "may": may}));
    }
    /// The whole conversation, as it stands there now.
    fn view(&mut self, blocks: Value, top: Value) {
        let mut t = json!({"session_id": "s1", "mode": "auto", "activity": "Ready", "cwd": "/work/shop", "model": "claude-opus-5-6"});
        top.as_object().unwrap().iter().for_each(|(k, x)| t[k] = x.clone());
        self.n += 1;
        self.a.hear(&json!({"t": "view", "c": "s1", "n": self.n, "whole": true, "from": 0, "blocks": blocks, "calls_from": 0, "calls": [], "subagents_from": 0, "subagents": [], "top": t}));
    }
    /// One pass of the terminal's loop.
    fn turn(&mut self) {
        self.now += 20.0;
        self.a.show(false, &mut self.s, &mut self.ed, &mut self.v);
        (self.news, self.asks, self.pick) = self.a.pass(&mut None, &self.tx, None, self.now);
        self.a.show(true, &mut self.s, &mut self.ed, &mut self.v);
        self.a.dress(&self.s, &mut self.v, &self.ed);
    }
    /// What the host was asked since the last time: what is done in the conversation, or the whole line.
    fn asked(&mut self) -> Vec<Value> {
        self.a.out.drain(..).map(|v| if v["v"]["op"] == "talk" { v["v"]["do"].clone() } else { v }).collect()
    }
    /// The answer to what was asked last for `op`.
    fn line(&mut self, v: Value) {
        self.a.hear(&json!({"t": "said", "line": v}));
        self.turn();
    }
    fn press(&mut self, code: KeyCode, ctrl: bool) -> Did {
        let k = Key { code, ctrl, other: false, since_key: None, page: 10, inserts: false, clip: false };
        let did = self.a.key(&k, &mut self.s, &mut self.ed, &mut self.v);
        // (as the loop goes on with a key that is nobody's)
        if let (Did::Not, KeyCode::Char(c), false) = (&did, code, ctrl) {
            self.ed.type_char(c);
        }
        did
    }
    fn enter(&mut self, t: &str) -> Did {
        self.ed.set(t.into());
        self.turn();
        let did = self.a.enter(&mut self.s, &mut self.ed, &mut self.v);
        if did == Did::Yes {
            self.turn();
        }
        did
    }
    fn said(&self) -> Vec<String> {
        self.s.blocks.iter().filter_map(|b| match b { Block::Notice { text, .. } => Some(text.clone()), _ => None }).collect()
    }
    fn prompts(&self) -> Vec<String> {
        self.s.blocks.iter().filter_map(|b| match b { Block::Prompt(t) => Some(t.clone()), _ => None }).collect()
    }
}

fn hello() -> Value {
    json!([block("prompt", "Say hello"), block("text", "Hello."), {"kind": "done", "ok": true, "secs": 1.0, "usage": {}, "run_usage": {}}])
}

#[test]
fn the_two_change_places_and_each_keeps_its_own() {
    let mut g = stage("swap", hello(), json!({}));
    assert_eq!((g.prompts(), g.ed.text.as_str(), g.v.scroll, g.v.mode.as_str(), g.a.name().as_str()), (vec!["Say hello".to_string()], "", 0, "auto", "PC 1"));
    assert_eq!(g.s.on, Some(On { name: "PC 1".into(), off: None, reads: false, shut: false }));
    g.ed.set("for the PC".into());
    (g.v.scroll, g.v.toast) = (2, None);
    g.turn();
    assert_eq!((g.ed.text.as_str(), g.v.input.as_str(), g.v.scroll), ("for the PC", "for the PC", 2), "a pass of the loop changes nothing of it");
    // back
    let (mut s, mut ed, mut v) = (std::mem::replace(&mut g.s, Session::new("", "")), std::mem::take(&mut g.ed), std::mem::replace(&mut g.v, crate::view(ui::Design::Zen, true, 1.0)));
    g.a.show(false, &mut s, &mut ed, &mut v);
    g.a.show(false, &mut s, &mut ed, &mut v);
    assert!(matches!(&s.blocks[0], Block::Prompt(p) if p == "mine") && s.on.is_none());
    assert_eq!((ed.text.as_str(), v.scroll), ("half a thought", 5));
    // its box on screen while the loop has its own: a paste goes there
    assert_eq!(g.a.box_shown().text, "for the PC");
    assert!(g.a.shows(&format!("@{PC}|/work/shop"), Some("s1")) && !g.a.shows(&format!("@{PC}|/work/shop"), Some("s2")) && !g.a.shows(&format!("@{PC}|~"), Some("s1")) && !g.a.shows(&format!("@{PC}|/work/shop"), None));
    // it ends: the host lets go of it, and what stood in the box is in the history
    g.a.close(&mut None, &g.tx);
    assert!(g.a.box_shown().text.is_empty());
    assert!(std::fs::read_to_string(std::env::temp_dir().join(format!("tz-term-swap-{}", std::process::id())).join("far.jsonl")).unwrap().contains("for the PC"));
    assert!(Away::open(&std::env::temp_dir(), "/work", None, Editor::default(), 0.0).is_none(), "a folder of this computer is none");
}

#[test]
fn a_message_goes_there_and_is_seen_at_once() {
    let mut g = stage("send", hello(), json!({}));
    g.v.scroll = 9;
    g.a.say("a word of this terminal's");
    g.turn();
    assert_eq!(g.said(), ["a word of this terminal's"]);
    assert_eq!(g.enter("Go on"), Did::Yes);
    let asked = g.asked();
    assert_eq!((asked[0]["op"].as_str(), asked[0]["text"].as_str(), asked.len()), (Some("send"), Some("Go on"), 1));
    assert_eq!((g.prompts(), g.ed.text.as_str(), g.v.scroll, g.said().len()), (vec!["Say hello".to_string(), "Go on".into()], "", 0, 0), "and what was said before is gone");
    // it was not taken: back in the box, before what is typed by now
    g.ed.set("typed since".into());
    g.a.hear(&json!({"t": "re", "req": {"send": 0}, "error": "PC 1 is still opening this conversation."}));
    g.turn();
    assert_eq!((g.ed.text.as_str(), g.prompts().len(), g.said()), ("Go on", 1, vec!["not sent: PC 1 is still opening this conversation.".to_string()]));
    g.ed.take();
    assert_eq!(g.ed.text, "typed since");
    // out of reach, only for reading, not shown any more: it stays in the box, and the screen says how it stands
    for (on, may, why, how) in [(false, "write", "Suwandre's PC 1 cannot be reached now.", On { name: "PC 1".into(), off: Some("last".into()), reads: false, shut: false }), (true, "read", "Suwandre's PC 1 lets this computer only read.", On { name: "PC 1".into(), off: None, reads: true, shut: false }),
        (true, "off", "Suwandre's PC 1 does not show its chats here any more.", On { name: "PC 1".into(), off: Some("last".into()), reads: false, shut: true })] {
        g.state(on, may);
        assert_eq!((g.enter("Are you there?"), g.asked(), g.ed.text.as_str()), (Did::Yes, vec![], "Are you there?"), "{may}");
        assert_eq!((g.said().last().unwrap().as_str(), g.s.on.as_ref()), (why, Some(&how)));
    }
}

#[test]
fn a_question_there_is_answered_here() {
    let ask = |id: &str, more: Value| { let mut a = json!({"id": id, "tool": "Bash", "what": "cd /work/shop && rm -r old", "note": "for this session with a", "queued": 1}); more.as_object().unwrap().iter().for_each(|(k, x)| a[k] = x.clone()); json!({"asking": a, "activity": "Tool"}) };
    let long = Duration::from_secs(9);
    let mut g = stage("asks", hello(), json!({}));
    g.view(hello(), ask("q1", json!({"by": "an agent"})));
    g.turn();
    assert_eq!(g.asks.as_deref(), Some("Bash: rm -r old  (for this session with a)"), "the bell rings for it once");
    assert_eq!((g.v.asking.is_some(), g.v.ask_more, g.v.ask_by.as_str(), g.v.ask_risky), (true, 1, "an agent on PC 1", false));
    g.turn();
    assert!(g.asks.is_none());
    // a key pressed as it came is typing
    assert_eq!((g.press(KeyCode::Char('y'), false), g.asked(), g.ed.text.as_str()), (Did::Not, vec![], "y"));
    g.ed.clear();
    g.a.asked.as_mut().unwrap().1 -= long;
    assert_eq!(g.press(KeyCode::Char('a'), false), Did::Yes);
    assert_eq!(g.asked(), [json!({"op": "answer", "id": "q1", "allow": true, "always": true})]);
    g.turn();
    assert!(g.v.asking.is_none(), "gone at once, not only once the answer was there and back");
    // the next one: asked once only, then a risky one that takes y and enter
    g.view(hello(), ask("q2", json!({"once": true})));
    g.turn();
    g.a.asked.as_mut().unwrap().1 -= long;
    g.press(KeyCode::Char('a'), false);
    assert_eq!(g.asked(), [json!({"op": "answer", "id": "q2", "allow": true, "always": false})]);
    g.view(hello(), ask("q3", json!({"risky": true})));
    g.turn();
    g.a.asked.as_mut().unwrap().1 -= long;
    assert_eq!((g.press(KeyCode::Char('y'), false), g.asked()), (Did::Yes, vec![]));
    g.turn();
    assert!(g.v.confirm && g.v.ask_risky);
    g.press(KeyCode::Enter, false);
    assert_eq!(g.asked(), [json!({"op": "answer", "id": "q3", "allow": true, "always": false})]);
    // shift-tab waits for it, and with words in the box the keys are the box's
    g.view(hello(), ask("q4", json!({})));
    g.turn();
    g.a.asked.as_mut().unwrap().1 -= long;
    assert_eq!((g.press(KeyCode::BackTab, false), g.asked()), (Did::Yes, vec![]));
    g.ed.set("first tell me why".into());
    assert_eq!((g.press(KeyCode::Char('n'), false), g.asked()), (Did::Not, vec![]));
    g.ed.clear();
    // answered over there meanwhile
    g.view(hello(), json!({}));
    g.turn();
    assert!(g.v.asking.is_none() && g.v.questions.is_none());
    // one that lets this computer only read has its question on screen still
    g.view(hello(), ask("q5", json!({})));
    g.state(true, "read");
    g.turn();
    g.a.asked.as_mut().unwrap().1 -= long;
    g.press(KeyCode::Char('y'), false);
    g.a.hear(&json!({"t": "re", "req": {"op": "answer"}, "error": "PC 1 lets this computer only read."}));
    g.turn();
    assert!(g.v.asking.is_some() && g.said().last().unwrap().ends_with("lets this computer only read."));
}

#[test]
fn a_choice_there_is_made_here() {
    let mut g = stage("choice", hello(), json!({}));
    let q = json!([{"question": "Which one?", "header": "", "multi": false, "options": [{"label": "Red", "description": ""}, {"label": "Blue", "description": ""}]}]);
    let ask = |id: &str| json!({"asking": {"id": id, "tool": "AskUserQuestion", "what": "", "note": "", "questions": q}, "activity": "Tool"});
    g.view(hello(), ask("q1"));
    g.turn();
    assert!(g.v.questions.is_some());
    g.a.asked.as_mut().unwrap().1 -= Duration::from_secs(9);
    g.press(KeyCode::Char('2'), false);
    if g.a.out.is_empty() { g.press(KeyCode::Enter, false); }
    assert_eq!(g.asked(), [json!({"op": "answer", "id": "q1", "answers": ["Blue"]})]);
    // an answer of one's own, and none at all
    g.view(hello(), ask("q2"));
    g.turn();
    g.a.asked.as_mut().unwrap().1 -= Duration::from_secs(9);
    g.ed.set("Green".into());
    g.press(KeyCode::Enter, false);
    assert_eq!((g.asked(), g.ed.text.as_str()), (vec![json!({"op": "answer", "id": "q2", "answers": ["Green"]})], ""));
    g.view(hello(), ask("q3"));
    g.turn();
    g.a.asked.as_mut().unwrap().1 -= Duration::from_secs(9);
    g.press(KeyCode::Esc, false);
    assert_eq!(g.asked(), [json!({"op": "answer", "id": "q3", "allow": false})]);
}

#[test]
fn each_command_is_done_where_it_belongs() {
    let mut g = stage("commands", hello(), json!({}));
    g.line(json!({"type": "complete", "commands": [["/compact", "Summarise"], ["/deploy", "A skill of the PC's"], ["/usage", "the agent's own"]], "files": ["src/a.rs"]}));
    // what is about this computer: the loop does it, with the command in the box
    for c in HERE {
        assert_eq!((g.enter(&format!("/{c}")), g.ed.text.trim_end()), (Did::Not, &*format!("/{c}")), "{c}");
        assert!(g.asked().is_empty());
    }
    assert_eq!((g.enter("exit"), g.enter("quit")), (Did::Not, Did::Not));
    // each of the ones done there does something
    assert_eq!((g.enter("/back"), g.enter("/new"), g.enter("/resume abc"), g.enter("/resume")), (Did::Back, Did::New, Did::Resume("abc".into()), Did::Resume(String::new())));
    for (c, asked, said) in [("/mode plan", json!([{"op": "mode", "mode": "plan"}]), ""), ("/mode full", json!([]), "Full is chosen on PC 1 itself."), ("/mode", json!([]), "mode: auto, /mode auto"), ("/mode nonsense", json!([]), "mode: "),
        ("/effort high", json!([{"op": "effort", "effort": "high"}]), ""), ("/diff", json!([]), "no file changed in this conversation yet"), ("/desktop", json!([]), "tazuna Desktop shows PC 1's chats too"),
        ("/login", json!([]), "That is only done on PC 1 itself."), ("/mcp on x", json!([]), "That is only done on PC 1 itself."), ("!ls", json!([]), "That is only done on PC 1 itself.")] {
        assert_eq!(g.enter(c), Did::Yes, "{c}");
        assert_eq!(json!(g.asked()), asked, "{c}");
        assert!(said.is_empty() || g.said().last().unwrap().starts_with(said), "{c}: {:?}", g.said());
        g.ed.clear();
    }
    // what the agent there takes goes to it; typed short too
    for (typed, sent) in [("/compact", "/compact"), ("/deploy to test", "/deploy to test"), ("/agent look it up", "/agent look it up"), ("/comp", "/compact")] {
        assert_eq!(g.enter(typed), Did::Yes);
        assert_eq!(g.asked()[0]["text"], sent, "{typed}");
    }
    assert_eq!((g.enter("/res"), g.enter("/usa")), (Did::Resume(String::new()), Did::Not));
    // one that nobody knows stays in the box
    assert_eq!((g.enter("/modell fast"), g.ed.text.as_str(), g.said().last().unwrap().as_str()), (Did::Yes, "/modell fast", "unknown command /modell: did you mean /model?"));
    assert_eq!((g.enter("/qqqqqqqq"), g.said().last().unwrap().as_str()), (Did::Yes, "unknown command /qqqqqqqq: /keys lists them"));
    // the menu: what is done here or there and what the PC's agent takes, each once
    g.ed.set("/".into());
    g.turn();
    let names: Vec<&str> = g.v.menu.iter().map(|m| m.0.as_str()).collect();
    assert!(["/back", "/deploy", "/usage", "/resume"].iter().all(|n| names.contains(n)) && !names.contains(&"/login") && !names.contains(&"/desktop"), "{names:?}");
    assert_eq!(names.iter().filter(|n| **n == "/usage").count(), 1);
    g.ed.set("see @src".into());
    g.turn();
    assert!(g.v.menu.is_empty() && g.v.hints.iter().any(|h| h.contains("src/a.rs")), "the files of its folder: {:?}", g.v.hints);
    // out of reach a command that is done there says so
    g.state(false, "write");
    for c in ["/model", "/effort", "/effort high", "/mode plan"] {
        assert_eq!((g.enter(c), g.asked()), (Did::Yes, vec![]), "{c}");
        assert!(g.said().last().unwrap().ends_with("cannot be reached now."), "{c}: {:?}", g.said());
    }
}

#[test]
fn the_mode_goes_round_without_the_full_one() {
    let mut g = stage("mode", hello(), json!({}));
    let mut seen = vec![];
    for _ in 0..5 {
        g.press(KeyCode::BackTab, false);
        g.turn();
        seen.push((g.asked()[0]["mode"].as_str().unwrap().to_string(), g.v.mode.clone()));
    }
    assert_eq!(seen.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["ask", "edits", "review", "plan", "auto"]);
    assert!(seen.iter().all(|(a, b)| a == b), "shown at once: {seen:?}");
}

#[test]
fn the_models_are_the_other_computers() {
    let row = |m: &str, cur: bool, efforts: Value, why: Value| json!({"model": m, "label": m, "url": "http://x", "key_env": "K", "place": "vLLM", "current": cur, "efforts": efforts, "effort": "high", "price": "free", "bench": "", "why_not": why});
    let list = |efforts: Value| json!({"type": "models", "choices": [row("small", false, json!([]), Value::Null), row("large", true, efforts, Value::Null), row("gone", false, json!([]), json!("no key"))], "rebuild": "about 40k tokens"});
    let mut g = stage("models", hello(), json!({"model": "large"}));
    assert_eq!(g.enter("/model"), Did::Yes);
    assert_eq!(g.asked(), [json!({"op": "models"})]);
    assert_eq!(g.v.toast.as_ref().unwrap().0, "asking PC 1 for its models…");
    g.line(list(json!(["low", "high"])));
    let p = g.pick.take().unwrap();
    assert_eq!(p.cs.iter().map(|c| c.model.as_str()).collect::<Vec<_>>(), ["small", "large"], "only those that run there");
    assert_eq!((p.index.current, p.eff[1], p.effort_only, p.there.as_ref().unwrap().rebuild.as_deref()), (Some(1), 1, false, Some("about 40k tokens")));
    g.a.choose(&p.cs[0], None, false);
    g.a.choose(&p.cs[1], Some("low".into()), false);
    assert_eq!(g.asked(), [json!({"op": "model", "model": "small", "url": "http://x", "key_env": "K", "effort": null}), json!({"op": "model", "model": "large", "url": "http://x", "key_env": "K", "effort": "low"})]);
    // only the effort of the one in use, and none where it has no levels
    g.enter("/effort");
    g.line(list(json!(["low", "high"])));
    let p = g.pick.take().unwrap();
    assert_eq!((p.effort_only, p.effort_at), (true, Some(1)));
    g.asked();
    g.a.choose(&p.cs[1], Some("low".into()), true);
    assert_eq!(g.asked(), [json!({"op": "effort", "effort": "low"})]);
    g.enter("/effort");
    g.line(list(json!([])));
    g.turn();
    assert!(g.pick.is_none() && g.said().last().unwrap().contains("has no effort levels"), "{:?}", g.said());
    // whoever types on, or presses esc, wants it no more; esc does not stop the run then
    g.view(hello(), json!({"activity": "Writing"}));
    for (k, did) in [(KeyCode::Esc, Did::Yes), (KeyCode::Char('x'), Did::Not)] {
        g.enter("/model");
        g.asked();
        assert_eq!((g.press(k, false), g.asked()), (did, vec![]));
        g.line(list(json!([])));
        assert!(g.pick.is_none(), "{k:?}");
        g.ed.clear();
    }
}

#[test]
fn esc_and_ctrl_c_stop_what_runs_there() {
    let mut g = stage("stop", hello(), json!({"activity": "Writing"}));
    let stop = [json!({"op": "interrupt"})];
    assert_eq!((g.press(KeyCode::Esc, false), g.asked()), (Did::Yes, stop.to_vec()));
    assert_eq!((g.press(KeyCode::Char('c'), true), g.asked()), (Did::Yes, stop.to_vec()));
    // not where esc has a nearer use, and ctrl-d is the terminal's
    let k = |inserts, clip| Key { code: KeyCode::Esc, ctrl: false, other: false, since_key: None, page: 10, inserts, clip };
    for k in [k(true, false), k(false, true)] {
        assert_eq!(g.a.key(&k, &mut g.s, &mut g.ed, &mut g.v), Did::Not);
    }
    g.ed.set("words".into());
    assert_eq!((g.press(KeyCode::Esc, false), g.press(KeyCode::Char('d'), true), g.asked()), (Did::Not, Did::Not, vec![]));
    g.ed.clear();
    g.view(hello(), json!({}));
    g.turn();
    assert_eq!((g.press(KeyCode::Esc, false), g.press(KeyCode::Char('c'), true), g.asked()), (Did::Yes, Did::Not, vec![]), "nothing runs: ctrl-c quits, as ever");
}

#[test]
fn its_tasks_and_an_agents_own_conversation() {
    let tasks = json!({"activity": "Tool", "tasks": [{"id": "t1", "kind": "local_bash", "description": "the server", "status": "completed", "running": false, "calls": [], "secs": 4},
        {"id": "t2", "kind": "local_agent", "agent": "explorer", "description": "Find the price", "status": "running", "running": true, "doing": "Reading", "tokens": 900, "tools": 3, "calls": ["c9"], "secs": null}]});
    let mut g = stage("tasks", hello(), tasks.clone());
    assert_eq!((g.v.bg_running, g.v.running[0].description.as_str(), g.v.tasks.is_none(), g.a.has_list()), (1, "Find the price", true, false));
    g.press(KeyCode::Char('b'), true);
    g.turn();
    let t = g.v.tasks.as_ref().unwrap();
    assert_eq!((t.selected, t.rows.len(), t.rows[0].secs, t.rows[1].tokens, g.a.has_list()), (1, 2, 4, 900, true), "the one that runs");
    // a command that ended has nothing to stop and no conversation
    for k in [KeyCode::Up, KeyCode::Up, KeyCode::Char('x'), KeyCode::Enter] { g.press(k, false); }
    assert_eq!((g.asked(), g.a.sub.is_none()), (vec![], true));
    g.press(KeyCode::Down, false);
    g.press(KeyCode::Char('x'), false);
    assert_eq!(g.asked(), [json!({"op": "task_stop", "task": "t2"})]);
    // its conversation, in place of the main one, whose place is kept
    (g.v.scroll, g.v.expand_all) = (7, false);
    g.press(KeyCode::Enter, false);
    assert_eq!((g.asked(), g.v.scroll), (vec![json!({"op": "agent", "call": "c9"})], 0));
    let texts = |g: &Stage| g.a.drawn(&g.s).blocks.iter().map(|b| match b { Block::Notice { text, .. } | Block::Text { text, .. } | Block::Prompt(text) => text.clone(), _ => String::new() }).collect::<Vec<_>>();
    let head = "explorer agent: Find the price, esc back to the list";
    assert_eq!(texts(&g), [head]);
    let agent = |from: u64, blocks: Value| json!({"type": "agent", "call": "c9", "from": from, "view": {"blocks": blocks, "activity": "Text", "cwd": "/work/shop"}});
    g.line(agent(0, json!([block("prompt", "Find it"), block("text", "Look")])));
    assert!(g.news);
    g.line(agent(1, json!([block("text", "Looking in src")])));
    assert_eq!(texts(&g), [head, "Find it", "Looking in src"]);
    g.line(json!({"type": "agent", "call": "another", "view": {"from": 0, "blocks": []}}));
    assert_eq!(texts(&g).len(), 3, "another one's is not this one's");
    // asked again while it runs, not after
    g.asked();
    g.a.sub.as_mut().unwrap().asked -= AGAIN * 2;
    g.turn();
    assert_eq!(g.asked(), [json!({"op": "agent", "call": "c9"})]);
    for (k, at) in [(KeyCode::Up, 1), (KeyCode::PageUp, 11), (KeyCode::Down, 10), (KeyCode::PageDown, 0), (KeyCode::Up, 1), (KeyCode::End, 0)] {
        assert_eq!((g.press(k, false), g.v.scroll), (Did::Yes, at), "{k:?}");
    }
    assert_eq!((g.press(KeyCode::Char('q'), false), g.ed.text.as_str()), (Did::Yes, ""), "nothing is typed behind it");
    let mut over = tasks.clone();
    over["tasks"][1]["running"] = json!(false);
    g.view(hello(), over);
    g.turn();
    for last in [1, 0] {
        g.a.sub.as_mut().unwrap().asked -= AGAIN * 2;
        g.turn();
        assert_eq!(g.asked().len(), last, "once more for its end, then no more");
    }
    g.press(KeyCode::Esc, false);
    assert_eq!((g.v.scroll, g.a.has_list(), g.a.sub.is_none()), (7, true, true), "back in the list, and where one was");
    g.press(KeyCode::Esc, false);
    assert!(!g.a.has_list());
    // by a click: under the transcript, and in the list
    g.view(hello(), tasks);
    g.turn();
    g.a.click_running(5, &g.s, &mut g.v);
    assert!(g.a.sub.is_none(), "there is only one");
    g.a.click_running(0, &g.s, &mut g.v);
    assert!(g.a.sub.is_some());
    g.press(KeyCode::Char('b'), true);
    assert!(g.a.sub.is_none() && !g.a.has_list());
    g.a.click_task(1, &g.s, &mut g.v);
    assert!(g.a.sub.is_some());
}

#[test]
fn back_to_before_a_message() {
    let blocks = json!([block("prompt", "First"), block("text", "One"), block("prompt", "Second"), block("text", "Two")]);
    let mut g = stage("rewind", hello(), json!({}));
    assert_eq!((g.enter("/rewind"), g.a.rewinds(), g.said().last().unwrap().as_str()), (Did::Yes, false, "nothing to rewind yet"));
    g.view(blocks, json!({"edit_points": [{"cp": 0, "block": 0}, {"cp": 1, "block": 2}]}));
    g.turn();
    for (keys, asked, text) in [(vec![KeyCode::Up, KeyCode::Up, KeyCode::Enter], json!([{"op": "rewind", "cp": 0, "files": true}]), "First"), (vec![KeyCode::Home, KeyCode::End, KeyCode::Down, KeyCode::Char('c')], json!([{"op": "rewind", "cp": 1, "files": false}]), "Second"),
        (vec![KeyCode::PageUp, KeyCode::PageDown, KeyCode::Char('q'), KeyCode::Esc], json!([]), "")] {
        g.enter("/rewind");
        let r = g.v.rewind.as_ref().unwrap();
        assert_eq!((r.items.clone(), r.selected, r.far), (vec!["First".to_string(), "Second".into()], 1, true));
        for k in keys { assert_eq!(g.press(k, false), Did::Yes); }
        assert_eq!((json!(g.asked()), g.ed.text.as_str(), g.a.rewinds()), (asked, text, false));
        g.ed.clear();
    }
    g.enter("/rewind");
    g.a.click_rewind(0);
    assert_eq!(g.a.rewind, Some(0));
    g.a.wheel_rewind(&g.s, |i, n| (i + 1).min(n - 1));
    assert_eq!(g.a.rewind, Some(1));
    g.a.shut_rewind();
    assert!(!g.a.rewinds());
}

#[test]
fn what_changed_there_comes_with_its_diff() {
    let edit = json!({"kind": "tool", "id": "e", "name": "Edit", "input": {"file_path": "/work/shop/src/a.rs", "old_string": "one", "new_string": "two"}, "result": "ok", "running": false, "secs": 0.1, "error": false});
    let mut g = stage("diff", json!([block("prompt", "Do it"), edit]), json!({"files": [{"path": "shop/src/a.rs", "added": 1, "removed": 1}, {"path": "shop/made.txt", "added": 1, "removed": 0}]}));
    // (its git names files from the repository, which begins a folder above this one)
    let paths = |g: &Stage| g.v.changed.iter().map(|c| (c.path.clone(), c.added, c.removed)).collect::<Vec<_>>();
    assert_eq!(paths(&g), [("shop/src/a.rs".to_string(), 1, 1), ("shop/made.txt".to_string(), 1, 0)], "each once");
    g.enter("/diff");
    let shown = |g: &Stage| g.v.diff.as_ref().unwrap().diff.clone();
    assert_eq!((g.asked(), shown(&g)), (vec![json!({"op": "review", "scope": "uncommitted", "file": "shop/src/a.rs"})], vec!["as the agent wrote it on PC 1".to_string(), "@@ edit @@".into(), "-one".into(), "+two".into()]), "what the agent wrote, until git's comes");
    g.line(json!({"type": "review", "file": "shop/src/a.rs", "text": "diff --git a/shop/src/a.rs b/shop/src/a.rs\n--- a/shop/src/a.rs\n+++ b/shop/src/a.rs\n@@ -3 +3 @@ fn x\n-one\n+two\n", "files": [{"path": "shop/src/a.rs"}]}));
    assert_eq!((shown(&g), g.asked()), (vec!["@@ -3 +3 @@ fn x".to_string(), "-one".into(), "+two".into()], vec![]));
    // the next file is asked for once one looks at it
    let select = |g: &mut Stage, i: usize| { let d = g.v.changed[i].diff.clone().unwrap(); g.v.diff.as_mut().map(|p| (p.selected, p.diff) = (i, d)); g.turn(); };
    select(&mut g, 1);
    assert_eq!((g.asked()[0]["file"].as_str(), shown(&g)), (Some("shop/made.txt"), vec!["asking PC 1…".to_string()]));
    g.line(json!({"type": "review", "file": "shop/made.txt", "text": "diff --git a/shop/made.txt b/shop/made.txt\nnew file mode 100644\n--- /dev/null\n+++ b/shop/made.txt\n@@ -0,0 +1 @@\n+new\n", "files": [{"path": "shop/made.txt"}]}));
    assert_eq!(shown(&g), ["new file", "@@ -0,0 +1 @@", "+new"]);
    // too much of it, nothing of it any more, and why it could not be looked at
    for (more, says) in [(json!({"files": [{"left_out": 9_000_000, "added": 40, "removed": 2}]}), "+40 −2, too much to show here"), (json!({"files": []}), "the same as in the last commit"), (json!({"error": "no git here"}), "no git here")] {
        let mut v = json!({"type": "review", "file": "shop/made.txt", "text": ""});
        more.as_object().unwrap().iter().for_each(|(k, x)| v[k] = x.clone());
        g.line(v);
        assert_eq!(shown(&g), [says]);
    }
    // committed: what the agent's own tools wrote stays to be seen
    select(&mut g, 0);
    g.line(json!({"type": "review", "file": "shop/src/a.rs", "text": "", "files": []}));
    assert_eq!(shown(&g)[0], "as the agent wrote it on PC 1");
    // it changed again while one looks: asked again
    g.view(json!([block("prompt", "Do it")]), json!({"files": [{"path": "shop/src/a.rs", "added": 5, "removed": 1}]}));
    g.turn();
    assert_eq!((g.asked()[0]["file"].as_str(), paths(&g)[0].1), (Some("shop/src/a.rs"), 5));
    // a window there counts by turns: each file's sum, without the turns that were undone
    g.v.diff = None;
    let turn = |undone: bool, a: u64| json!({"undone": undone, "files": [{"path": "b.rs", "added": a, "removed": 1, "status": "M"}]});
    g.view(json!([block("prompt", "Do it")]), json!({"changes": [turn(false, 2), turn(true, 50), turn(false, 3)]}));
    g.turn();
    assert_eq!(paths(&g), [("b.rs".to_string(), 5, 2)]);
    // out of reach nothing is asked
    g.state(false, "write");
    g.turn();
    g.enter("/diff");
    assert_eq!(g.asked(), Vec::<Value>::new());
}

#[test]
fn it_says_when_the_own_one_waits_and_starts_a_new_one_beside() {
    let mut g = stage("needed", hello(), json!({}));
    g.a.needed();
    g.turn();
    assert!(g.said().last().unwrap().ends_with("needs you: /back goes to it."));
    assert_eq!(g.a.folder(), format!("@{PC}|/work/shop"));
    let b = std::env::temp_dir();
    let mut n = Away::open(&b, &g.a.folder(), None, Editor::default(), 0.0).unwrap();
    n.far.began -= Duration::from_secs(1);
    n.hear(&json!({"t": "state", "pc": PC, "name": "PC 1", "on": true, "may": "write"}));
    n.up = true;
    let o = n.far.pass(true);
    assert_eq!((o.host.len(), &o.host[0]["v"]["op"], &o.host[0]["v"]["dir"]), (1, &json!("new"), &json!("/work/shop")));
    assert!(n.out.is_empty());
    n.close(&mut None, &g.tx);
}

fn changed(p: &str) -> ui::Changed {
    ui::Changed { path: p.into(), from: None, added: 1, removed: 0, diff: None }
}

/// What the host is asked for a page, without its number.
fn page(g: &mut Stage) -> Value {
    let mut v = g.asked().pop().unwrap();
    assert_eq!((v["op"].clone(), v["id"].clone(), v["req"].clone()), (json!("computers"), json!(PC), json!(g.a.page.0)));
    ["op", "id", "req"].iter().for_each(|k| drop(v.as_object_mut().unwrap().remove(*k)));
    v
}

#[test]
fn a_page_there_opens_in_the_browser_here() {
    let mut g = stage("page", json!([block("prompt", "Make a report")]), json!({}));
    for (typed, want) in [
        ("/open report.html", json!({"do": "page", "dir": format!("@{PC}|/work/shop"), "file": "report.html", "c": "s1"})),
        ("/open 5173", json!({"do": "page", "server": "localhost:5173", "path": "/"})),
        ("/open http://127.0.0.1:3000/a?b=1", json!({"do": "page", "server": "localhost:3000", "path": "/a?b=1"})),
        ("/open localhost", json!({"do": "page", "server": "localhost:80", "path": "/"})),
        ("/open http://localhost:3000?a=1", json!({"do": "page", "server": "localhost:3000", "path": "/?a=1"})),
        ("/open localhosts/x.html", json!({"do": "page", "dir": format!("@{PC}|/work/shop"), "file": "localhosts/x.html", "c": "s1"})),
    ] {
        assert_eq!(g.enter(typed), Did::Yes);
        assert_eq!(page(&mut g), want, "{typed}");
    }
    // an earlier question's answer opens nothing; the last one's does
    let n = g.a.page.0;
    assert_eq!(g.a.page_said(&json!({"type": "far_page", "ok": true, "req": n - 1, "url": "http://127.0.0.1:1/x"})), None);
    assert_eq!(g.a.page_said(&json!({"type": "far_page", "ok": true, "req": n, "url": "http://127.0.0.1:1/x"})).as_deref(), Some("http://127.0.0.1:1/x"));
    g.turn();
    assert!(g.said().last().unwrap().contains("localhosts/x.html is open in your browser, live from PC 1."), "{:?}", g.said());
    assert_eq!(g.a.page_said(&json!({"type": "far_page", "ok": false, "req": n, "error": "Nothing answers there."})), None);
    g.turn();
    assert!(g.said().iter().any(|s| s.contains("Nothing answers there.")));
    // nothing named: what there is
    g.v.changed = ["src/a.rs", "docs/report.HTML"].map(|p| changed(p)).into();
    g.enter("/open");
    assert_eq!(page(&mut g), json!({"do": "servers"}));
    let n = g.a.page.0;
    assert_eq!(g.a.page_said(&json!({"type": "far_servers", "ok": true, "req": n, "servers": [{"port": 5173, "what": "shop, vite"}, {"port": 8080, "what": ""}]})), None);
    g.turn();
    assert!(g.said().last().unwrap().ends_with("live from PC 1.\nPages made here: docs/report.HTML\nRuns there: 5173 (shop, vite), 8080"), "{:?}", g.said());
    // a changed file that is chosen
    assert_eq!((g.a.file("src/a.rs"), g.a.file("C:\\shop\\report.html")), ("that file is on PC 1".into(), "opening report.html from PC 1".into()));
    assert_eq!(page(&mut g)["file"], "C:\\shop\\report.html");
    // a link that is clicked: "localhost" is that computer, the web is the same everywhere
    for (url, at, path) in [("http://localhost:5173/", "localhost:5173", "/"), ("http://0.0.0.0:8000/a#b", "localhost:8000", "/a#b"), ("http://[::1]:4000", "localhost:4000", "/")] {
        assert_eq!(g.a.link(url), Some(format!("opening {url} from PC 1")));
        assert_eq!(page(&mut g), json!({"do": "page", "server": at, "path": path}));
    }
    for url in ["https://example.com/a", "https://localhost.example.com/", "http://192.168.1.4:5173/"] {
        assert_eq!(g.a.link(url), None, "{url}");
        assert!(g.asked().is_empty());
    }
}

#[test]
fn a_terminal_there_is_asked_for_and_opened_once_it_may_be() {
    let mut g = stage("shell", json!([block("prompt", "Run it")]), json!({}));
    assert_eq!(g.enter("/terminal"), Did::Shell);
    let c = |more: Value| { let mut c = json!({"id": PC, "on": true, "may": "write", "term": "no", "term_note": ""}); more.as_object().unwrap().iter().for_each(|(k, v)| c[k] = v.clone()); c };
    let ask = |g: &mut Stage, c: Option<Value>| {
        let mut asked = None;
        let may = g.a.shell(c.as_ref(), |v| asked = Some(v));
        g.turn();
        (may, asked, g.said().last().cloned().unwrap_or_default())
    };
    // what is in its way
    for (c, why) in [(None, "PC 1 is offline"), (Some(c(json!({"on": false, "term": "yes"}))), "PC 1 is offline"), (Some(c(json!({"may": "read"}))), "only read"), (Some(c(json!({"term": null}))), "First update tazuna on PC 1")] {
        let (may, asked, said) = ask(&mut g, c);
        assert!(!may && asked.is_none() && said.contains(why), "{said}");
    }
    assert_eq!(ask(&mut g, Some(c(json!({"term": "yes"})))).0, true);
    // its user is asked, once, and what they say is told
    let (may, asked, said) = ask(&mut g, Some(c(json!({}))));
    assert_eq!((may, asked), (false, Some(json!({"op": "computers", "do": "term", "id": PC}))));
    assert!(said.contains("Say yes on PC 1"));
    assert_eq!(ask(&mut g, Some(c(json!({"term": "asks"})))).1, None);
    g.a.shell_said(Some(&c(json!({"term": "asks"}))));
    assert!(g.a.shell);
    g.a.shell_said(Some(&c(json!({"term_note": "PC 1 said no."}))));
    g.turn();
    assert!(!g.a.shell && g.said().last().unwrap().contains("PC 1 said no."));
    ask(&mut g, Some(c(json!({}))));
    g.a.shell_said(Some(&c(json!({"term": "yes"}))));
    g.turn();
    assert!(!g.a.shell && g.said().last().unwrap().contains("PC 1 said yes. /terminal opens it."));
    // (nobody asked: a yes given there by its switch says nothing here)
    let n = g.said().len();
    g.a.shell_said(Some(&c(json!({"term": "yes"}))));
    g.turn();
    assert_eq!(g.said().len(), n);
}
