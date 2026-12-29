use super::*;
use crate::phone::ws;
use std::io::Write;
use std::sync::{atomic::AtomicU64, mpsc::sync_channel};

/// One of two computers in a test: its host, what comes to it, and one tazuna that runs on it.
struct Side {
    h: Host,
    rx: Receiver<Ev>,
    core: Receiver<String>,
    id: String,
    at: String,
    /// the tazuna's lines so far, newest last
    said: Vec<Value>,
}

const K: [u8; 32] = [9; 32];

impl Side {
    fn new(test: &str, name: &str, id: u8) -> Self {
        let b = std::env::temp_dir().join(format!("tz-pcs-{test}-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&b);
        std::fs::create_dir_all(dir(&b)).unwrap();
        let ((tx, rx), next) = (channel(), Arc::new(AtomicUsize::new(100)));
        let mut h = Host::new(&b, tx.clone(), next.clone()).unwrap();
        h.name = name.into();
        let at = format!("ws://127.0.0.1:{}/ws", serve::serve(0, &tx, &next).unwrap());
        h.keep(|c| c["at"] = json!(at));
        let (out, core) = sync_channel(999);
        h.on(Ev::Core(1, out, None));
        Self { h, rx, core, id: b64url(&[id; 16]), at, said: vec![] }
    }

    fn record(&self) -> Value {
        json!({"id": self.id, "name": self.h.name, "system": "macOS 27", "version": "0.22.0", "made": 1, "seen": 5000, "gone": null, "chats": {"key": b64url(&self.h.key.public()), "at": self.at}})
    }

    fn turn(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            self.h.on(ev);
        }
        self.h.others();
        if std::mem::take(&mut self.h.dirty) {
            self.h.show();
        }
        self.said.extend(self.core.try_iter().map(|l| serde_json::from_str::<Value>(&l).unwrap()));
    }

    /// From this side's tazuna.
    fn say(&mut self, v: Value) {
        self.h.on(Ev::Said(1, v));
    }

    /// How the other computer stands, as this side's windows were told last.
    fn other(&self) -> Value {
        self.said.iter().rfind(|v| v["type"] == "computers").map(|v| v["list"][1].clone()).unwrap_or_default()
    }

    fn asks(&self) -> Value {
        self.said.iter().rfind(|v| v["type"] == "computers").map(|v| v["asks"].clone()).unwrap_or_default()
    }

    /// The lines about a conversation of the other's that came to this side's tazuna, of kind `t`.
    fn far(&self, t: &str) -> Vec<&Value> {
        self.said.iter().filter(|v| v["type"] == "far" && v["v"]["t"] == t).map(|v| &v["v"]).collect()
    }
}

impl Drop for Side {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.h.base);
    }
}

fn linked(test: &str) -> (Side, Side) {
    let (mut mac, mut pc) = (Side::new(test, "Mac", 1), Side::new(test, "PC 1", 2));
    let all = json!([mac.record(), pc.record()]);
    for s in [&mut mac, &mut pc] {
        sync::link_for_test(&s.h.base, &K, &s.id, all.clone());
        s.say(json!({"op": "computers", "do": "look"}));
    }
    (mac, pc)
}

fn short(v: &Value) -> String {
    let v = if v["type"] == "computers" { json!([v["list"][1], v["asks"]]) } else { v.clone() };
    v.to_string().chars().take(600).collect()
}

