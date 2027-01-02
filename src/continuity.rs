//! One conversation in more than one place: the terminal, the desktop app, a second window of either. Each has a process of
//! its own with its own copy of the conversation, and until 2026-12-23 none knew of the others: a message sent from the copy
//! left behind went out without the newer turns, and on the own loop its history then replaced theirs. Here: what came in
//! elsewhere is brought in (`Elsewhere`), the model picked is kept with the conversation (`keep_pick`), a conversation is
//! found with its folder (`go_home`), and one is handed to the desktop app (`hand_over`).

use super::*;

/// How often a conversation nothing runs in looks for what came in elsewhere: the run log's length and the names in `open/`.
const LOOK: Duration = Duration::from_secs(1);

const AT_WORK: &str = "This conversation is at work in another window. Its reply shows here when it ends.";

#[derive(Default)]
pub struct Elsewhere {
    looked: Option<Instant>,
    /// `AT_WORK` was said, for the work going on now
    told: bool,
}

/// What `Elsewhere::look` did: nothing, a line said, or the newer turns brought in (the caller starts its own state of the
/// conversation again, as after /resume).
#[derive(Debug, PartialEq)]
pub enum Came {
    Nothing,
    Said,
    Turns,
}

impl Elsewhere {
    /// Once a second while nothing runs here. `bring`: false while the reader is in the middle of something (scrolled up, a
    /// list open): the newer turns wait for the next look.
    pub fn look(&mut self, live: &mut live::Live, s: &mut Session, bring: bool) -> Came {
        if self.looked.is_some_and(|t| t.elapsed() < LOOK) {
            return Came::Nothing;
        }
        self.looked = Some(Instant::now());
        match live.elsewhere() {
            live::Elsewhere::AtWork if !self.told => {
                self.told = true;
                s.apply(&json!({"type": "harness_info", "text": AT_WORK}), live.elapsed_ms());
                Came::Said
            }
            live::Elsewhere::AtWork => Came::Nothing,
            live::Elsewhere::Turns(n) if bring => {
                self.told = false;
                if bring_in(live, s, n) { Came::Turns } else { Came::Nothing }
            }
            live::Elsewhere::Turns(_) => Came::Nothing,
            live::Elsewhere::Nothing => {
                // at work a moment ago and nothing came of it: that process is gone, and its run is logged as a crash leaves it
                // (`recover_open`), for the next look
                if std::mem::take(&mut self.told) {
                    runlog::recover_open(live.places().0);
                }
                Came::Nothing
            }
        }
    }

    /// Before a message goes out: the newer turns first (it goes after them, whatever is open), and none beside a reply that
    /// is on its way elsewhere (Err: why, for the box to keep the message).
    pub fn before_send(&mut self, live: &mut live::Live, s: &mut Session) -> std::result::Result<Came, &'static str> {
        if matches!(live.elsewhere(), live::Elsewhere::AtWork) {
            return Err(if std::mem::replace(&mut self.told, true) {
                "not sent, back in the box: send it when the other window's reply is here"
            } else {
                "not sent, back in the box: this conversation is at work in another window. Send it when that reply is here."
            });
        }
        self.looked = None;
        Ok(self.look(live, s, true))
    }
}

/// The conversation read again from its recordings, `n` messages of it from another window.
fn bring_in(live: &mut live::Live, s: &mut Session, n: usize) -> bool {
    let (base, cwd) = live.places();
    let found = live.conversation_id().and_then(|id| sessions_of(base, cwd).into_iter().find(|e| e.ids.iter().any(|i| i == id)));
    // (moved to another folder or removed there: it goes on here as it is)
    let Some(e) = found else {
        live.seen_elsewhere();
        return false;
    };
    // (it stands under them: "1 message came in" was looked for below it, review 48)
    let said = if n == 1 { "The last message came in from another window".to_string() } else { format!("The last {n} messages came in from another window") };
    let before = s.sitting;
    // (a profile the user took by hand stays)
    if live.prev_profile.is_none() {
        as_it_ran(live, s, Some(&e));
    }
    if let Err(err) = restart_session_saying(live, s, Some(&e), Some(said)) {
        live.seen_elsewhere();
        s.apply(&json!({"type": "harness_info", "text": format!("{err:#}")}), live.elapsed_ms());
        return true;
    }
    // this sitting began where it began: what tazuna says as it ends counts from there (ui `recap`)
    s.sitting = before;
    true
}

