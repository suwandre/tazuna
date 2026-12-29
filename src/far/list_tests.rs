use super::*;
use crate::phone::host::pcs::keep_far;

const PC: &str = "AgICAgICAgICAgICAgICAg";
const LAP: &str = "BwcHBwcHBwcHBwcHBwcHBw";

fn base(name: &str) -> std::path::PathBuf {
    let b = std::env::temp_dir().join(format!("tz-list-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&b);
    std::fs::create_dir_all(&b).unwrap();
    b
}

/// What the host says of one other computer, changed by `more`.
fn pc(id: &str, name: &str, more: Value) -> Value {
    let mut c = json!({"id": id, "name": name, "on": true, "seen": 0, "may": "write", "number": null, "ours": "off", "known": true, "able": true, "old": false, "kept": [], "note": ""});
    more.as_object().unwrap().iter().for_each(|(k, v)| c[k] = v.clone());
    c
}

fn said(rev: u64, list: Value, live: Value) -> Value {
    let mut all = vec![json!({"id": "me", "here": true, "name": "Studio"})];
    all.extend(list.as_array().unwrap().iter().cloned());
    json!({"type": "computers", "rev": rev, "list": all, "live": live, "asks": null})
}

/// The PC with three chats: two of the shop's, one in none.
fn shop(name: &str, more: Value, live: Value) -> (std::path::PathBuf, Others) {
    let (b, now) = (base(name), session::unix_now());
    let row = |id: &str, title: &str, dir: &str, ago: u64| json!({"id": id, "ids": [format!("{id}-old"), id], "title": title, "dir": dir, "at": now - ago, "n": 3, "model": "claude-opus-5-6"});
    keep_far(&b, PC, "list.json", &json!({"root": "C:\\Users\\me", "rows": [row("a", "Import the prices", "C:\\code\\shop", 7200), row("b", "Tidy the tables", "C:\\code\\shop", 60), row("c", "A fan curve", "C:\\Users\\me", 600)]})).unwrap();
    let mut o = Others::default();
    o.hear(&b, &said(1, json!([pc(PC, "Suwandre's PC 1", more)]), live));
    o.open(&b, None);
    assert_eq!(o.key(&b, KeyCode::Tab, false, false), Act::Stay);
    (b, o)
}

fn press(o: &mut Others, b: &Path, k: char) -> Act {
    o.key(b, KeyCode::Char(k), false, false)
}

fn titles(o: &Others) -> Vec<String> {
    o.rows().into_iter().map(|r| r.title).collect()
}

fn panel(o: &Others) -> SessionsPanel {
    o.panel(SessionsPanel { rows: vec!["mine".into()], ..Default::default() }, false)
}

#[test]
fn a_computer_is_named_without_its_owner() {
    for (long, short) in [("Suwandre's MacBook Pro", "MacBook Pro"), ("Suwandre’s Mac", "Mac"), ("James' PC", "PC"), ("PC 1", "PC 1"), ("Anna's", "Anna's"), ("Living room", "Living room")] {
        assert_eq!(short_name(long), short);
    }
}

#[test]
fn nothing_is_there_until_another_computer_is() {
    let (b, mut o) = (base("none"), Others::default());
    o.open(&b, Some(PC));
    assert!(!o.any() && !o.is_other() && o.rows().is_empty() && o.asks_here(None).is_none());
    assert_eq!(o.key(&b, KeyCode::Tab, false, false), Act::Mine, "tab is the terminal's own, as always");
    assert!(panel(&o).computers.is_empty());
}

#[test]
fn its_chats_stand_by_what_goes_on_and_then_by_folder() {
    let at = |id: &str, dir: &str, state: &str| json!({"id": id, "dir": format!("@{PC}|{dir}"), "title": "Just begun", "state": state});
    let (b, mut o) = shop("order", json!({}), json!([]));
    assert_eq!(titles(&o), ["Tidy the tables", "Import the prices", "A fan curve"], "the folder with the newest one first");
    assert_eq!((o.rows()[0].dir.as_str(), o.rows()[2].dir.as_str()), (&*format!("@{PC}|C:\\code\\shop"), &*format!("@{PC}|~")), "as its host takes them");
    let p = panel(&o);
    assert_eq!((p.groups.clone(), p.total, p.computer), (vec!["shop".to_string(), "shop".into(), "chats".into()], 3, 1));
    assert_eq!(p.rows[1], "2h\t3 msg\tImport the prices\tOpus 5.6");
    // one waits for an answer (by an older name of it), one works that the list has not yet; another computer's do not count
    o.hear(&b, &said(1, json!([pc(PC, "PC 1", json!({}))]), json!([at("a-old", "C:\\code\\shop", "asking"), at("new", "C:\\code\\shop", "working"), {"id": "x", "dir": format!("@{LAP}|/w"), "title": "Else", "state": "asking"}])));
    assert_eq!(titles(&o), ["Import the prices", "Just begun", "Tidy the tables", "A fan curve"]);
    assert_eq!(panel(&o).groups, ["needs you", "working", "shop", "chats"]);
    assert!(panel(&o).computers[1].asks && panel(&o).computers[1].works && !panel(&o).computers[0].asks);
    assert!(o.panel(SessionsPanel::default(), true).computers[0].asks, "the terminal's own waits behind it");
    // away: nothing goes on that one could know of, and only what was opened here opens
    o.hear(&b, &said(1, json!([pc(PC, "PC 1", json!({"on": false, "kept": ["c"], "seen": session::unix_now() - 7200}))]), json!([at("a", "C:\\code\\shop", "asking")])));
    let p = panel(&o);
    assert_eq!((p.shut.clone(), p.groups[0].as_str(), p.writes, p.computers[1].off), (vec![true, true, false], "shop", false, true));
    assert!(p.about.starts_with("PC 1 is offline, last seen 2h ago."), "{}", p.about);
    assert_eq!(o.key(&b, KeyCode::Enter, false, false), Act::Say("PC 1 is offline, and this one was not opened here before".into()));
    o.key(&b, KeyCode::End, false, false);
    assert!(matches!(o.key(&b, KeyCode::Enter, false, false), Act::Open(r) if r.id == "c"));
}

#[test]
fn the_switch_goes_round_and_stays_where_one_is() {
    let (b, mut o) = shop("switch", json!({}), json!([]));
    let two = |rev| said(rev, json!([pc(PC, "PC 1", json!({})), pc(LAP, "Laptop", json!({"may": "off"}))]), json!([]));
    o.hear(&b, &two(1));
    let at = |o: &Others| panel(o).computer;
    for (k, to) in [(KeyCode::Tab, 2), (KeyCode::Tab, 0), (KeyCode::BackTab, 2), (KeyCode::Left, 1), (KeyCode::Right, 2), (KeyCode::Right, 0)] {
        assert_eq!((o.key(&b, k, false, false), at(&o)), (Act::Stay, to), "{k:?}");
    }
    // on this one the rest is the terminal's own list's, and with a name being typed there the switch is too
    assert_eq!((press(&mut o, &b, 'd'), o.key(&b, KeyCode::Enter, false, false), o.key(&b, KeyCode::Tab, false, true)), (Act::Mine, Act::Mine, Act::Mine));
    o.pick(&b, 1);
    o.pick(&b, 9);
    assert_eq!(at(&o), 1, "a click; none on what is not there");
    // it opens on the one whose chat is on screen
    o.open(&b, Some(LAP));
    assert_eq!(at(&o), 2);
    // and one that is taken off the account is left
    o.hear(&b, &said(2, json!([pc(PC, "PC 1", json!({}))]), json!([])));
    assert_eq!((at(&o), o.is_other(), o.of(LAP).is_none(), o.of(PC).is_some()), (0, false, true, true));
}

#[test]
fn asking_and_taking_it_back() {
    let (b, mut o) = shop("ask", json!({"may": "off"}), json!([]));
    let (p, host) = (panel(&o), |what: &str| Act::Host(json!({"op": "computers", "do": what, "id": PC}), String::new()));
    assert!(!p.open && p.able && p.rows.is_empty() && p.about.starts_with("PC 1's chats are not open to"), "{}", p.about);
    assert_eq!((press(&mut o, &b, 'n'), press(&mut o, &b, 'c'), press(&mut o, &b, '/')), (Act::Stay, Act::Stay, Act::Stay), "nothing to use them on");
    assert_eq!(o.key(&b, KeyCode::Enter, false, false), host("ask"));
    // on its way, then the number
    let hear = |o: &mut Others, more: Value| o.hear(&b, &said(1, json!([pc(PC, "PC 1", more)]), json!([])));
    hear(&mut o, json!({"may": "asks"}));
    assert_eq!((panel(&o).about, panel(&o).number), ("Calling PC 1. tazuna has to be open there.".into(), None));
    hear(&mut o, json!({"may": "asks", "number": "472 915"}));
    assert_eq!((panel(&o).about, panel(&o).number), ("Say yes on PC 1, if it shows this number too:".into(), Some("472 915".into())));
    assert_eq!((o.key(&b, KeyCode::Enter, false, false), press(&mut o, &b, 'c'), o.key(&b, KeyCode::Esc, false, false)), (Act::Stay, host("leave"), Act::Close));
    // it said no; it is too old; it was never heard of
    hear(&mut o, json!({"may": "off", "note": "PC 1 said no."}));
    assert!(panel(&o).about.ends_with("Enter asks PC 1. PC 1 said no.") || panel(&o).about.contains("PC 1 said no."), "{}", panel(&o).about);
    hear(&mut o, json!({"may": "off", "able": false, "old": true, "known": false}));
    assert_eq!((panel(&o).about, o.key(&b, KeyCode::Enter, false, false)), ("First update tazuna on PC 1.".into(), Act::Stay));
    hear(&mut o, json!({"may": "off", "able": false, "known": false}));
    assert!(panel(&o).about.starts_with("Open tazuna on PC 1 first.") && press(&mut o, &b, 'o') == Act::Stay);
}

#[test]
fn what_is_done_with_a_chat_there() {
    let (b, mut o) = shop("keys", json!({}), json!([]));
    let to = |v: Value| { let mut c = json!({"op": "computers", "id": PC}); v.as_object().unwrap().iter().for_each(|(k, x)| c[k] = x.clone()); c };
    // up and down, never past the ends
    for (k, at) in [(KeyCode::Up, 0), (KeyCode::Down, 1), (KeyCode::Down, 2), (KeyCode::Down, 2), (KeyCode::PageUp, 0), (KeyCode::PageDown, 2), (KeyCode::Home, 0), (KeyCode::End, 2)] {
        o.key(&b, k, false, false);
        assert_eq!(o.sel, at, "{k:?}");
    }
    // a new one: in that row's folder
    assert_eq!(press(&mut o, &b, 'n'), Act::New(format!("@{PC}|~")));
    o.key(&b, KeyCode::Home, false, false);
    assert_eq!(press(&mut o, &b, 'n'), Act::New(format!("@{PC}|C:\\code\\shop")));
    assert!(matches!(o.key(&b, KeyCode::Enter, false, false), Act::Open(r) if r.id == "b"));
    // another name: letters are letters, also the ones that are keys
    press(&mut o, &b, 'r');
    assert_eq!(panel(&o).rename.as_deref(), Some("Tidy the tables"));
    assert_eq!((o.key(&b, KeyCode::Char('u'), true, false), press(&mut o, &b, 'd'), press(&mut o, &b, 'n'), o.key(&b, KeyCode::Tab, false, false)), (Act::Stay, Act::Stay, Act::Stay, Act::Stay));
    o.paste("ata");
    o.key(&b, KeyCode::Backspace, false, false);
    assert!(!o.click(2), "a click is none on another row meanwhile");
    assert_eq!(o.key(&b, KeyCode::Enter, false, false), Act::Host(to(json!({"do": "rename", "c": "b", "title": "dnat"})), String::new()));
    assert_eq!((titles(&o)[0].as_str(), panel(&o).rename), ("dnat", None), "there at once");
    press(&mut o, &b, 'r');
    assert_eq!((o.key(&b, KeyCode::Esc, false, false), titles(&o)[0].as_str()), (Act::Stay, "dnat"), "esc keeps the old one");
    press(&mut o, &b, 'r');
    o.key(&b, KeyCode::Char('u'), true, false);
    assert_eq!(o.key(&b, KeyCode::Enter, false, false), Act::Stay, "no name is none");
    // off the list, and back
    assert_eq!(press(&mut o, &b, 'd'), Act::Host(to(json!({"do": "hide", "c": "b", "hidden": true})), "removed “dnat”".into()));
    assert_eq!((titles(&o).len(), panel(&o).gone), (2, 1));
    // (the list read again before its computer heard of it)
    o.hear(&b, &said(2, json!([pc(PC, "PC 1", json!({}))]), json!([])));
    assert_eq!(titles(&o), ["A fan curve", "Import the prices"]);
    assert_eq!(press(&mut o, &b, 'u'), Act::Host(to(json!({"do": "hide", "c": "b", "hidden": false})), "put back “dnat”".into()));
    assert_eq!((titles(&o).len(), press(&mut o, &b, 'u')), (3, Act::Stay));
    // a search, in titles, folders and models
    press(&mut o, &b, '/');
    for c in "SHOP".chars() { press(&mut o, &b, c); }
    assert_eq!((titles(&o).len(), panel(&o).filter.as_deref(), panel(&o).total), (2, Some("SHOP"), 3));
    o.key(&b, KeyCode::Char('u'), true, false);
    o.paste("nothing like it");
    assert_eq!((titles(&o).len(), o.key(&b, KeyCode::Enter, false, false)), (0, Act::Stay));
    assert_eq!((o.key(&b, KeyCode::Esc, false, false), titles(&o).len(), o.key(&b, KeyCode::Esc, false, false)), (Act::Stay, 3, Act::Close));
    press(&mut o, &b, '/');
    assert_eq!((o.key(&b, KeyCode::Backspace, false, false), panel(&o).filter), (Act::Stay, None));
    // a click selects, a second one opens
    assert_eq!((o.click(1), o.click(1)), (false, true));
}

#[test]
fn one_that_only_reads_changes_nothing() {
    let (b, mut o) = shop("reads", json!({"may": "read"}), json!([]));
    let no = Act::Say("PC 1 lets this computer only read".into());
    for k in ['n', 'r', 'd'] {
        assert_eq!(press(&mut o, &b, k), no, "{k}");
    }
    assert!(matches!(o.key(&b, KeyCode::Enter, false, false), Act::Open(_)) && !panel(&o).writes && panel(&o).about.contains("only for reading"));
    o.hear(&b, &said(1, json!([pc(PC, "PC 1", json!({"on": false}))]), json!([])));
    assert_eq!((press(&mut o, &b, 'n'), press(&mut o, &b, 'd'), titles(&o).len()), (Act::Say("PC 1 is offline".into()), Act::Say("PC 1 is offline".into()), 3));
}

#[test]
fn what_it_may_do_here_goes_round_the_three() {
    let (b, mut o) = shop("ours", json!({}), json!([]));
    for (ours, about, next, said_) in [("off", "PC 1 does not see the chats here (o changes that).", "write", "PC 1 may read and answer the chats here now"), ("write", "PC 1 may read and answer the chats here (o changes that).", "read", "PC 1 may only read the chats here now"),
        ("read", "PC 1 may read the chats here (o changes that).", "off", "PC 1 does not see the chats here any more")] {
        o.hear(&b, &said(1, json!([pc(PC, "PC 1", json!({"ours": ours}))]), json!([])));
        assert!(panel(&o).about.ends_with(about), "{}", panel(&o).about);
        assert_eq!(press(&mut o, &b, 'o'), Act::Host(json!({"op": "computers", "do": "ours", "id": PC, "may": next}), said_.into()));
    }
    // not before a number was compared, in either direction
    o.hear(&b, &said(1, json!([pc(PC, "PC 1", json!({"known": false}))]), json!([])));
    assert!(press(&mut o, &b, 'o') == Act::Stay && !panel(&o).about.contains("(o changes"));
}

#[test]
fn a_computer_that_asks_is_answered_once() {
    let (b, mut o) = (base("asks"), Others::default());
    let mut v = said(1, json!([pc(PC, "PC 1", json!({"may": "off"}))]), json!([]));
    v["asks"] = json!({"ask": 7, "id": PC, "name": "Suwandre's PC 1", "number": "472 915"});
    o.hear(&b, &v);
    let a = o.asks_here(None).unwrap();
    assert_eq!((a.name.as_str(), a.number.as_str()), ("PC 1", "472 915"));
    let since = a.since;
    assert_eq!(o.asks_here(Some(a)).unwrap().since, since, "the same question keeps its time on screen");
    for (k, yes, may) in [(KeyCode::Char('y'), true, "write"), (KeyCode::Char('r'), true, "read"), (KeyCode::Char('n'), false, "read"), (KeyCode::Esc, false, "read")] {
        let mut o = Others { v: v.clone(), ..Default::default() };
        assert_eq!((o.answer(&json!(7), KeyCode::Enter), o.answer(&json!(7), KeyCode::Char('x'))), (None, None), "no other key answers");
        assert_eq!(o.answer(&json!(7), k), Some(json!({"op": "computers", "do": "answer", "ask": 7, "yes": yes, "may": may})));
        assert!(o.asks_here(None).is_none(), "gone at once");
        let mut next = v.clone();
        next["asks"]["ask"] = json!(8);
        o.hear(&b, &next);
        assert!(o.asks_here(None).is_some(), "the next one is another question");
    }
}

#[test]
fn a_terminal_is_given_by_a_yes_and_taken_back_with_a_key() {
    let (b, mut o) = shop("term", json!({"ours": "write", "ours_term": false}), json!([]));
    assert!(!panel(&o).about.contains("terminal") && press(&mut o, &b, 't') == Act::Stay);
    let mut v = said(1, json!([pc(PC, "PC 1", json!({"ours": "write", "ours_term": false}))]), json!([]));
    v["asks"] = json!({"ask": 9, "id": PC, "name": "PC 1", "term": true});
    o.hear(&b, &v);
    let a = o.asks_here(None).unwrap();
    assert_eq!((a.name.as_str(), a.number.as_str(), a.term), ("PC 1", "", true));
    // (there is no terminal that only reads)
    assert_eq!(o.answer(&json!(9), KeyCode::Char('r')), None);
    assert_eq!(o.answer(&json!(9), KeyCode::Char('y')), Some(json!({"op": "computers", "do": "answer", "ask": 9, "yes": true, "may": "write"})));
    for may in ["write", "off"] {
        o.hear(&b, &said(1, json!([pc(PC, "PC 1", json!({"ours": "write", "ours_term": true, "may": may}))]), json!([])));
        assert!(panel(&o).about.contains("It has a terminal") && panel(&o).about.ends_with("(t takes it back)."), "{}", panel(&o).about);
        assert_eq!(press(&mut o, &b, 't'), Act::Host(json!({"op": "computers", "do": "ours_term", "id": PC, "on": false}), "PC 1 has no terminal here any more".into()));
    }
}