/// Both go on until `done`.
fn until(a: &mut Side, b: &mut Side, what: &str, done: impl Fn(&Side, &Side) -> bool) {
    let t = Instant::now();
    while !done(a, b) {
        assert!(t.elapsed() < Duration::from_secs(5), "{what}\n{}\n{}", a.said.last().map(short).unwrap_or_default(), b.said.last().map(short).unwrap_or_default());
        a.turn();
        b.turn();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The Mac asked, and the PC's user said yes.
fn shown(test: &str) -> (Side, Side) {
    let (mut mac, mut pc) = linked(test);
    let id = pc.id.clone();
    mac.say(json!({"op": "computers", "do": "ask", "id": id}));
    until(&mut mac, &mut pc, "both show a number", |m, p| m.other()["number"].is_string() && p.asks()["number"].is_string());
    assert_eq!((mac.other()["number"].clone(), mac.other()["may"].clone(), pc.asks()["name"].clone()), (pc.asks()["number"].clone(), json!("asks"), json!("Mac")));
    assert!(pc.h.settings_view()["asks"].is_null(), "no phone asks");
    let ask = pc.asks()["ask"].clone();
    pc.say(json!({"op": "computers", "do": "answer", "ask": ask, "yes": true}));
    until(&mut mac, &mut pc, "it is shown", |m, _| m.other()["on"] == true && m.other()["may"] == "write");
    (mac, pc)
}

/// A conversation on the PC, and the Mac has it open.
fn open(mac: &mut Side, pc: &mut Side) {
    pc.say(json!({"type": "brief", "id": "s1", "ids": ["s1"], "dir": "/work/shop", "busy": true, "last": "Fix the import"}));
    let id = pc.id.clone();
    mac.say(json!({"op": "far", "do": "open", "pc": id, "c": "s1", "dir": "/work/shop"}));
    until(mac, pc, "its tazuna is watched", |_, p| p.said.iter().any(|v| v["op"] == "watch" && v["on"] == true));
    pc.say(json!({"type": "view", "from": 0, "mode": "auto", "blocks": [{"kind": "prompt", "text": "Fix the import"}, {"kind": "text", "text": "Look", "live": true}], "calls": [], "subagents": []}));
    until(mac, pc, "the view comes", |m, _| !m.far("view").is_empty());
}

#[test]
fn nothing_is_shown_before_a_yes_and_then_all_of_a_conversation() {
    let (mut mac, mut pc) = linked("yes");
    until(&mut mac, &mut pc, "each knows the other", |m, p| m.other()["name"] == "PC 1" && p.other()["name"] == "Mac");
    assert_eq!((mac.other()["may"].clone(), mac.other()["on"].clone(), mac.other()["ours"].clone(), mac.other()["known"].clone()), (json!("off"), json!(false), json!("off"), json!(false)));
    drop((mac, pc));
    let (mut mac, mut pc) = shown("yes");
    assert_eq!((pc.other()["ours"].clone(), pc.asks()), (json!("write"), Value::Null));
    open(&mut mac, &mut pc);
    let v = mac.far("view")[0].clone();
    assert_eq!((v["c"].clone(), v["whole"].clone(), v["blocks"][1]["text"].clone()), (json!("s1"), json!(true), json!("Look")));
    assert_eq!(mac.said.iter().rfind(|v| v["type"] == "computers").unwrap()["live"], json!([{"id": "s1", "dir": format!("@{}|/work/shop", pc.id), "title": "Fix the import", "state": "working"}]));
    pc.say(json!({"type": "view", "from": 1, "mode": "auto", "blocks": [{"kind": "text", "text": "Look here", "live": true}], "calls": [], "subagents": []}));
    until(&mut mac, &mut pc, "only the words that came", |m, _| m.far("view").last().is_some_and(|v| v["add"] == "ing" || v["add"] == " here"));
    // an answer to what this window asked comes to this one alone, in the words of the tazuna there
    let id = pc.id.clone();
    let ask = |d: Value, req: u64| json!({"op": "far", "do": "ask", "pc": id, "req": req, "v": {"op": "talk", "c": "s1", "dir": "/work/shop", "do": d}});
    mac.say(ask(json!({"op": "review", "scope": "uncommitted"}), 1));
    until(&mut mac, &mut pc, "it is asked there", |_, p| p.said.iter().any(|v| v["op"] == "review"));
    let to = pc.said.iter().rfind(|v| v["op"] == "review").unwrap()["pc"].clone();
    pc.say(json!({"type": "said", "to": to, "line": {"type": "review", "text": "diff"}}));
    until(&mut mac, &mut pc, "the answer", |m, _| m.far("said").iter().any(|v| v["line"]["text"] == "diff" && v["c"] == "s1"));
    mac.say(ask(json!({"op": "send", "text": "Go on"}), 2));
    until(&mut mac, &mut pc, "a message", |m, p| p.said.iter().any(|v| v["op"] == "send" && v["text"] == "Go on") && m.far("re").iter().any(|v| v["req"] == 2 && v["v"] == true));
    // what is chosen on that computer alone
    for (n, no) in [json!({"op": "mode", "mode": "full"}), json!({"op": "quit"}), json!({"op": "git", "do": "push"}), json!({"type": "tazuna_far", "op": "send"})].into_iter().enumerate() {
        mac.say(ask(no.clone(), 10 + n as u64));
        until(&mut mac, &mut pc, "it is refused", |m, _| m.far("re").iter().any(|v| v["req"] == 10 + n as u64 && v["error"].as_str().is_some_and(|e| e.contains("only done on PC 1"))));
        assert!(!pc.said.iter().any(|v| v["op"] == no["op"] && v["text"].is_null()), "{no}");
    }
    // a message its tazuna did not take comes back
    pc.say(json!({"type": "send_rejected", "text": "Go on"}));
    until(&mut mac, &mut pc, "back in the box", |m, _| m.far("back").iter().any(|v| v["text"] == "Go on"));
    mac.say(json!({"op": "far", "do": "close", "pc": id, "c": "s1"}));
    until(&mut mac, &mut pc, "nobody looks", |_, p| p.said.last().is_some_and(|v| v["op"] == "watch" && v["on"] == false));
}

#[test]
fn what_it_may_changes_at_once_and_a_no_takes_all_of_it_away() {
    let (mut mac, mut pc) = shown("may");
    open(&mut mac, &mut pc);
    let (there, here) = (pc.id.clone(), mac.id.clone());
    keep_far(&mac.h.base, &there, "s1.json", &json!({"kept": true})).unwrap();
    let kept = far_dir(&mac.h.base, &there).join("s1.json");
    pc.say(json!({"op": "computers", "do": "ours", "id": here, "may": "read"}));
    until(&mut mac, &mut pc, "only read", |m, _| m.other()["may"] == "read" && m.far("state").last().is_some_and(|s| s["may"] == "read"));
    mac.say(json!({"op": "far", "do": "ask", "pc": there, "req": 5, "v": {"op": "talk", "c": "s1", "do": {"op": "send", "text": "x"}}}));
    mac.say(json!({"op": "far", "do": "ask", "pc": there, "req": 6, "v": {"op": "new", "dir": "~"}}));
    until(&mut mac, &mut pc, "no message, no new one", |m, _| [5, 6].iter().all(|n| m.far("re").iter().any(|v| v["req"] == *n && v["error"] == "PC 1 lets this computer only read.")));
    assert!(!pc.said.iter().any(|v| v["op"] == "send") && pc.h.mine.is_empty() && kept.is_file());
    pc.say(json!({"op": "computers", "do": "ours", "id": here, "may": "off"}));
    until(&mut mac, &mut pc, "not any more", |m, _| m.other()["may"] == "off" && m.other()["on"] == false);
    assert!(!kept.exists() && pc.h.phones.is_empty(), "nothing of it is left on the Mac");
    assert_eq!(mac.far("state").last().unwrap()["may"], "off");
    // asked again it is a question again
    mac.say(json!({"op": "computers", "do": "ask", "id": there}));
    until(&mut mac, &mut pc, "asked again", |_, p| p.asks()["number"].is_string());
    let ask = pc.asks()["ask"].clone();
    pc.say(json!({"op": "computers", "do": "answer", "ask": ask, "yes": false}));
    until(&mut mac, &mut pc, "no", |m, p| m.other()["may"] == "off" && m.other()["note"] == "The user there said no." && p.asks().is_null());
    assert_eq!(pc.other()["ours"], "off");
}

#[test]
fn once_compared_the_other_way_needs_no_second_number() {
    let (mut mac, mut pc) = shown("back");
    let (there, here) = (pc.id.clone(), mac.id.clone());
    assert_eq!((pc.other()["may"].clone(), mac.other()["known"].clone(), pc.other()["known"].clone()), (json!("off"), json!(true), json!(true)));
    mac.say(json!({"op": "computers", "do": "ours", "id": there, "may": "read"}));
    until(&mut mac, &mut pc, "the PC shows the Mac's", |_, p| p.other()["may"] == "read" && p.other()["on"] == true);
    // not shown for a while, by its own choice: again without a question
    pc.say(json!({"op": "computers", "do": "leave", "id": here}));
    until(&mut mac, &mut pc, "not shown", |_, p| p.other()["may"] == "off");
    assert_eq!(mac.other()["ours"], "read", "what the Mac allows stays its own");
    pc.say(json!({"op": "computers", "do": "ask", "id": here}));
    until(&mut mac, &mut pc, "shown again", |_, p| p.other()["may"] == "read" && p.other()["on"] == true);
    assert!(mac.asks().is_null());
}

#[test]
fn one_that_was_linked_a_moment_ago_does_not_have_to_ask_twice() {
    let (mut mac, mut pc) = linked("soon");
    sync::link_for_test(&pc.h.base, &K, &pc.id, json!([pc.record()]));
    let there = pc.id.clone();
    mac.say(json!({"op": "computers", "do": "ask", "id": there}));
    until(&mut mac, &mut pc, "not heard of", |m, _| m.other()["may"] == "asks" && m.other()["note"].as_str().is_some_and(|n| n.starts_with("PC 1 has not heard")));
    sync::link_for_test(&pc.h.base, &K, &pc.id, json!([mac.record(), pc.record()]));
    pc.h.pcs.read = None;
    until(&mut mac, &mut pc, "asked by itself", |m, p| m.other()["number"].is_string() && p.asks()["number"].is_string() && m.other()["note"] == "");
}

/// Who comes here unknown makes this computer look at the account again, soon at first and then ever more seldom.
#[test]
fn a_stranger_does_not_make_it_ask_the_account_all_the_time() {
    let (_, mut pc) = linked("often");
    let mut looks = |ago: u64| {
        pc.h.pcs.synced = Instant::now().checked_sub(Duration::from_secs(ago));
        assert!(pc.h.asks_pc(&json!({"pc": "nobody"})).err().unwrap().to_string().contains("has not heard of this computer yet"));
        pc.h.pcs.synced.is_some_and(|s| s.elapsed() < Duration::from_secs(1)) && ago > 1
    };
    assert_eq!([2, 4, 4, 7, 7, 13, 13, 301, 4].map(&mut looks), [false, true, false, true, false, true, false, true, false]);
}

#[test]
fn who_is_not_of_the_account_is_not_even_asked_about() {
    let (mut mac, mut pc) = linked("stranger");
    // not linked there
    sync::link_for_test(&pc.h.base, &K, &pc.id, json!([pc.record()]));
    let there = pc.id.clone();
    mac.say(json!({"op": "computers", "do": "ask", "id": there}));
    until(&mut mac, &mut pc, "not known", |m, _| m.other()["note"].as_str().is_some_and(|n| n.starts_with("PC 1 has not heard of this computer yet")));
    // it says it is the Mac, and has another key
    let mut other = mac.record();
    other["chats"]["key"] = json!(b64url(&seal::Key::from(&seal::Key::make().unwrap()).unwrap().public()));
    sync::link_for_test(&pc.h.base, &K, &pc.id, json!([other, pc.record()]));
    pc.h.pcs.read = None;
    mac.say(json!({"op": "computers", "do": "ask", "id": there}));
    until(&mut mac, &mut pc, "another key", |m, _| m.other()["note"] == "That is not the computer it says it is.");
    // it has not the account's secret
    sync::link_for_test(&pc.h.base, &[8; 32], &pc.id, json!([mac.record(), pc.record()]));
    pc.h.pcs.read = None;
    mac.say(json!({"op": "computers", "do": "ask", "id": there}));
    until(&mut mac, &mut pc, "another account", |m, _| m.other()["note"].as_str().is_some_and(|n| n.contains("the code is not the one")));
    assert!(pc.asks().is_null() && pc.h.phones.is_empty() && pc.said.iter().all(|v| v["asks"].is_null()));
    // and it is let in by no other door
    let hello = seal::phone::hello(&format!("pc:{}", mac.id)).unwrap();
    let (to, out) = channel::<Post>();
    pc.h.on(Ev::Phone(77, Out::new(to, 0)));
    pc.h.on(Ev::Got(77, Got::Text(hello.0.to_string())));
    let Got::Text(t) = &out.try_recv().unwrap().what else { panic!() };
    assert!(t.contains(PARTED) && t.contains(r#""gone":true"#));
    // few questions in a while (counted from here: how often the ones above were asked is the machine's speed)
    pc.h.pcs.firsts = None;
    for n in 0..ASKED + 2 {
        let (to, out) = channel::<Post>();
        pc.h.on(Ev::Phone(80 + n as u64, Out::new(to, 0)));
        let mut first = seal::phone::ask(&seal::Key::from(&seal::Key::make().unwrap()).unwrap()).unwrap().0;
        first["pc"] = json!(mac.id);
        pc.h.on(Ev::Got(80 + n as u64, Got::Text(first.to_string())));
        let Got::Text(t) = &out.try_recv().unwrap().what else { panic!() };
        assert_eq!(t.contains("Too many questions"), n >= ASKED, "{n} {t}");
    }
}

#[test]
fn a_connection_that_breaks_comes_back_and_nothing_is_done_twice() {
    let (mut mac, mut pc) = shown("breaks");
    open(&mut mac, &mut pc);
    let there = pc.id.clone();
    let n = mac.far("view").len();
    // the answer to a message gets lost: the PC did it, and the Mac asks again on the next connection
    mac.say(json!({"op": "far", "do": "ask", "pc": there, "req": 1, "v": {"op": "talk", "c": "s1", "do": {"op": "send", "text": "Once"}}}));
    let t = Instant::now();
    while !pc.said.iter().any(|v| v["op"] == "send") && t.elapsed() < Duration::from_secs(9) {
        pc.turn();
    }
    let at: Vec<u64> = pc.h.phones.keys().copied().collect();
    at.into_iter().for_each(|i| pc.h.refuse(i, &anyhow::anyhow!("the network went")));
    mac.h.pcs.waits.values_mut().for_each(|w| w.until = Instant::now() + Duration::from_secs(20));
    // (as if the answer had not come)
    while let Ok(ev) = mac.rx.recv_timeout(Duration::from_millis(300)) {
        if !matches!(&ev, Ev::Far(_, _, Said::Got(v)) if v["t"] == "re") {
            mac.h.on(ev);
        }
    }
    let looked = |p: &Side| p.said.iter().filter(|v| v["op"] == "watch" && v["on"] == true).count();
    until(&mut mac, &mut pc, "it is looked at again", |_, p| looked(p) == 2);
    pc.say(json!({"type": "view", "from": 0, "mode": "auto", "blocks": [{"kind": "prompt", "text": "Fix the import"}], "calls": [], "subagents": []}));
    until(&mut mac, &mut pc, "it is answered, and the conversation whole again", |m, _| m.far("re").iter().any(|v| v["req"] == 1 && v["v"] == true) && m.far("view").len() > n && m.far("view").last().unwrap()["whole"] == true);
    assert_eq!(pc.said.iter().filter(|v| v["op"] == "send").count(), 1);
}

#[test]
fn a_message_without_an_answer_says_whether_it_went_and_the_same_again_is_not_done_twice() {
    let (mut mac, mut pc) = shown("went");
    open(&mut mac, &mut pc);
    let there = pc.id.clone();
    let ask = |req: u64, once: &str| json!({"op": "far", "do": "ask", "pc": there, "req": req, "v": {"op": "talk", "c": "s1", "once": once, "do": {"op": "send", "text": "Once"}}});
    let sent = |p: &Side| p.said.iter().filter(|v| v["op"] == "send").count();
    let late = |m: &mut Side| {
        m.h.pcs.waits.values_mut().for_each(|w| w.until = Instant::now() - Duration::from_millis(1));
        m.h.others();
        m.turn();
    };
    // done there, and the time is over before the answer is heard
    mac.say(ask(1, "one"));
    let t = Instant::now();
    while sent(&pc) == 0 && t.elapsed() < Duration::from_secs(9) {
        pc.turn();
    }
    late(&mut mac);
    let re = |m: &Side, n: u64| m.far("re").into_iter().find(|v| v["req"] == n).cloned().unwrap_or_default();
    assert_eq!((&re(&mac, 1)["went"], re(&mac, 1)["error"].is_string()), (&json!(true), true));
    mac.say(ask(2, "one"));
    until(&mut mac, &mut pc, "the same is answered", |m, _| re(m, 2)["v"] == true);
    assert_eq!(sent(&pc), 1);
    // asked while the other computer was away
    mac.h.pcs.there.get_mut(&there).unwrap().on = false;
    mac.say(ask(3, "two"));
    late(&mut mac);
    assert_eq!((&re(&mac, 3)["went"], re(&mac, 3)["error"].is_string()), (&json!(false), true));
}

#[test]
fn a_file_goes_in_parts_and_one_that_is_gone_says_so() {
    let (mut mac, mut pc) = shown("file");
    let (there, path) = (pc.id.clone(), mac.h.base.join("photo of it.png"));
    let bytes: Vec<u8> = (0..500_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&path, &bytes).unwrap();
    let ask = |p: &Path, req: u64| json!({"op": "far", "do": "file", "pc": there, "req": req, "f": format!("abcdefgh{req}"), "path": p});
    mac.say(ask(&path, 1));
    until(&mut mac, &mut pc, "it is there", |m, _| m.far("re").iter().any(|v| v["req"] == 1));
    let at = PathBuf::from(mac.far("re")[0]["v"]["path"].as_str().unwrap());
    assert!(at.starts_with(&pc.h.base) && at.ends_with("photo-of-it.png") && std::fs::read(at).unwrap() == bytes);
    mac.say(ask(&mac.h.base.join("gone.png"), 2));
    until(&mut mac, &mut pc, "gone", |m, _| m.far("re").iter().any(|v| v["req"] == 2 && v["error"].is_string()));
    assert!(mac.h.pcs.waits.is_empty());
}

#[test]
fn unlinked_nothing_is_left_of_it_on_either_side() {
    let (mut mac, mut pc) = shown("unlinked");
    let there = pc.id.clone();
    keep_far(&mac.h.base, &there, "s1.json", &json!({})).unwrap();
    // the PC is taken off the account, as the Mac hears it
    let mut gone = pc.record();
    gone["gone"] = json!(5);
    sync::link_for_test(&mac.h.base, &K, &mac.id, json!([mac.record(), gone]));
    // and the PC itself was unlinked
    for f in ["sync.json", "others.json"] {
        std::fs::remove_file(pc.h.base.join("sync").join(f)).unwrap();
    }
    (mac.h.pcs.read, pc.h.pcs.read) = (None, Some(SystemTime::now()));
    mac.turn();
    pc.turn();
    assert!(!far_dir(&mac.h.base, &there).exists() && mac.h.conf["pcs"] == json!([]) && pc.h.conf["pcs"] == json!([]));
    until(&mut mac, &mut pc, "nobody is connected", |_, p| p.h.phones.is_empty());
    assert!(mac.h.pcs.there.is_empty() && mac.h.others_view()["list"].as_array().unwrap().len() == 1);
}

#[test]
fn a_name_that_is_a_path_leads_nowhere() {
    let b = Path::new("/base");
    for id in ["", "../../x", "/etc", "AAAAAAAAAAAAAAAAAAAA/.", ".."] {
        assert_eq!(far_dir(b, id), Path::new("/base/far/none"), "{id}");
        assert!(keep_far(b, id, "x", &json!({})).is_err());
    }
    assert!(keep_far(b, &b64url(&[1; 16]), "../x", &json!({})).is_err());
}

/// A terminal shows the others only under /resume: until then it hears who asks for it, and no computer is called for it.
#[test]
fn who_only_listens_is_told_who_asks_and_calls_nobody() {
    let (mut mac, mut pc) = linked("hear");
    pc.say(json!({"op": "computers", "do": "hear"}));
    mac.say(json!({"op": "computers", "do": "ask", "id": pc.id.clone()}));
    until(&mut mac, &mut pc, "it is asked", |_, p| p.asks()["number"].is_string());
    let ask = pc.asks()["ask"].clone();
    pc.say(json!({"op": "computers", "do": "answer", "ask": ask, "yes": true, "may": "write"}));
    until(&mut mac, &mut pc, "a yes", |m, _| m.other()["may"] == "write" && m.other()["on"] == true);
    // and the other way round: the PC may see the Mac's, and holds no line to it while it only listens
    let id = pc.id.clone();
    mac.say(json!({"op": "computers", "do": "ours", "id": id, "may": "read"}));
    until(&mut mac, &mut pc, "it hears that it may", |_, p| p.other()["may"] == "read");
    for _ in 0..20 { mac.turn(); pc.turn(); std::thread::sleep(Duration::from_millis(10)); }
    assert!(pc.h.pcs.there.values().all(|t| t.line.is_none()), "nobody looks: nobody is called");
    pc.say(json!({"op": "computers", "do": "look"}));
    until(&mut mac, &mut pc, "shown: it is called", |_, p| p.other()["on"] == true);
    // the terminal ends
    pc.say(json!({"op": "computers", "do": "hear"}));
    pc.h.on(Ev::Left(1));
    assert!(pc.h.pcs.hears.is_empty() && pc.h.pcs.looks.is_empty());
}

/// What a list's row can do on the other computer: a name, off the list, back on it, and words looked for in all of its chats.
#[test]
fn a_chat_of_the_others_is_named_taken_off_put_back_and_found() {
    let (mut mac, mut pc) = shown("row");
    let work = pc.h.base.join("shop");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(pc.h.base.join("runs.jsonl"), format!("{}\n", json!({"ts": 5, "prompt": "Fix the import", "meta": {"session_id": "s1", "cwd": work}}))).unwrap();
    let id = pc.id.clone();
    let mut n = 0;
    // one request, and its answer
    let mut ask = |mac: &mut Side, pc: &mut Side, mut v: Value| {
        n += 1;
        (v["op"], v["id"], v["req"]) = (json!("computers"), json!(id), json!(n));
        mac.say(v);
        until(mac, pc, "an answer", |m, _| m.far("re").iter().any(|v| v["req"] == n));
        mac.far("re").into_iter().find(|v| v["req"] == n).unwrap().clone()
    };
    let title = |s: &Side| crate::conversation_names(&s.h.base)["s1"].clone();
    // before its list was read once, and one that was never there
    let r = ask(&mut mac, &mut pc, json!({"do": "hide", "c": "never", "hidden": false}));
    assert_eq!(r["error"], "That conversation is not on PC 1 any more.");
    until(&mut mac, &mut pc, "its list", |_, p| p.h.list.iter().any(|r| r["id"] == "s1"));
    assert_eq!(ask(&mut mac, &mut pc, json!({"do": "rename", "c": "s1", "title": "  Import  "}))["v"], true);
    assert_eq!(title(&pc)["title"], "Import");
    assert!(title(&mac).is_null(), "its name is kept there, not here");
    assert_eq!(ask(&mut mac, &mut pc, json!({"do": "hide", "c": "s1", "hidden": true}))["v"], true);
    until(&mut mac, &mut pc, "off its list", |_, p| p.h.list.is_empty());
    assert_eq!(title(&pc)["hidden"], true);
    let r = ask(&mut mac, &mut pc, json!({"do": "rename", "c": "s1", "title": "No"}));
    assert_eq!(r["error"], "That conversation is not on PC 1 any more.");
    assert_eq!(ask(&mut mac, &mut pc, json!({"do": "hide", "c": "s1", "hidden": false}))["v"], true);
    until(&mut mac, &mut pc, "back on it", |_, p| p.h.list.iter().any(|r| r["id"] == "s1"));
    // only reading: looked for, but nothing changed
    let mine = mac.id.clone();
    pc.say(json!({"op": "computers", "do": "ours", "id": mine, "may": "read"}));
    until(&mut mac, &mut pc, "only reading", |m, _| m.other()["may"] == "read" && m.other()["on"] == true);
    for v in [json!({"do": "rename", "c": "s1", "title": "No"}), json!({"do": "hide", "c": "s1", "hidden": true})] {
        assert_eq!(ask(&mut mac, &mut pc, v)["error"], "PC 1 lets this computer only read.");
    }
    assert!(ask(&mut mac, &mut pc, json!({"do": "search", "q": "import"}))["error"].is_null());
    assert_eq!(title(&pc)["title"], "Import");
}

/// What a window asks beside a conversation, and its answer.
fn one(mac: &mut Side, pc: &mut Side, mut v: Value) -> Value {
    static N: AtomicU64 = AtomicU64::new(5000);
    let n = N.fetch_add(1, Ordering::Relaxed);
    (v["op"], v["id"], v["req"]) = (json!("computers"), json!(pc.id), json!(n));
    mac.say(v);
    let is = |v: &Value| v["req"] == n && v["type"].as_str().is_some_and(|t| t.starts_with("far_"));
    until(mac, pc, "an answer", |m, _| m.said.iter().any(is));
    mac.said.iter().find(|v| is(v)).unwrap().clone()
}

/// What a browser gets that opens `url` here, while both computers go on.
fn browse(mac: &mut Side, pc: &mut Side, url: &str) -> String {
    use std::io::Read;
    let url = url.to_string();
    let t = std::thread::spawn(move || {
        let get = |url: &str, cookie: &str| {
            let (host, path) = url.strip_prefix("http://").unwrap().split_once('/').unwrap();
            let mut c = std::net::TcpStream::connect(format!("127.0.0.1:{}", host.rsplit(':').next().unwrap())).unwrap();
            write!(c, "GET /{path} HTTP/1.1\r\nHost: {host}\r\nSec-Fetch-Dest: document\r\n{cookie}\r\n").unwrap();
            let mut b = vec![];
            let _ = c.read_to_end(&mut b);
            String::from_utf8_lossy(&b).into_owned()
        };
        let first = get(&url, "");
        let of = |k: &str| first.lines().find_map(|l| l.strip_prefix(k)).unwrap_or_else(|| panic!("{first}")).split(';').next().unwrap().to_string();
        let host = &url[..url[7..].find('/').unwrap() + 7];
        get(&format!("{host}{}", of("Location: ")), &format!("Cookie: {}\r\n", of("Set-Cookie: ")))
    });
    until(mac, pc, "the page", |_, _| t.is_finished());
    t.join().unwrap()
}

/// A folder tazuna worked in on the PC, with a page in it.
fn work(mac: &mut Side, pc: &mut Side) -> PathBuf {
    let work = crate::platform::plain_path(pc.h.base.canonicalize().unwrap()).join("shop");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("report.html"), "<h1>Shop</h1>").unwrap();
    std::fs::write(work.join(".env"), "KEY=1").unwrap();
    std::fs::write(pc.h.base.join("runs.jsonl"), format!("{}\n", json!({"ts": 5, "prompt": "Fix the import", "meta": {"session_id": "s1", "cwd": work}}))).unwrap();
    // (one that is being read already may have begun before)
    let since = Instant::now();
    while !pc.h.list.iter().any(|r| r["id"] == "s1") {
        assert!(since.elapsed() < Duration::from_secs(10), "its list");
        pc.h.read_list();
        (0..20).for_each(|_| {
            mac.turn();
            pc.turn();
            std::thread::sleep(Duration::from_millis(5));
        });
    }
    until(mac, pc, "the way for pages", |m, p| m.h.ways.has(&p.id).is_some());
    work
}

#[test]
fn a_page_there_opens_here_and_says_when_it_changed() {
    let (mut mac, mut pc) = shown("page");
    let work = work(&mut mac, &mut pc);
    let at = format!("@{}|{}", pc.id, work.display());
    let page = |file: &str| json!({"do": "page", "dir": at, "file": file});
    let a = one(&mut mac, &mut pc, page("report.html"));
    assert_eq!((a["type"].clone(), a["ok"].clone(), a["page"]["root"].clone(), a["page"]["pc"].clone()), (json!("far_page"), json!(true), json!(work), json!(pc.id)), "{a}");
    let got = browse(&mut mac, &mut pc, a["url"].as_str().unwrap());
    assert!(got.contains(" 200 ") && got.ends_with("<h1>Shop</h1>"), "{got}");
    let changed = json!({"do": "changed", "origin": a["page"]["origin"]});
    assert_eq!(one(&mut mac, &mut pc, changed.clone())["yes"], false);
    std::fs::write(work.join("report.html"), "<h1>The shop</h1>").unwrap();
    assert_eq!(one(&mut mac, &mut pc, changed.clone())["yes"], true);
    assert_eq!(one(&mut mac, &mut pc, json!({"do": "changed", "origin": "http://127.0.0.1:1"}))["yes"], false, "one that is not known");
    // what is not shown, each in a sentence
    std::fs::write(pc.h.base.join("beside.html"), "x").unwrap();
    for (v, say) in [
        (page("nothing.html"), "nothing.html"),
        (page(".env"), "hidden"),
        (json!({"do": "page", "dir": format!("@{}|/etc", pc.id), "file": "hosts"}), "has not worked in that folder"),
    ] {
        let a = one(&mut mac, &mut pc, v);
        assert!(a["ok"] == false && a["url"].is_null() && a["error"].as_str().unwrap().to_lowercase().contains(say), "{say}: {a}");
    }
    // only reading: the folder's pages, and beside it what the conversation shows alone
    let mine = mac.id.clone();
    pc.say(json!({"op": "computers", "do": "ours", "id": mine, "may": "read"}));
    until(&mut mac, &mut pc, "only reading", |m, p| m.other()["may"] == "read" && m.other()["on"] == true && m.h.ways.has(&p.id).is_some());
    assert_eq!(one(&mut mac, &mut pc, page("report.html"))["ok"], true);
    let beside = crate::platform::plain_path(pc.h.base.canonicalize().unwrap()).join("beside.html");
    assert_eq!(one(&mut mac, &mut pc, page(beside.to_str().unwrap()))["ok"], false);
    // it cannot be reached
    let id = pc.id.clone();
    mac.say(json!({"op": "computers", "do": "leave", "id": id}));
    until(&mut mac, &mut pc, "left", |m, _| m.other()["may"] == "off");
    assert!(mac.h.ways.has(&id).is_none());
    let port = a["page"]["origin"].as_str().unwrap().rsplit(':').next().unwrap().parse::<u16>().unwrap();
    until(&mut mac, &mut pc, "nothing of it is open here any more", |_, _| std::net::TcpStream::connect(("127.0.0.1", port)).is_err());
}

#[test]
fn what_runs_there_opens_here_for_one_that_may_answer() {
    let (mut mac, mut pc) = shown("ports");
    work(&mut mac, &mut pc);
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            // (one that only looks whether something answers says nothing)
            let Ok((first, _)) = ws::head(&mut c) else { continue };
            let _ = c.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\nasked {first}").as_bytes());
        }
    });
    let a = one(&mut mac, &mut pc, json!({"do": "servers"}));
    assert!(a["type"] == "far_servers" && a["ok"] == true && a["servers"].is_array(), "{a}");
    let a = one(&mut mac, &mut pc, json!({"do": "page", "server": format!("localhost:{port}"), "path": "/cart?a=1"}));
    assert_eq!((a["ok"].clone(), a["page"]["server"].clone()), (json!(true), json!(format!("localhost:{port}"))), "{a}");
    assert!(browse(&mut mac, &mut pc, a["url"].as_str().unwrap()).ends_with("asked GET /cart?a=1 HTTP/1.1"));
    let a = one(&mut mac, &mut pc, json!({"do": "page", "server": "localhost:1", "path": "/"}));
    assert!(a["ok"] == false && a["error"].as_str().unwrap().contains('1'), "{a}");
    let mine = mac.id.clone();
    pc.say(json!({"op": "computers", "do": "ours", "id": mine, "may": "read"}));
    until(&mut mac, &mut pc, "only reading", |m, _| m.other()["may"] == "read" && m.other()["on"] == true);
    let a = one(&mut mac, &mut pc, json!({"do": "page", "server": format!("localhost:{port}"), "path": "/"}));
    assert!(a["error"].as_str().unwrap().contains("Read and answer"), "{a}");
    assert_eq!(one(&mut mac, &mut pc, json!({"do": "servers"}))["servers"], json!([]));
}