/// The model and effort picked for this conversation, kept with it (conversations.json, "pick"): the run log has only what
/// ran, so one picked after the last message was gone wherever the conversation opened next. Not for a side chat that has
/// sent nothing: its conversation is still the one it reads.
pub fn keep_pick(live: &live::Live) {
    if live.fork_next {
        return;
    }
    if let Some(id) = live.conversation_id() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let (provider, var) = live.provider.as_ref().map_or((String::new(), String::new()), |(u, k)| (models::provider_name(u, k), k.clone()));
        let _ = name_conversation(live.places().0, id, "pick", json!({"at": now, "model": live.model, "effort": live.effort, "provider": provider, "key_env": var}));
    }
}

/// The permission mode picked for this conversation, kept with it as the model is (conversations.json, "mode"): the run log
/// has the one its last run ended in. Until review 55 neither was read: a conversation left in plan mode for another one
/// was back in auto, which writes files and runs commands, with not a word said.
pub fn keep_mode(live: &live::Live) {
    if live.fork_next {
        return;
    }
    if let Some(id) = live.conversation_id() {
        let _ = name_conversation(live.places().0, id, "mode", json!({"at": session::unix_now(), "mode": live.mode_shown()}));
    }
}

/// The mode kept with conversation `e`, where it was picked after the last run that has one.
pub fn take_mode(e: &mut Earlier, names: &serde_json::Value) {
    let kept = e.ids.iter().rev().find_map(|id| names[id.as_str()].get("mode"));
    if let Some((at, m)) = kept.and_then(|m| Some((m["at"].as_u64()?, m["mode"].as_str()?))).filter(|(at, _)| *at >= e.mode.0) {
        e.mode = (at, m.to_string());
    }
}

/// The mode the window's conversation `e` goes on in: the one it was left in (`Live::set_mode`'s name). `shown`: what its page
/// says, "" with none of it on screen yet; None where nobody asks for it (an automation's run has its own). Full, and auto in
/// a project outside git (`start_mode`), only where the window still showed them: they are chosen where they are used, not
/// found on another day (`hand_over`).
pub fn mode_left(e: &Earlier, shown: Option<&str>, in_git: bool, profile: route::Profile) -> Option<&'static str> {
    let shown = shown?;
    let left = if e.mode.1.is_empty() { shown } else { &e.mode.1 };
    let m = session::mode_from(left)?;
    (left == shown || (m != "bypassPermissions" && start_mode(m, in_git, profile) == m)).then_some(m)
}

/// What the process of a plain chat (the window's for everything outside a project, an automation's without one) goes on
/// with conversation `e` as: the agent, where an agent had it. The window started every such conversation as a chat: one
/// begun on the phone or on another computer, where it is an agent's from the start, had no tools once it was opened here,
/// and the model told the user that it can no longer run commands (2027-01-02: 6 replies in two days, none handed over). A
/// new conversation there is a chat again. Before the mode is set: an agent outside git begins by asking, as in `start_mode`.
pub fn as_it_ran(live: &mut live::Live, s: &mut Session, e: Option<&Earlier>) {
    use route::Profile::{Chat, Lean};
    if !(live.was_chat || live.profile == Chat) || !live.idle() {
        return;
    }
    // (the lean one, as for what a chat hands over: it loads no settings, which could run code)
    let agent = e.is_some_and(|e| e.agent == Some(true)).then(|| live.prev_profile.filter(|p| *p != Chat).unwrap_or(Lean));
    live.was_chat = agent.is_some();
    let goes_on = agent.unwrap_or(Chat);
    if goes_on == live.profile {
        return;
    }
    live.profile = goes_on;
    live.checks_held = checks_held(live);
    if start_mode(&live.permission_mode, live::in_git_repo(), goes_on) != live.permission_mode {
        let (t, ev) = live.set_mode("default");
        s.apply(&ev, t);
    }
}

