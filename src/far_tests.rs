use super::*;

const PC: &str = "AgICAgICAgICAgICAgICAg";

fn far(name: &str, dir: &str) -> Far {
    let b = std::env::temp_dir().join(format!("tz-far-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&b);
    std::fs::create_dir_all(&b).unwrap();
    Far::of(&b, &format!("@{PC}|{dir}")).unwrap()
}

fn state(on: bool, may: &str) -> Value {
    json!({"t": "state", "pc": PC, "name": "PC 1", "on": on, "may": may})
}

fn view(n: u64, blocks: Value) -> Value {
    json!({"t": "view", "c": "s1", "n": n, "whole": n == 1, "from": 0, "blocks": blocks, "calls_from": 0, "calls": [], "subagents_from": 0, "subagents": [], "top": {"session_id": "s1", "mode": "auto", "activity": "Text"}})
}

/// What the other computer is asked to do in the conversation.
fn done(o: &Out) -> Vec<Value> {
    o.host.iter().filter(|v| v["do"] == "ask").map(|v| v["v"]["do"].clone()).collect()
}

#[test]
fn what_was_seen_is_there_at_once_and_stays_while_its_computer_is_away() {
    let mut f = far("kept", "/work");
    f.op(&json!({"op": "resume", "id": "s1"}));
    f.hear(&state(true, "write"));
    let o = f.hear(&view(1, json!([{"kind": "prompt", "text": "hi"}, {"kind": "text", "text": "Hel", "live": true}])));
    assert_eq!(o.window, [json!({"type": "resumed", "id": "s1"})], "said before the view that has it");
    let v = f.view(&json!([])).unwrap();
    assert_eq!((&v["blocks"][1]["text"], &v["session_id"], f.view(&json!([]))), (&json!("Hel"), &json!("s1"), None));
    f.kept_at = Instant::now() - EACH * 2;
    assert_eq!(f.pass(true).host, [json!({"op": "far", "do": "kept", "pc": PC, "c": "s1"})]);
    // out of reach: as it was, and nothing runs any more as far as one can see
    f.hear(&state(false, "write"));
    assert_eq!(f.view(&json!([])).unwrap()["blocks"][0]["live"], false);
    // another window, later: the list has it by a newer name
    keep_far(&f.base, PC, "list.json", &json!({"root": "/me", "rows": [{"id": "s2", "ids": ["s1", "s2"], "dir": "/work"}]})).unwrap();
    let mut g = Far::of(&f.base.clone(), &format!("@{PC}|/work")).unwrap();
    let o = g.op(&json!({"op": "resume", "id": "s2"})).unwrap();
    assert_eq!((o.window, &g.view(&json!([])).unwrap()["blocks"][1]["text"]), (vec![json!({"type": "resumed", "id": "s2"})], &json!("Hel")));
    assert_eq!((o.host.len(), g.begin()), (0, vec![json!({"op": "far", "do": "open", "pc": PC, "c": "s2", "dir": "/work"})]), "asked for once the host is there");
    // it lets this one see nothing any more: nothing of it is left, nor written again
    g.hear(&state(true, "off"));
    g.kept_at = Instant::now() - EACH * 2;
    assert!(g.pass(true).host.is_empty() && !far_dir(&g.base, PC).exists());
}

#[test]
fn a_message_goes_there_and_comes_back_where_it_cannot() {
    let mut f = far("send", "/work");
    f.op(&json!({"op": "resume", "id": "s1"}));
    let send = json!({"op": "send", "text": "Go on", "draft": {"text": "Go on", "files": []}});
    // out of reach, only for reading, not shown any more
    for (st, why) in [(state(false, "write"), "PC 1 cannot be reached now."), (state(true, "read"), "PC 1 lets this computer only read.")] {
        f.hear(&st);
        let o = f.op(&send).unwrap();
        assert_eq!((done(&o), &o.window[0]["type"], &o.window[0]["text"]), (vec![], &json!("send_rejected"), &json!("Go on")));
        assert_eq!(f.view(&json!([])).unwrap()["blocks"], json!([{"kind": "notice", "error": true, "text": why}]));
    }
    f.hear(&state(true, "write"));
    let o = f.op(&send).unwrap();
    assert_eq!(done(&o), [json!({"op": "send", "text": "Go on", "draft": {"earlier": null}})]);
    let once = o.host[0]["v"]["once"].as_str().unwrap().to_string();
    assert_eq!(f.view(&json!([])).unwrap()["blocks"], json!([{"kind": "prompt", "text": "Go on"}]), "there at once, and what was said before is gone");
    // refused there: once back in the box
    let req = o.host[0]["req"].clone();
    let no = json!({"t": "re", "req": req, "error": "PC 1 is still opening this conversation."});
    assert_eq!((f.hear(&no).window.len(), f.hear(&no).window.len()), (1, 0));
    assert_eq!(f.view(&json!([])).unwrap()["blocks"][0]["kind"], "notice");
    // the host here ended before it said what became of one: told again, and done once
    let o = f.op(&send).unwrap();
    let mine = &o.host[0]["v"]["once"];
    assert!(*mine != json!(once) && f.begin().iter().filter(|v| v["v"]["once"] == *mine).count() == 1);
    f.hear(&json!({"t": "re", "req": o.host[0]["req"], "v": true}));
    assert_eq!(f.begin().len(), 1, "only the conversation");
    // it is in the conversation there: shown once
    f.hear(&view(1, json!([{"kind": "prompt", "text": "Go on"}])));
    f.pass(true);
    assert_eq!(f.view(&json!([])).unwrap()["blocks"], json!([{"kind": "prompt", "text": "Go on"}]));
    assert_eq!(f.hear(&json!({"t": "back", "text": "Go on"})).window, [json!({"type": "send_rejected", "text": "Go on"})]);
}

#[test]
fn a_message_that_may_have_arrived_says_so_and_the_same_one_again_keeps_its_name() {
    let mut f = far("unsure", "/work");
    f.op(&json!({"op": "resume", "id": "s1"}));
    f.hear(&state(true, "write"));
    let send = |f: &mut Far, t: &str| f.op(&json!({"op": "send", "text": t})).unwrap().host.remove(0);
    let gone = |f: &mut Far, v: &Value, went: bool| f.hear(&json!({"t": "re", "req": v["req"], "error": "PC 1 cannot be reached.", "went": went})).window;
    let notes = |f: &mut Far| { f.touch(); f.view(&json!([])).unwrap()["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "notice").map(|b| b["text"].as_str().unwrap().to_string()).collect::<Vec<_>>() };
    let first = send(&mut f, "Go on");
    assert_eq!(gone(&mut f, &first, true), [json!({"type": "send_rejected", "text": "Go on"})], "back in the box");
    assert_eq!(notes(&mut f), ["PC 1 went away before it could answer. Look whether your message arrived there before you send it again."]);
    let again = send(&mut f, "Go on");
    assert_eq!(again["v"]["once"], first["v"]["once"]);
    // it was taken, or known already: the next one with these words is one of its own
    f.hear(&json!({"t": "re", "req": again["req"], "v": true}));
    let third = send(&mut f, "Go on");
    assert_ne!(third["v"]["once"], first["v"]["once"]);
    // other words, or one that never went, are not that message
    gone(&mut f, &third, true);
    assert_ne!(send(&mut f, "Go on, but slower")["v"]["once"], third["v"]["once"]);
    let fourth = send(&mut f, "Go on");
    assert_ne!(fourth["v"]["once"], third["v"]["once"]);
    gone(&mut f, &fourth, false);
    assert_eq!(notes(&mut f), ["not sent: PC 1 cannot be reached."]);
    assert_ne!(send(&mut f, "Go on")["v"]["once"], fourth["v"]["once"]);
}

#[test]
fn its_files_go_first_and_are_named_as_they_lie_there() {
    let mut f = far("files", "~");
    f.op(&json!({"op": "resume", "id": "s1"}));
    f.hear(&state(true, "write"));
    let (a, b) = (f.base.join("a.png"), f.base.join("a.png.png"));
    for p in [&a, &b] {
        std::fs::write(p, "x").unwrap();
    }
    let t = format!("Look at /etc/hosts and these\n\n\"{}\" \"{}\"", a.display(), b.display());
    let o = f.op(&json!({"op": "send", "text": t, "agent": true})).unwrap();
    let paths: Vec<&str> = o.host.iter().map(|v| v["path"].as_str().unwrap()).collect();
    assert_eq!(paths, [a.to_str().unwrap(), b.to_str().unwrap()], "these two, not the one that is only spoken of");
    assert!(o.host.iter().all(|v| v["f"].as_str().unwrap().len() >= 8 && v["f"].as_str().unwrap().bytes().all(|b| b.is_ascii_alphanumeric())));
    let there = |o: &Out, i: usize, p: &str| json!({"t": "re", "req": o.host[i]["req"], "v": {"path": p}});
    assert!(f.hear(&there(&o, 1, r"C:\in\b.png")).host.is_empty(), "one is still on its way");
    let gone = f.hear(&there(&o, 0, r"C:\in\a.png"));
    assert_eq!(done(&gone), [json!({"op": "send", "agent": true, "draft": {"earlier": null}, "text": "Look at /etc/hosts and these\n\n\"C:\\in\\a.png\" \"C:\\in\\b.png\""})]);
    // one that does not arrive
    let o = f.op(&json!({"op": "send", "text": t})).unwrap();
    let w = f.hear(&json!({"t": "re", "req": o.host[0]["req"], "error": "PC 1 cannot be reached."})).window;
    assert_eq!((w[0]["type"].as_str(), w[0]["text"].as_str()), (Some("send_rejected"), Some(t.as_str())));
    assert!(f.hear(&there(&o, 1, "/x")).host.is_empty() && f.hear(&there(&o, 0, "/x")).host.is_empty(), "it does not go after all");
}

#[test]
fn a_new_conversation_starts_there_and_takes_what_was_written_meanwhile() {
    let mut f = far("new", "~");
    assert_eq!((f.view(&json!([])).unwrap()["profile"].clone(), f.pass(true).host), (json!("chat"), vec![]), "its page is there, and it may be an earlier one yet");
    f.began = Instant::now() - NEW * 2;
    let ask = f.pass(true).host;
    assert_eq!((&ask[0]["v"]["op"], &ask[0]["v"]["dir"], f.pass(true).host.len()), (&json!("new"), &json!("~"), 0));
    // the model picked and the message sent before it is even known how that computer stands, in this order
    assert!(f.op(&json!({"op": "model", "model": "m"})).unwrap().host.is_empty());
    f.hear(&json!({"t": "state", "pc": PC, "name": "PC 1", "on": null, "may": "write"}));
    f.hear(&state(true, "write"));
    assert_eq!(done(&f.op(&json!({"op": "send", "text": "First"})).unwrap()), Vec::<Value>::new());
    assert_eq!((f.view(&json!([])).unwrap()["blocks"].clone(), f.pass(true).host.len()), (json!([{"kind": "prompt", "text": "First"}]), 0));
    f.hear(&json!({"t": "re", "req": {"new": true}, "v": {"c": "new-1-1"}}));
    let o = f.pass(true);
    assert_eq!((done(&o)[0]["op"].clone(), done(&o)[1]["text"].clone(), &o.host[1]["v"]["c"]), (json!("model"), json!("First"), &json!("new-1-1")));
    f.hear(&json!({"t": "re", "req": o.host[1]["req"], "v": true}));
    // kept once it has a name of its own
    let mut v = view(1, json!([{"kind": "prompt", "text": "First"}]));
    (v["c"], v["top"]["session_id"]) = (json!("new-1-1"), Value::Null);
    f.hear(&v);
    f.kept_at = Instant::now() - EACH * 2;
    assert!(f.pass(true).host.is_empty());
    // tazuna started again over there: it knows the conversation by its own name alone
    assert_eq!(f.hear(&json!({"t": "lost", "c": "new-1-1", "why": "gone"})).host.len(), 0, "not one that has none yet");
    v["top"]["session_id"] = json!("s7");
    f.hear(&v);
    let o = f.hear(&json!({"t": "lost", "c": "new-1-1", "why": "gone"}));
    assert_eq!(o.host, [json!({"op": "far", "do": "close", "pc": PC, "c": "new-1-1"}), json!({"op": "far", "do": "open", "pc": PC, "c": "s7", "dir": "~"})]);
    (v["c"], v["whole"]) = (json!("s7"), json!(true));
    f.hear(&v);
    assert_eq!(f.view(&json!([])).unwrap()["blocks"], json!([{"kind": "prompt", "text": "First"}, {"kind": "notice", "error": true, "text": "gone"}]));
    assert_eq!(done(&f.op(&json!({"op": "interrupt"})).unwrap()).len(), 1);
    // the other computer cannot start one: said, the message is back in the box, and the next one tries it again
    let mut g = far("new2", "/gone");
    g.began = Instant::now() - NEW * 2;
    g.pass(true);
    g.hear(&state(true, "write"));
    let send = json!({"op": "send", "text": "Hello"});
    g.op(&send);
    let o = g.hear(&json!({"t": "re", "req": {"new": true}, "error": "that folder is gone"}));
    assert_eq!((&o.window[0]["text"], &g.view(&json!([])).unwrap()["blocks"], g.pass(true).host.len()), (&json!("Hello"), &json!([{"kind": "notice", "error": true, "text": "that folder is gone"}]), 0));
    g.op(&send);
    g.began = Instant::now() - NEW * 2;
    assert_eq!(g.pass(true).host[0]["v"]["op"], "new");
    // nobody says how it stands: it is not waited for without an end
    let mut h = far("new3", "/work");
    h.op(&send);
    assert!(h.pass(false).window.is_empty());
    h.since = Instant::now() - PATIENT * 2;
    assert_eq!((&h.pass(false).window[0]["text"], &h.view(&json!([])).unwrap()["blocks"][0]["text"]), (&json!("Hello"), &json!("That computer cannot be reached now.")));
}

/// A row of the list clicked just after the window had asked for a new conversation: it opened, and the empty one came in its
/// place as its answer did (seen in the check of two computers, in every third run).
#[test]
fn one_chosen_while_a_new_one_starts_is_the_one_that_stays() {
    let close = json!({"op": "far", "do": "close", "pc": PC, "c": "new-7"});
    let new = |f: &mut Far| {
        f.hear(&state(true, "write"));
        f.begin();
        f.began -= NEW * 2;
        f.pass(true).host.into_iter().find(|v| v["v"]["op"] == "new").expect("asked for")
    };
    let answer = |o: &Value| json!({"t": "re", "req": o["req"], "v": {"c": "new-7"}});
    // before the answer
    let mut f = far("chosen", "/work");
    let asked = new(&mut f);
    let o = f.op(&json!({"op": "resume", "id": "s1"})).unwrap();
    assert_eq!(o.host, [json!({"op": "far", "do": "open", "pc": PC, "c": "s1", "dir": "/work"})], "and the new one is not asked for again");
    assert_eq!((f.hear(&answer(&asked)).host, f.c.as_deref()), (vec![close.clone()], Some("s1")), "the empty one ends there");
    assert_eq!(f.hear(&view(1, json!([{"kind": "prompt", "text": "hi"}]))).window, [json!({"type": "resumed", "id": "s1"})]);
    // that could not start: nobody asks
    let mut f = far("chosen-no", "/work");
    let asked = new(&mut f);
    f.op(&json!({"op": "resume", "id": "s1"}));
    let o = f.hear(&json!({"t": "re", "req": asked["req"], "error": "no such folder"}));
    assert!(o.host.is_empty() && o.window.is_empty() && f.notes.is_empty() && !f.failed);
    // after it
    let mut f = far("chosen-late", "/work");
    let asked = new(&mut f);
    f.hear(&answer(&asked));
    assert_eq!(f.op(&json!({"op": "resume", "id": "s1"})).unwrap().host, [close, json!({"op": "far", "do": "open", "pc": PC, "c": "s1", "dir": "/work"})]);
    // the same answer twice closes nothing
    let mut f = far("chosen-twice", "/work");
    let asked = new(&mut f);
    f.hear(&answer(&asked));
    assert!(f.hear(&answer(&asked)).host.is_empty() && f.c.as_deref() == Some("new-7"));
}

#[test]
fn what_belongs_to_this_computer_is_answered_here() {
    let mut f = far("ops", "/work");
    f.op(&json!({"op": "resume", "id": "s1"}));
    f.hear(&state(true, "write"));
    for op in ["sessions", "settings", "usage", "login", "phone", "sync", "computers", "automations", "quit", "mcp", "rename", "search_sessions", "chats", "spend_cap"] {
        assert!(f.op(&json!({"op": op})).is_none(), "{op}");
    }
    for op in READS.iter().chain(&WRITES).filter(|o| **o != "send") {
        let o = f.op(&json!({"op": op, "x": 1})).unwrap();
        let want = if *op == "refresh_model_list" { json!({"op": "models"}) } else { json!({"op": op, "x": 1}) };
        assert_eq!(done(&o), [want], "{op}");
    }
    // each of them is one the host there takes
    for op in READS.iter().chain(&WRITES).filter(|o| **o != "refresh_model_list") {
        assert!(crate::phone::link::may_pc(&json!({"op": op, "mode": "ask", "id": "q", "do": "use"}), true), "{op}");
        assert_eq!(crate::phone::link::may_pc(&json!({"op": op, "mode": "ask", "id": "q", "do": "use"}), false), READS.contains(op), "{op}");
    }
    let said = |f: &mut Far, v: Value| { f.notes.clear(); let o = f.op(&v).unwrap(); assert!(o.host.is_empty() && o.window.is_empty(), "{v}"); f.notes.first().map(|n| text(n, "text")) };
    for op in THERE {
        assert_eq!(said(&mut f, json!({"op": op})).as_deref(), Some("That is only done on PC 1 itself."), "{op}");
    }
    assert_eq!(said(&mut f, json!({"op": "mode", "mode": "full"})).as_deref(), Some("Full is chosen on PC 1 itself."));
    assert_eq!((said(&mut f, json!({"op": "pr"})), said(&mut f, json!({"op": "model", "restore": true}))), (None, None));
    // away: a review says why it does not come, the rest that nothing can be done
    f.hear(&state(false, "write"));
    let o = f.op(&json!({"op": "review", "scope": "turn", "turn": 2})).unwrap();
    assert_eq!((&o.window[0]["type"], &o.window[0]["turn"], &o.window[0]["error"]), (&json!("review"), &json!(2), &json!("PC 1 cannot be reached now.")));
    assert_eq!(said(&mut f, json!({"op": "undo", "turn": 0})).as_deref(), Some("PC 1 cannot be reached now."));
    // what is known of a model's sellers is asked there, where the model runs (until 0.30.6 it was asked here, and the list
    // said that Antseed's explorer had not answered); why it does not come is the list's to say, not the conversation's
    let ask = json!({"op": "seller_facts", "model": "m", "url": "u", "req": 7});
    let o = f.op(&ask).unwrap();
    assert_eq!((&o.window[0]["type"], &o.window[0]["req"], &o.window[0]["done"], &o.window[0]["error"]), (&json!("seller_facts"), &json!(7), &json!(true), &json!("PC 1 cannot be reached now.")));
    f.hear(&state(true, "write"));
    f.notes.clear();
    let o = f.op(&ask).unwrap();
    assert_eq!(done(&o), [ask]);
    let line = json!({"type": "seller_facts", "req": 7, "facts": {"sellers": {}}, "done": true});
    assert_eq!(f.hear(&json!({"t": "said", "line": line})).window, [line]);
    let o = f.hear(&json!({"t": "re", "req": o.host[0]["req"], "error": "That is only done on PC 1 itself."}));
    assert_eq!((&o.window[0]["req"], &o.window[0]["error"], f.notes.len()), (&json!(7), &json!("PC 1 cannot tell yet what is known of its sellers. Update tazuna there."), 0));
    // an answer that went wrong is said, one that came is the window's
    f.notes.clear();
    f.hear(&json!({"t": "re", "req": {"op": "undo"}, "error": "no"}));
    assert_eq!(f.notes.len(), 1);
    assert_eq!(f.hear(&json!({"t": "said", "c": "s1", "line": {"type": "models"}})).window, [json!({"type": "models"})]);
}

#[test]
fn news_that_got_lost_are_asked_for_again() {
    let mut f = far("again", "/work");
    f.op(&json!({"op": "resume", "id": "s1"}));
    f.hear(&state(true, "write"));
    f.hear(&view(1, json!([{"kind": "prompt", "text": "hi"}])));
    f.view(&json!([]));
    let o = f.hear(&json!({"t": "view", "c": "s1", "n": 3, "from": 1, "blocks": []}));
    assert_eq!((&o.host[0]["do"], f.view(&json!([]))), (&json!("again"), None));
    f.hear(&json!({"t": "view", "c": "another", "n": 1, "whole": true, "from": 0, "blocks": []}));
    assert!(f.view(&json!([])).is_none(), "another conversation's");
    // all of it again, to the window too; and what this computer said stands behind it
    f.hear(&view(1, json!([{"kind": "prompt", "text": "hi"}, {"kind": "done"}])));
    let v = f.view(&json!([{"kind": "notice", "text": "mode: ask", "error": false}, {"kind": "notice", "text": "here", "error": true}])).unwrap();
    assert_eq!((&v["from"], v["blocks"].as_array().unwrap().len(), &v["blocks"][2]["text"]), (&json!(0), 3, &json!("here")));
}

#[test]
fn the_lists_of_other_computers_stand_beside_the_ones_here() {
    let f = far("lists", "~");
    keep_far(&f.base, PC, "list.json", &json!({"root": "C:/Users/me", "rows": [{"id": "a", "ids": ["a"], "dir": "C:/Users/me", "title": "A quiet fan", "at": 5, "n": 2, "model": "m"},
        {"id": "b", "ids": ["b"], "dir": "C:/code/shop", "title": "Old", "at": 1}, {"id": "c", "ids": ["c"], "dir": "C:/code/shop", "title": "New", "at": 9}]})).unwrap();
    let (home, shop) = (format!("@{PC}|~"), format!("@{PC}|C:/code/shop"));
    let l = lists(&f.base, &[&home, &shop, "/here", "@nobody|/x"]);
    assert_eq!((l.len(), &l[0]["dir"], &l[0]["list"][0]["first"], &l[2]["list"]), (3, &json!(home), &json!("A quiet fan"), &json!([])));
    assert_eq!((&l[1]["list"][0]["first"], &l[1]["counts"][""]), (&json!("New"), &json!(2)));
    let hits = found(&f.base, PC, &json!([{"id": "a", "dir": "C:/Users/me"}, {"id": "b", "dir": "C:/code/shop"}]));
    assert_eq!((&hits[0]["dir"], &hits[1]["dir"]), (&json!(home), &json!(shop)));
    // (Windows takes a folder with either stroke, its list has one)
    let same = lists(&f.base, &[&format!(r"@{PC}|C:\code\shop")]);
    assert_eq!((&same[0]["counts"], same[0]["dir"].as_str()), (&l[1]["counts"], Some(&*format!(r"@{PC}|C:\code\shop"))));
    assert_eq!((listed(r"\\nas\code"), listed(r"/odd\name")), ("//nas/code".into(), r"/odd\name".to_string()));
    assert_eq!((split("/x|y"), split("@only"), split(&home)), (None, None, Some((PC, "~"))));
}

#[test]
fn a_picture_comes_in_pieces_to_who_asked_for_it() {
    let mut f = far("pic", "/work");
    f.op(&json!({"op": "resume", "id": "s1"}));
    let ask = json!({"op": "pic", "req": 4, "path": "out/a.png", "at": 0});
    assert!(f.op(&ask).unwrap().host.is_empty(), "asked before it is known how that computer stands");
    f.hear(&state(true, "read"));
    let o = f.pass(true);
    assert_eq!((&o.host[0]["v"]["op"], &o.host[0]["v"]["c"], &o.host[0]["v"]["path"], &o.host[0]["v"]["at"]), (&json!("pic"), &json!("s1"), &json!("out/a.png"), &json!(0)), "one that may only read sees it too");
    let part = json!({"of": 3, "type": "image/png", "when": 1, "at": 3, "data": "AAAA"});
    let w = f.hear(&json!({"t": "re", "req": o.host[0]["req"], "v": part})).window;
    assert_eq!(w, [json!({"type": "pic", "req": 4, "ok": true, "error": null, "part": part})]);
    let w = f.hear(&json!({"t": "re", "req": {"pic": 5}, "error": "There is no file there."})).window;
    assert_eq!((&w[0]["ok"], &w[0]["error"]), (&json!(false), &json!("There is no file there.")));
    f.hear(&state(false, "read"));
    assert_eq!(f.op(&ask).unwrap().window, [json!({"type": "pic", "req": 4, "ok": false, "error": "PC 1 cannot be reached now."})]);
}