#[test]
fn a_terminal_goes_on_where_the_line_stood_anew_without_a_word() {
    use crate::phone::shells::tests::{SUM, Term, there};
    let (mut mac, mut pc) = shown("woke");
    pc.h.shells = there();
    let (id, mine) = (pc.id.clone(), mac.id.clone());
    let work = work(&mut mac, &mut pc);
    pc.say(json!({"op": "computers", "do": "ours_term", "id": mine, "on": true}));
    until(&mut mac, &mut pc, "it may", |m, _| m.other()["term"] == "yes");
    let sums = |mac: &mut Side, pc: &mut Side, mut t: Term| {
        let works = std::thread::spawn(move || {
            t.heard.clear();
            t.types(SUM);
            t.until("42");
            t
        });
        until(mac, pc, "it works", |_, _| works.is_finished());
        works.join().unwrap()
    };
    let t = Term::new(&mac.h.ways, &mac.h.closed, &id, &work);
    let t = sums(&mut mac, &mut pc, t);
    // the Mac slept: its lines are called anew, and none said that it was gone
    let was = mac.h.ways.has(&id).unwrap();
    mac.h.woke();
    until(&mut mac, &mut pc, "another line", |m, _| m.h.ways.has(&id).is_some_and(|w| !Arc::ptr_eq(&w, &was)));
    let t = sums(&mut mac, &mut pc, t);
    // only reading from now on: what is open is told so at once, over the line that stays
    let page = one(&mut mac, &mut pc, json!({"do": "page", "dir": format!("@{id}|{}", work.display()), "file": "report.html"}));
    let was = mac.h.ways.has(&id).unwrap();
    let ends = std::thread::spawn(move || { let mut t: Term = t; String::from_utf8(t.next(crate::pty::NONE)).unwrap() });
    pc.say(json!({"op": "computers", "do": "ours", "id": mine, "may": "read"}));
    until(&mut mac, &mut pc, "the terminal is told", |_, _| ends.is_finished());
    assert_eq!(ends.join().unwrap(), "PC 1 gives this computer no terminal.");
    assert!(Arc::ptr_eq(&mac.h.ways.has(&id).unwrap(), &was) && browse(&mut mac, &mut pc, page["url"].as_str().unwrap()).contains(" 200 "));
}