/// The pick kept with conversation `e`, where it is newer than its last run. What the conversation can go on with as it is
/// (another Claude model or level, another level of the same model) stands for what it ran on; another provider's comes
/// after the resume, as /model there would (`Earlier::pick`, `go_on_with_pick`), and so does a chat's, which goes on on
/// whatever is in use (`resume_choice`): one of pictures alone has the model picked for it and no run on it.
pub fn take_pick(e: &mut Earlier, names: &serde_json::Value) {
    let Some(p) = e.ids.iter().rev().find_map(|id| names[id.as_str()].get("pick")).filter(|p| p["at"].as_u64().is_some_and(|t| t >= e.last_at)) else { return };
    let get = |k: &str| p[k].as_str().unwrap_or_default().to_string();
    let (model, effort, var) = (get("model"), get("effort"), get("key_env"));
    let claude = var.is_empty() && e.key_env.is_empty() && e.provider.is_empty() && !e.id.starts_with("own-");
    if !live::Live::is_chat_session(&e.id) && (claude || (model == e.model && var == e.key_env)) {
        (e.model, e.effort) = (model, effort);
    } else {
        e.pick = Some(p.clone());
    }
}

/// A resumed conversation goes on with the model of another provider picked for it after its last message.
pub fn go_on_with_pick(live: &mut live::Live, s: &mut Session, e: &Earlier) {
    let Some(p) = &e.pick else { return };
    let get = |k: &str| p[k].as_str().unwrap_or_default().to_string();
    let Ok(cs) = app_catalog() else { return };
    let c = if get("key_env").is_empty() {
        models::claude_row(&cs, &get("model"))
    } else {
        resume_in(&cs, &Earlier { id: "own-".into(), model: get("model"), provider: get("provider"), key_env: get("key_env"), ..Default::default() })
    };
    if let Some(c) = c {
        match apply_choice(live, &c, Some(get("effort"))) {
            Ok(Some((t, ev))) => s.apply(&ev, t),
            Ok(None) => {}
            Err(err) => s.apply(&json!({"type": "harness_info", "text": format!("{err:#}")}), live.elapsed_ms()),
        }
    }
}

/// `tazuna --resume ID` from anywhere: into the conversation's own folder (the one it was moved to), where its files, its
/// settings and claude's own record of it are. It ran in whatever folder you stood in, and claude then knew no such
/// conversation. What to say about it; an error where it cannot go on.
pub fn go_home(base: &Path, id: &str) -> Result<Option<String>> {
    let (sid, _) = previous_session(base, Path::new(""), Some(id))
        .with_context(|| format!("no conversation {id}: tazuna -c goes on with the last one of a folder, and /resume lists them"))?;
    let names = conversation_names(base);
    let ran = crate::runlog::rows_back::<crate::runlog::Row>(&base.join("runs.jsonl")).find(|r| r.meta.session_id.as_ref() == Some(&sid)).and_then(|r| r.meta.cwd);
    let Some(dir) = names[&sid]["folder"].as_str().map(String::from).or(ran).map(PathBuf::from) else { return Ok(None) };
    let here = std::env::current_dir()?;
    if session_folder(&dir) == session_folder(&here) {
        return Ok(None);
    }
    let shown = |p: &Path| ui::tilde(p, platform::home().as_deref());
    match std::env::set_current_dir(&dir) {
        Ok(()) => Ok(Some(format!("working in {}, this conversation's folder", shown(&dir)))),
        // the own loop has the history itself; claude keeps it under the folder
        Err(_) if sid.starts_with("own-") => Ok(Some(format!("this conversation's folder is gone ({}): working in {}", shown(&dir), shown(&here)))),
        Err(e) => bail!("this conversation ran in {}, which cannot be opened ({e}). Claude goes on with it only there.", shown(&dir)),
    }
}

/// The last conversation of folder `cwd` that someone sat at, for the start screen: when, and its name or its last message.
/// From the run log's last half megabyte (some hundreds of messages): a whole one is 10 MB after a few months.
pub fn last_here(base: &Path, cwd: &Path) -> Option<(String, String)> {
    use std::io::{Read, Seek};
    let mut f = std::fs::File::open(base.join("runs.jsonl")).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(std::io::SeekFrom::Start(len.saturating_sub(512 * 1024))).ok()?;
    let mut tail = Vec::new();
    f.read_to_end(&mut tail).ok()?;
    let (names, here, runs) = (conversation_names(base), session_folder(cwd), crate::automations::sessions(base));
    let mut known = HashMap::new();
    String::from_utf8_lossy(&tail).lines().rev().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).find_map(|r| {
        let m = &r["meta"];
        let sid = m["session_id"].as_str().filter(|_| m["mode"] != "headless")?;
        // (an automation's run is not where the user was)
        if runs.get(sid).is_some_and(|end| r["ts"].as_u64().is_some_and(|t| t <= *end)) {
            return None;
        }
        let at = names[sid]["folder"].as_str().or(m["cwd"].as_str())?.to_string();
        let folder = known.entry(at.clone()).or_insert_with(|| session_folder(Path::new(&at)));
        if *folder != here || names[sid]["hidden"] == true {
            return None;
        }
        let what = names[sid]["title"].as_str().or(r["prompt"].as_str()).map(|t| session::shown(t, 200)).filter(|t| !t.trim().is_empty())?;
        Some((Earlier { last_at: r["ts"].as_u64()?, ..Default::default() }.ago().replace("now", "just now"), what))
    })
}

