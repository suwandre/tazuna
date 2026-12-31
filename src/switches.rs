//! Settings typed with their value: `/firecrawl off`, `/subagents auto`. The terminal, the app and the phone take them the
//! same way. In the app only a name typed alone was known until 0.37.0 (it opened the settings), and one with its value
//! went on to the model as a message (the user's `/subagents auto`, 2026-12-31).

use crate::live::Live;
use crate::{firecrawl, keep_setting, live, pause, recall};

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// The four switches kept in a file, set where `arg` is one of their values: how each stands after it, or why it was not
/// kept. `paused`: this conversation waits for the plan. None: not one of them.
pub fn set(cmd: &str, arg: &str, live: &mut Live, paused: bool) -> Option<String> {
    let done = match (cmd, arg) {
        ("recall", "on") => keep_setting(recall::setting_file(), None),
        ("recall", "off") => keep_setting(recall::setting_file(), Some("off")),
        ("keep-warm", "on") => keep_setting(live::keep_warm_file(), None),
        ("keep-warm", "off") => keep_setting(live::keep_warm_file(), Some("off")),
        ("firecrawl", "on" | "off") => keep_setting(firecrawl::file(), Some(arg)),
        ("pause-at-limit", "on") => keep_setting(pause::file(), Some("on")),
        ("pause-at-limit", "off") => keep_setting(pause::file(), None),
        ("pause-at-limit", "skip") => live.go_on(),
        ("recall" | "keep-warm" | "firecrawl" | "pause-at-limit", _) => Ok(()),
        _ => return None,
    };
    if let Err(e) = done {
        return Some(format!("{cmd}: {}: {e:#}", if arg == "skip" { "it could not go on" } else { "not saved" }));
    }
    Some(match cmd {
        // (the tools of the conversation under way start its cached prompt and stay as they are)
        "recall" => format!("recall: {}, when you refer to earlier work the agent can look it up in this project's conversations (/recall on, /recall off; a new conversation follows it)", on_off(recall::enabled())),
        "keep-warm" => format!("keep-warm: {}, a large Claude conversation you leave open keeps its cache for about two and a half hours instead of one, so coming back doesn't store it all again (/keep-warm on, /keep-warm off)", on_off(live::keeps_warm())),
        "firecrawl" => format!("firecrawl: {}, a page that blocks tazuna, needs a browser or is a PDF is read by Firecrawl, which gets its address and nothing else. It also searches when Exa's free limit is reached. Free up to a daily limit (/firecrawl on, /firecrawl off)", on_off(firecrawl::on())),
        _ if arg == "skip" => if paused { "goes on now, although the plan is nearly used up".into() } else { "nothing is paused here".into() },
        _ if pause::wanted() => "pause-at-limit: on, Claude's chats pause at 99% of the plan's 5 hours or week and go on by themselves after the reset, while tazuna is open (/pause-at-limit off; skip: this chat goes on now)".into(),
        _ => "pause-at-limit: off, Claude's chats go on until the plan is used up (/pause-at-limit on: they pause at 99% and go on after the reset)".into(),
    })
}