#[test]
fn a_terminal_there_waits_for_a_yes_of_its_own() {
    use crate::phone::shells::tests::{SUM, Term, there};
    let (mut mac, mut pc) = shown("term");
    pc.h.shells = there();
    let (id, mine) = (pc.id.clone(), mac.id.clone());
    let work = work(&mut mac, &mut pc);
    let term = |t: &str| json!({"op": "computers", "do": t, "id": id});
    assert_eq!((mac.other()["term"].clone(), pc.other()["ours_term"].clone()), (json!("no"), json!(false)));
    // without it none begins, whatever is asked
    let mut t = Term::new(&mac.h.ways, &mac.h.closed, &id, &work);
    let hears = std::thread::spawn(move || String::from_utf8(t.next(crate::pty::NONE)).unwrap());
    until(&mut mac, &mut pc, "a refusal", |_, _| hears.is_finished());
    assert_eq!(hears.join().unwrap(), "PC 1 gives this computer no terminal.");
    // no; asked again and left; asked again, and yes
    mac.say(term("term"));
    until(&mut mac, &mut pc, "it asks", |m, p| m.other()["term"] == "asks" && p.asks()["term"] == true);
    assert_eq!((pc.asks()["name"].clone(), pc.asks()["id"].clone()), (json!("Mac"), json!(mine)));
    let ask = pc.asks()["ask"].clone();
    pc.say(json!({"op": "computers", "do": "answer", "ask": ask, "yes": false}));
    until(&mut mac, &mut pc, "no", |m, p| m.other()["term"] == "no" && m.other()["term_note"] == "PC 1 said no." && p.asks().is_null());
    mac.say(term("term"));
    until(&mut mac, &mut pc, "it asks again", |m, p| m.other()["term"] == "asks" && m.other()["term_note"] == "" && p.asks()["term"] == true);
    mac.say(term("term_leave"));
    until(&mut mac, &mut pc, "it does not ask any more", |m, p| m.other()["term"] == "no" && p.asks().is_null());
    pc.say(json!({"op": "computers", "do": "answer", "ask": ask, "yes": true}));
    until(&mut mac, &mut pc, "an old question allows nothing", |_, p| p.other()["ours_term"] == false);
    mac.say(term("term"));
    until(&mut mac, &mut pc, "and again", |_, p| p.asks()["term"] == true);
    let ask = pc.asks()["ask"].clone();
    pc.say(json!({"op": "computers", "do": "answer", "ask": ask, "yes": true}));
    until(&mut mac, &mut pc, "yes", |m, p| m.other()["term"] == "yes" && p.other()["ours_term"] == true);
    assert_eq!(mac.h.pcs.there[&id].rows.len(), 1, "its chats are listed as before");
    // its shell runs, until it is taken away there
    let mut t = Term::new(&mac.h.ways, &mac.h.closed, &id, &work);
    let works = std::thread::spawn(move || {
        t.types(SUM);
        t.until("42");
        t
    });
    until(&mut mac, &mut pc, "it works", |_, _| works.is_finished());
    let mut t: Term = works.join().unwrap();
    assert!(pc.h.shells.any());
    pc.say(json!({"op": "computers", "do": "ours_term", "id": mine, "on": false}));
    assert!(!pc.h.shells.any());
    let hears = std::thread::spawn(move || t.next(crate::pty::NONE));
    until(&mut mac, &mut pc, "taken away", |m, _| m.other()["term"] == "no" && hears.is_finished());
    // given again by the switch there; gone with the yes to answering, and not back with that
    pc.say(json!({"op": "computers", "do": "ours_term", "id": mine, "on": true}));
    until(&mut mac, &mut pc, "given", |m, _| m.other()["term"] == "yes");
    mac.h.closed.lock().unwrap().push((id.clone(), "a shell closed here".into()));
    pc.say(json!({"op": "computers", "do": "ours", "id": mine, "may": "read"}));
    until(&mut mac, &mut pc, "only reading", |m, p| m.other()["may"] == "read" && m.other()["term"] == "no" && p.other()["ours_term"] == false);
    pc.say(json!({"op": "computers", "do": "ours_term", "id": mine, "on": true}));
    until(&mut mac, &mut pc, "not without the other yes", |_, p| p.other()["note"].as_str().is_some_and(|n| n.contains("read and answer first")));
    mac.say(term("term"));
    until(&mut mac, &mut pc, "not even asked", |m, _| m.other()["term_note"] == "PC 1 lets this computer only read.");
    assert!(pc.asks().is_null());
    pc.say(json!({"op": "computers", "do": "ours", "id": mine, "may": "write"}));
    until(&mut mac, &mut pc, "answering again", |m, _| m.other()["may"] == "write" && m.other()["on"] == true);
    assert_eq!(mac.other()["term"], "no");
}