/// `/desktop`: this conversation for the desktop app to open (`open.json` in its folder `dir`, taken by the app as it starts or
/// comes to the front: desktop/src-tauri `handed`), or with none yet a new one in this folder on the same model. The mode
/// goes along, but for full: that one is chosen where it is used.
pub fn hand_over(live: &live::Live, mode: &str, dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let file = dir.join("open.json");
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let (url, var) = live.provider.clone().map_or((None, None), |(u, k)| (Some(u), Some(k)));
    let msg = json!({"at": at, "id": live.conversation_id(), "dir": live.places().1, "mode": if mode == "full" { "auto" } else { mode },
        "model": live.model, "effort": live.effort, "url": url, "key_env": var});
    std::fs::write(&file, msg.to_string())?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prompts(s: &Session) -> Vec<String> {
        s.blocks.iter().filter_map(|b| if let session::Block::Prompt(p) = b { Some(p.clone()) } else { None }).collect()
    }

    /// `live` answers `text` as session `id`.
    #[cfg(unix)]
    fn turn(live: &mut live::Live, s: &mut Session, id: &str, text: &str, ends: bool) {
        let (t, e) = live.send_typed(text).unwrap();
        s.apply(&e, t);
        live::stub::feed(live, json!({"type": "system", "subtype": "init", "session_id": id, "model": "claude-opus-5-5"}));
        if ends {
            live::stub::feed(live, json!({"type": "result", "subtype": "success", "is_error": false, "result": format!("re: {text}"), "total_cost_usd": 0.0}));
        }
        for (t, e) in live.poll() {
            s.apply(&e, t);
        }
    }

    /// A conversation open in the terminal and in the window: what ended in one is in the other before it sends, a reply on
    /// its way in one holds the other's message, and neither takes its own runs or a third conversation's for news.
    #[cfg(unix)]
    #[test]
    fn a_conversation_open_twice_goes_on_as_one() {
        let (mut here, dir) = live::stub::live("open-twice");
        let (mut s, mut look) = (Session::new("", "medium"), Elsewhere::default());
        turn(&mut here, &mut s, "c-1", "one", true);
        assert_eq!(look.before_send(&mut here, &mut s), Ok(Came::Nothing), "its own run is no news");
        // the other one: a process of its own on the same folder and run log
        let mut there = live::stub::in_dir(&dir, "there.jsonl");
        let mut s2 = Session::new("", "medium");
        restart_session(&mut there, &mut s2, sessions_of(&dir, &dir).first()).unwrap();
        let mut look2 = Elsewhere::default();
        assert_eq!((prompts(&s2), look2.before_send(&mut there, &mut s2)), (vec!["one".to_string()], Ok(Came::Nothing)));
        turn(&mut there, &mut s2, "c-1", "two", false);
        // at work there: said once here, and a message here waits in the box
        look.looked = None;
        assert_eq!(look.look(&mut here, &mut s, true), Came::Said);
        look.looked = None;
        assert_eq!((look.look(&mut here, &mut s, true), prompts(&s)), (Came::Nothing, vec!["one".to_string()]));
        assert!(look.before_send(&mut here, &mut s).unwrap_err().starts_with("not sent, back in the box"));
        live::stub::feed(&there, json!({"type": "result", "subtype": "success", "is_error": false, "result": "re: two", "total_cost_usd": 0.0}));
        there.poll();
        // ended: not under a reader's eyes, else here
        look.looked = None;
        assert_eq!(look.look(&mut here, &mut s, false), Came::Nothing);
        look.looked = None;
        assert_eq!((look.look(&mut here, &mut s, true), prompts(&s)), (Came::Turns, vec!["one".to_string(), "two".into()]));
        assert!(s.blocks.iter().any(|b| matches!(b, session::Block::Notice { text, .. } if text == "The last message came in from another window")));
        // the next message from here goes to the session as it is now
        turn(&mut here, &mut s, "c-1", "three", true);
        assert_eq!(live::stub::flag(&live::stub::started(&dir), "--resume").as_deref(), Some("c-1"));
        look.looked = None;
        assert_eq!(look.look(&mut here, &mut s, true), Came::Nothing);
        // two of them, met at the next send
        assert_eq!((look2.before_send(&mut there, &mut s2), prompts(&s2).len()), (Ok(Came::Turns), 3));
        // another conversation of the folder
        let (mut third, mut s3) = (live::stub::in_dir(&dir, "third.jsonl"), Session::new("", "medium"));
        turn(&mut third, &mut s3, "c-9", "something else", true);
        assert_eq!(look.before_send(&mut here, &mut s), Ok(Came::Nothing));
        // what this sitting came to counts from where it began
        assert_eq!((s.sitting, s2.sitting, s2.runs_ended()), (0, 1, 3));
        drop((here, there, third));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// What an agent had goes on with an agent where the window starts a plain chat's process: with its tools, in a side chat
    /// too, and also where an older tazuna opened it as a chat meanwhile. A chat stays one, whatever it handed over, and so
    /// does the next new one.
    #[cfg(unix)]
    #[test]
    fn a_conversation_goes_on_as_what_it_was() {
        use route::Profile::{Chat, Lean, Repo};
        let has_tools = |dir: &Path| { let a = live::stub::started(dir); (a.iter().any(|x| x.contains("\"lean\"")), live::stub::flag(&a, "--resume")) };
        let (mut phone, dir) = live::stub::live("as-it-ran");
        let mut s = Session::new("", "medium");
        phone.profile = Lean;
        turn(&mut phone, &mut s, "a-1", "one", true);
        live::stub::started(&dir);
        // as the window starts one outside a project
        let mut here = live::stub::in_dir(&dir, "here.jsonl");
        (here.profile, here.page) = (Chat, true);
        let mut s2 = Session::new("", "medium");
        restart_session(&mut here, &mut s2, sessions_of(&dir, &dir).first()).unwrap();
        assert_eq!((here.profile, s2.profile.as_str()), (Lean, "lean"));
        turn(&mut here, &mut s2, "a-1", "two", true);
        assert_eq!(has_tools(&dir), (true, Some("a-1".into())));
        // a new one there is a chat again, and its own hand-off leaves it one
        restart_session(&mut here, &mut s2, None).unwrap();
        assert_eq!((here.profile, s2.profile.as_str()), (Chat, "chat"));
        turn(&mut here, &mut s2, "c-1", "three", true);
        assert_eq!(has_tools(&dir), (false, None));
        here.send_agent("four").unwrap();
        live::stub::started(&dir);
        live::stub::feed(&here, json!({"type": "system", "subtype": "init", "session_id": "h-1"}));
        live::stub::feed(&here, json!({"type": "result", "subtype": "success", "is_error": false, "result": "done", "total_cost_usd": 0.0}));
        here.poll();
        let agents = |dir: &Path| { let mut l: Vec<_> = sessions_of(dir, dir).into_iter().map(|e| (e.id, e.agent)).collect(); l.sort(); l };
        assert_eq!(agents(&dir), [("a-1".to_string(), Some(true)), ("c-1".into(), Some(false))]);
        // the user's own pick holds: a chat from here on
        here.set_profile(Lean).unwrap();
        turn(&mut here, &mut s2, "c-1", "five", true);
        assert_eq!(agents(&dir)[1].1, Some(true), "made an agent's by hand");
        here.set_profile(Chat).unwrap();
        turn(&mut here, &mut s2, "c-1", "six", true);
        assert_eq!(agents(&dir)[1].1, Some(false), "and a chat again");
        // a project's process is not touched
        let mut project = live::stub::in_dir(&dir, "project.jsonl");
        project.profile = Repo;
        as_it_ran(&mut project, &mut s2, sessions_of(&dir, &dir).iter().find(|e| e.id == "a-1"));
        assert_eq!((project.profile, project.was_chat), (Repo, false));
        drop((phone, here, project));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The same from logs that do not say what was handed over (until 0.42.1).
    #[test]
    fn an_older_log_says_who_had_a_conversation_by_its_first_run() {
        let dir = std::env::temp_dir().join(format!("tazuna-older-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rows = [("a", "lean", "live"), ("a", "chat", "live"), ("c", "chat", "live"), ("c", "lean", "live"), ("r", "lean", "routed_chat")];
        let log: String = rows.iter().enumerate().map(|(i, (id, profile, mode))| format!("{}\n", json!({"id": i.to_string(), "ts": i, "prompt": "x", "meta": {"session_id": id, "cwd": dir, "profile": profile, "mode": mode}}))).collect();
        std::fs::write(dir.join("runs.jsonl"), log).unwrap();
        let mut l: Vec<_> = sessions_of(&dir, &dir).into_iter().map(|e| (e.id, e.agent)).collect();
        l.sort();
        assert_eq!(l, [("a".to_string(), Some(true)), ("c".into(), Some(false)), ("r".into(), None)], "opened as a chat by mistake; a chat's hand-off; the router's answer");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A reply at work reads as that in a second window, never as "It ended before its answer was done.", and no message goes
    /// out beside it (the user's phone, 2026-12-24): one asked for (the line of the opening ended it), and one claude starts
    /// by itself as a background command of it ends. That one has no mark in a tazuna before 0.18.0: known by its recording,
    /// as long as that process has it open.
    #[cfg(unix)]
    #[test]
    fn a_reply_at_work_is_not_cut_off_for_a_second_window() {
        let works = |live: &live::Live, id: &str| {
            live::stub::feed(live, json!({"type": "stream_event", "event": {"type": "message_start", "message": {"id": id, "model": "claude-opus-5-5", "usage": {"input_tokens": 10, "output_tokens": 1}}}}));
            live::stub::feed(live, json!({"type": "assistant", "message": {"id": id, "content": [{"type": "text", "text": "The build is done, so"}]}}));
        };
        for (asked, old) in [(true, false), (false, false), (false, true)] {
            let (mut here, dir) = live::stub::live(&format!("at-work-{asked}-{old}"));
            let mut s = Session::new("", "medium");
            turn(&mut here, &mut s, "c-1", "one", true);
            let mark = std::fs::read_dir(dir.join("open")).unwrap().next().unwrap().unwrap().path();
            let size = || std::fs::metadata(&mark).unwrap().len();
            assert_eq!(size(), 0, "ended");
            if asked {
                here.send_typed("two").unwrap();
            }
            works(&here, "m2");
            here.poll();
            assert!(size() > 0, "it works again, asked {asked}");
            if old {
                std::fs::OpenOptions::new().write(true).open(&mark).unwrap().set_len(0).unwrap();
            }
            let (mut there, mut s2, mut look) = (live::stub::in_dir(&dir, "there.jsonl"), Session::new("", "medium"), Elsewhere::default());
            let row = sessions_of(&dir, &dir).remove(0);
            restart_session(&mut there, &mut s2, Some(&row)).unwrap();
            let ended = |s: &Session| s.blocks.iter().filter(|b| matches!(b, session::Block::Done(_))).count();
            assert_eq!((s2.ends_cut(), ended(&s2)), (false, 1), "asked {asked}, old {old}: not cut off");
            assert_eq!(look.look(&mut there, &mut s2, true), Came::Said, "old {old}");
            // nor by what is changed here meanwhile
            s2.apply(&json!({"type": "harness_notice", "text": "model: claude-sonnet-5-6", "error": false}), there.elapsed_ms());
            assert_eq!((s2.ends_cut(), ended(&s2), s2.sitting), (false, 1, 1), "asked {asked}, old {old}: not cut off by a notice");
            assert!(look.before_send(&mut there, &mut s2).is_err(), "old {old}: none beside it");
            // its end comes in as one from another window does, and the next message goes out
            live::stub::feed(&here, json!({"type": "result", "subtype": "success", "is_error": false, "result": "The build is done, so all is well.", "total_cost_usd": 0.0}));
            here.poll();
            assert_eq!(size(), 0);
            look.looked = None;
            assert_eq!((look.look(&mut there, &mut s2, true), s2.ends_cut(), there.cut_there.is_some()), (Came::Turns, false, false), "old {old}");
            assert_eq!((look.before_send(&mut there, &mut s2), ended(&s2)), (Ok(Came::Nothing), 2));
            // cut off for good: its process is gone, and that is what it says
            works(&here, "m3");
            here.poll();
            if old {
                std::fs::remove_file(&mark).unwrap();
                restart_session(&mut there, &mut s2, Some(&row)).unwrap();
                assert!(s2.ends_cut() && there.cut_there.is_some() && !there.at_work_elsewhere(), "nobody has it open");
            }
            drop((here, there));
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    /// A model or level picked after the last message is what the conversation goes on with wherever it opens next; one
    /// picked before it is not brought back.
    #[test]
    fn a_pick_after_the_last_message_stays_with_the_conversation() {
        let e = |id: &str, var: &str, model: &str| Earlier { id: id.into(), ids: vec!["old".into(), id.into()], model: model.into(), effort: "medium".into(), key_env: var.into(),
            provider: if var.is_empty() { String::new() } else { "DeepSeek".into() }, last_at: 100, ..Default::default() };
        let with = |mut e: Earlier, id: &str, at: u64, model: &str, effort: &str, var: &str| {
            take_pick(&mut e, &json!({id: {"pick": {"at": at, "model": model, "effort": effort, "provider": "DeepSeek", "key_env": var}}}));
            (e.model.clone(), e.effort.clone(), e.pick.is_some())
        };
        let said = |m: &str, f: &str, p: bool| (m.to_string(), f.to_string(), p);
        assert_eq!(with(e("c-1", "", "claude-opus-5-5"), "c-1", 200, "claude-sonnet-5-5", "high", ""), said("claude-sonnet-5-5", "high", false));
        assert_eq!(with(e("c-1", "", "claude-opus-5-5"), "old", 200, "claude-opus-5-5", "max", ""), said("claude-opus-5-5", "max", false), "kept under the session before");
        assert_eq!(with(e("c-1", "", "claude-opus-5-5"), "c-1", 99, "claude-sonnet-5-5", "high", ""), said("claude-opus-5-5", "medium", false), "a message since");
        assert_eq!(with(e("own-1", "K", "deepseek-v4.1-flash"), "own-1", 200, "deepseek-v4.1-flash", "high", "K"), said("deepseek-v4.1-flash", "high", false));
        // another provider's model: after the resume, on the history the resume has
        assert_eq!(with(e("own-1", "K", "deepseek-v4.1-flash"), "own-1", 200, "claude-opus-5-5", "high", ""), said("deepseek-v4.1-flash", "medium", true));
        assert_eq!(with(e("c-1", "", "claude-opus-5-5"), "c-1", 200, "deepseek-v4.1-flash", "high", "K"), said("claude-opus-5-5", "medium", true));
        // a chat goes on on whatever is in use: the model picked for it is taken by itself, though the log has the same one
        assert_eq!(with(e("chat-index-1", "K", "deepseek-v4.1-flash"), "chat-index-1", 200, "deepseek-v4.1-flash", "medium", "K"), said("deepseek-v4.1-flash", "medium", true));
        assert_eq!(with(e("chat-index-1", "", "claude-sonnet-5-5"), "chat-index-1", 200, "claude-sonnet-5-5", "medium", ""), said("claude-sonnet-5-5", "medium", true));
    }

    /// The mode a conversation was left in is the one it opens in: its last run's, or one picked since. Full and auto outside
    /// git only where the window still showed them, and nobody's pick is an automation's or a `--run`'s.
    #[cfg(unix)]
    #[test]
    fn a_conversation_opens_in_the_mode_it_was_left_in() {
        use route::Profile::{Chat, Repo};
        let (mut live, dir) = live::stub::live("mode-kept");
        let mut s = Session::new("", "medium");
        let row = || sessions_of(&dir, &dir).remove(0);
        let left = |shown: Option<&str>| mode_left(&row(), shown, true, Repo);
        // picked before the first message, when there is no conversation yet to keep it with
        apply_mode(&mut live, &mut s, "plan");
        assert!(!dir.join("conversations.json").exists());
        turn(&mut live, &mut s, "c-1", "one", true);
        assert_eq!((left(Some("")), left(None)), (Some("plan"), None), "for the window's resume alone");
        // picked since
        apply_mode(&mut live, &mut s, "review");
        assert_eq!((row().mode.1.as_str(), left(Some("plan"))), ("review", Some("review")));
        apply_mode(&mut live, &mut s, "bypassPermissions");
        assert_eq!((left(Some("")), left(Some("plan")), left(Some("full"))), (None, None, Some("bypassPermissions")), "full only where it was still shown");
        // an automation's message in it, in a mode of its own
        apply_mode(&mut live, &mut s, "default");
        (live.alone, live.permission_mode) = (Some("folder".into()), "auto".into());
        turn(&mut live, &mut s, "c-1", "two", true);
        assert_eq!((row().messages, left(Some(""))), (2, Some("default")));
        let auto = Earlier { mode: (1, "auto".into()), ..Default::default() };
        assert_eq!(mode_left(&auto, Some(""), false, Repo), None, "outside git: as it starts there, asking");
        assert_eq!((mode_left(&auto, Some("auto"), false, Repo), mode_left(&auto, Some(""), false, Chat)), (Some("auto"), Some("auto")));
        assert_eq!(mode_left(&Earlier::default(), Some(""), true, Repo), None, "none known, from an older tazuna: as it starts");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The start screen's line: this folder's last conversation as it is listed there (its name, one moved here), never a
    /// removed one's, a headless run's or another folder's.
    #[test]
    fn the_start_screen_names_the_last_conversation_here() {
        let base = std::env::temp_dir().join(format!("tazuna-last-here-{}", std::process::id()));
        let (a, b) = (base.join("a"), base.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        assert_eq!(last_here(&base, &a), None);
        let ago = session::unix_now() - 2 * 3600 - 5;
        let row = |sid: &str, dir: &Path, prompt: &str, mode: &str| format!("{}\n", json!({"ts": ago, "prompt": prompt, "meta": {"session_id": sid, "cwd": dir, "mode": mode}}));
        let log = [row("c-1", &a, "fix the parser", "live"), row("c-2", &a, "a script's", "headless"), row("c-3", &b, "elsewhere", "live"), row("c-4", &a, "taken off", "live"), row("c-5", &b, "moved here", "live")].concat();
        std::fs::write(base.join("runs.jsonl"), log).unwrap();
        let names = |v: serde_json::Value| std::fs::write(base.join("conversations.json"), v.to_string()).unwrap();
        names(json!({"c-4": {"hidden": true}}));
        assert_eq!(last_here(&base, &a), Some(("2h ago".into(), "fix the parser".into())));
        names(json!({"c-4": {"hidden": true}, "c-1": {"title": "Parser"}}));
        assert_eq!(last_here(&base, &a).unwrap().1, "Parser");
        names(json!({"c-4": {"title": "Back again"}, "c-5": {"folder": a}}));
        assert_eq!((last_here(&base, &a).unwrap().1, last_here(&base, &b).unwrap().1), ("moved here".into(), "elsewhere".into()));
        // an automation's run is not the user's last one, until they go on with it
        let ran = |at: u64| std::fs::write(base.join("automation-runs.jsonl"), format!("{}\n", json!({"id": "1", "auto": "x", "at": at, "how": "done", "secs": 5, "session": "c-5"}))).unwrap();
        ran(ago - 5);
        assert_eq!(last_here(&base, &a).unwrap().1, "Back again");
        ran(ago - 3600);
        assert_eq!(last_here(&base, &a).unwrap().1, "moved here");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_pick_is_kept_under_the_conversation_and_handed_to_the_window() {
        let (mut live, dir) = live::stub::live("pick-kept");
        (live.model, live.effort) = ("claude-opus-5-5".into(), "medium".into());
        let mut s = Session::new("", "medium");
        keep_pick(&live);
        assert!(!dir.join("conversations.json").exists(), "nothing sent yet: nothing to keep it with");
        turn(&mut live, &mut s, "c-1", "one", true);
        live.set_effort("max".into()).unwrap();
        keep_pick(&live);
        let row = sessions_of(&dir, &dir).remove(0);
        assert_eq!((row.effort.as_str(), row.pick), ("max", None));
        // a side chat that sent nothing is still on the conversation it reads
        (live.effort, live.fork_next) = ("low".into(), true);
        keep_pick(&live);
        assert_eq!(sessions_of(&dir, &dir)[0].effort, "max");
        let read = |f: PathBuf| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(f).unwrap()).unwrap();
        let v = read(hand_over(&live, "full", &dir.join("desktop")).unwrap());
        assert_eq!((v["id"].as_str(), v["mode"].as_str(), v["effort"].as_str(), v["dir"].as_str()), (Some("c-1"), Some("auto"), Some("low"), dir.to_str()));
        assert_eq!(read(hand_over(&live, "plan", &dir.join("desktop")).unwrap())["mode"], "plan");
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }
}