/// A setting with its value, sent as a message in the app or on the phone: carried out here, and what there is to say of it.
/// Its name alone (the phone; the window opens the settings) says how it stands.
/// `Err`: not a value it has, or it was not kept; the words go back into the box, and to no model. None: a message, or a
/// command of the project's or the user's own by that name, which goes first.
pub fn typed(text: &str, live: &mut Live, paused: bool) -> Option<Result<String, String>> {
    let line = text.trim().strip_prefix('/')?;
    let (cmd, arg) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let (arg, on) = (arg.trim(), arg.trim() == "on");
    if !["route", "listen", "recall", "keep-warm", "firecrawl", "pause-at-limit", "subagents", "login"].contains(&cmd) || live.has_own(&format!("/{cmd}")) {
        return None;
    }
    let known = on || arg == "off" || cmd == "pause-at-limit" && arg == "skip";
    Some(match cmd {
        // (what stands after it may be the key itself)
        "login" => Err("not sent: a provider's key belongs in Settings > Providers, where no model sees it".into()),
        "subagents" => crate::team::command(arg, live.provider.is_none(), &crate::app_catalog().unwrap_or_default()).map(|said| format!("subagents: {}", said.unwrap_or_else(|| crate::team::panel(Ok(None)).swap_remove(0).0))).map_err(|e| format!("subagents: {e}")),
        _ if !known && !arg.is_empty() => Err(format!("/{cmd} {arg}: not a value it has. It takes on or off{}", if cmd == "pause-at-limit" { ", or skip" } else { "" })),
        // (for every conversation, as the switch in the settings; in the terminal it is that session's own)
        "route" if arg.is_empty() => Ok(format!("route: {}, general questions inside a project are answered as a chat when on (/route on, /route off)", on_off(live::route_on()))),
        "route" => keep_setting(live::route_file(), (!on).then_some("off")).map(|()| format!("route: {}, general questions inside a project {} (/agent TEXT always goes to the agent)", on_off(on), if on { "are answered as a chat" } else { "go to the agent" }))
            .map_err(|e| format!("route: not saved: {e:#}")),
        "listen" if arg.is_empty() => Ok("listen: who listens to recordings for the agent is in Settings (/listen on, /listen off)".into()),
        "listen" => crate::hear::set_on(on).map(|()| format!("listen: {}, {}", on_off(on), if on { "a model that hears listens to recordings for one that doesn't" } else { "no model listens to recordings for the agent" })).map_err(|e| format!("listen: not saved: {e}")),
        _ => {
            let said = set(cmd, arg, live, paused)?;
            if said.starts_with(&format!("{cmd}: not saved")) || said.starts_with(&format!("{cmd}: it could not")) { Err(said) } else { Ok(said) }
        }
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    // (nothing here is a value that would be kept: a test never changes the user's own settings)
    #[test]
    fn a_setting_with_its_value_is_no_message() {
        let (mut live, dir) = live::stub::live("switches");
        let mut on = |t: &str| typed(t, &mut live, false);
        for message in ["fix the /firecrawl off case", "/build a page", "/review now", "/usr/bin is broken", "/firecrawls off", "/diff main", "firecrawl off", "/", ""] {
            assert!(on(message).is_none(), "{message}: the agent's");
        }
        // its name alone says how it stands
        for name in ["route", "recall", "keep-warm", "firecrawl", "pause-at-limit", "listen", "subagents"] {
            let said = on(&format!("/{name}")).unwrap().unwrap();
            assert!(said.starts_with(&format!("{name}: ")) && said.len() > name.len() + 20, "{said}");
        }
        // what is no value of it goes back into the box, and to no model
        for wrong in ["/firecrawl of", "/recall the bug we had\nlast week", "/keep-warm skip", "/route 1", "/listen off now"] {
            let why = on(wrong).unwrap().unwrap_err();
            assert!(why.contains("not a value it has") && why.contains("on or off"), "{why}");
        }
        assert!(on("/pause-at-limit maybe").unwrap().unwrap_err().ends_with("on or off, or skip"));
        assert_eq!(on("/subagents most x").unwrap().unwrap_err(), "subagents: At most at once: a number from 1 to 8");
        assert_eq!(on(" /subagents auto ").unwrap().unwrap_err(), "subagents: no home folder", "carried out: a test has no file of its own");
        for key in ["/login sk-or-v1-0123", "/login"] {
            let why = on(key).unwrap().unwrap_err();
            assert!(why.starts_with("not sent") && !why.contains("0123"), "{why}");
        }
        // a command of the project's by that name goes first
        std::fs::create_dir_all(dir.join(".claude/commands")).unwrap();
        std::fs::write(dir.join(".claude/commands/recall.md"), "Look up $ARGUMENTS").unwrap();
        live.profile = crate::route::Profile::Repo;
        assert!(typed("/recall on", &mut live, false).is_none() && typed("/firecrawl of", &mut live, false).is_some());
        drop(live);
        std::fs::remove_dir_all(&dir).ok();
    }
}