/// A shell that was closed here while its computer could not be reached is closed there as soon as it can.
#[test]
fn a_shell_closed_in_between_is_closed_there_later_and_an_older_tazuna_has_none() {
    use crate::phone::shells::tests::{SUM, Term, there};
    let (mut mac, mut pc) = shown("shut");
    pc.h.shells = there();
    let (id, mine) = (pc.id.clone(), mac.id.clone());
    let work = work(&mut mac, &mut pc);
    pc.say(json!({"op": "computers", "do": "ours_term", "id": mine, "on": true}));
    until(&mut mac, &mut pc, "given", |m, _| m.other()["term"] == "yes");
    let mut t = Term::new(&mac.h.ways, &mac.h.closed, &id, &work);
    let works = std::thread::spawn(move || {
        t.types(SUM);
        t.until("42");
        t
    });
    until(&mut mac, &mut pc, "it works", |_, _| works.is_finished());
    // the line breaks, and it is closed
    let on: Vec<u64> = pc.h.phones.keys().copied().collect();
    on.into_iter().for_each(|i| pc.h.refuse(i, &anyhow::anyhow!("the network went")));
    let t = Instant::now();
    while mac.h.ways.has(&id).is_some() {
        assert!(t.elapsed() < Duration::from_secs(5));
        mac.turn();
    }
    drop(works.join().unwrap());
    while mac.h.closed.lock().unwrap().is_empty() {
        assert!(t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(pc.h.shells.any());
    until(&mut mac, &mut pc, "closed there", |m, p| !p.h.shells.any() && m.h.closed.lock().unwrap().is_empty());
    // one that says nothing of terminals
    mac.h.keep_pc(&id, |p| p["gives_term"] = Value::Null);
    mac.h.knows_term(&id, None);
    assert!(mac.h.others_view()["list"][1]["term"].is_null());
}
