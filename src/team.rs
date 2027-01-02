//! `/build`: one lead and its helpers. The lead (the conversation's own model) plans, builds what everything else needs,
//! hands parts that do not depend on each other to helpers and checks them; its plan stands as a list on screen.
//!
//! What this is built on (copies of a website and a game, 2026-12-30/31): building item by item in fresh
//! conversations lost clearly on both loops, one lead that knows the whole and up to three helpers did not, and was the
//! quickest. So nothing here is on by itself: "One model" is the default, and says and costs what it did before (no tool, no
//! rule). `/build` turns it on for its conversation, Settings > Subagents ("Auto") for every new one.
//!
//! Two tools, both answered by tazuna's own process over the agent's channel, like the browser's (browse.rs):
//! `plan` (the list) and `helper` (a part of the work, on any of the user's models). A helper is a conversation of its own,
//! a `Live` in a thread here: with the lead's permission mode, folders and answers, the keys, prices and limits of its
//! provider, its questions among the lead's. Where Claude leads, helpers on Claude are Claude Code's own subagents instead
//! (`--agents`): that is what was measured, and it needs no second process.
use crate::{live::Live, route::Profile};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PLAN: &str = "plan";
pub const HELPER: &str = "helper";
/// Their names where claude leads (the server is browse.rs').
pub const TOOLS: &str = "mcp__tazuna_window__plan,mcp__tazuna_window__helper";
/// What a helper's report may bring into the lead's conversation.
const REPORT: usize = 20_000;
/// How many work at once unless the user says otherwise: what was measured.
pub const MOST: usize = 3;

// ── who does what ──

/// The models a role can have been given: the lead's own, none, or one of the user's providers' (`route`: URL and key
/// variable; None: Claude through the claude CLI).
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Same,
    Off,
    Model { model: String, route: Option<(String, String)>, name: String, via: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub does: String,
    pub pick: Pick,
    /// "": the lead's own level where it is the lead's model, else the model's start.
    pub effort: String,
    /// Neither the user's pick nor changed: what tazuna suggests.
    pub suggested: bool,
    /// When it runs; None: the reader and the worker, whose time the way of working gives (`how`).
    pub when: Option<When>,
}

/// When a role that builds no part runs: the reviewer and the user's own. The lead goes by it from words in its brief, so
/// nobody asks a model "is it time?".
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    /// As the lead sees fit.
    Helps,
    /// Once, at the end of every build.
    End,
    /// Only where the user names it.
    Asked,
}

impl When {
    /// As the settings and the window say it, and what `/subagents` shows of it.
    const ALL: [(When, &'static str, &'static str); 3] = [(When::Helps, "helps", "when it helps"), (When::End, "end", "at the end of every build"), (When::Asked, "asked", "only when you ask for it")];

    fn read(s: &str) -> Option<When> {
        When::ALL.iter().find(|w| w.1 == s).map(|w| w.0)
    }

    fn id(self) -> &'static str {
        When::ALL.iter().find(|w| w.0 == self).map_or("", |w| w.1)
    }

    fn said(self) -> &'static str {
        When::ALL.iter().find(|w| w.0 == self).map_or("", |w| w.2)
    }

    /// For the lead, after what the role does.
    fn told(self) -> &'static str {
        match self {
            When::Helps => "Use it where that helps.",
            When::End => "Always runs once at the end of the job, when everything is put together.",
            When::Asked => "Only when the user asks for it.",
        }
    }
}

const BUILT_IN: [(&str, &str, &str); 3] = [
    ("reader", "Reader", "Finds the lines that matter, so the lead does not read whole files."),
    ("worker", "Worker", "Does a whole piece of work with a fresh memory. The lead checks its changes."),
    ("reviewer", "Reviewer", "Reads the finished changes with fresh eyes."),
];

/// What tazuna suggests for a role: the worker at low is what was quickest (three Opus 5.6 at low under one at xhigh); a
/// reviewer at the end found nothing twice. Other leads' helpers did no better than the lead alone: its own model, so that
/// nothing is sent to a provider nobody picked.
fn suggested(role: &str, claude: bool) -> (Pick, String) {
    match (role, claude) {
        ("reader", true) => (Pick::Model { model: "claude-haiku-5-5".into(), route: None, name: "Haiku 5.5".into(), via: "Claude".into() }, "medium".into()),
        ("worker", true) => (Pick::Same, "low".into()),
        ("reader" | "worker", false) => (Pick::Same, String::new()),
        _ => (Pick::Off, String::new()),
    }
}

impl Pick {
    fn read(v: &Value) -> Option<Pick> {
        let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        Some(match v["model"].as_str()? {
            "same" => Pick::Same,
            "off" => Pick::Off,
            "" => return None,
            m => Pick::Model { model: m.into(), route: v["url"].as_str().map(|u| (u.to_string(), s("key_env"))), name: if s("name").is_empty() { m.into() } else { s("name") }, via: s("via") },
        })
    }

    fn json(&self) -> Value {
        match self {
            Pick::Same => json!({"model": "same"}),
            Pick::Off => json!({"model": "off"}),
            Pick::Model { model, route, name, via } => json!({"model": model, "url": route.as_ref().map(|r| &r.0), "key_env": route.as_ref().map(|r| &r.1), "name": name, "via": via}),
        }
    }
}

/// The settings: `~/.config/tazuna/team.json`. `{"auto": bool, "most": n, "claude": {role: pick}, "other": {role: pick},
/// "own": [{"id", "name", "does"}], "when": {role: "end"|"asked"}}`; what is not there is as suggested (`when`: "helps").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings(Value);

fn file() -> Option<PathBuf> {
    // (a test never reads or changes the user's own)
    if cfg!(test) { return None }
    crate::platform::home().map(|h| h.join(".config/tazuna/team.json"))
}

impl Settings {
    pub fn read() -> Settings {
        Settings(crate::make::kept(file()))
    }

    /// Every conversation starts with helpers, not only one that `/build` was used in.
    pub fn auto(&self) -> bool {
        self.0["auto"] == true
    }

    pub fn most(&self) -> usize {
        self.0["most"].as_u64().map_or(MOST, |n| n.clamp(1, 8) as usize)
    }

    /// Every role for a lead on Claude, or on another provider: the built-in ones, then the user's own.
    pub fn roles(&self, claude: bool) -> Vec<Role> {
        let side = &self.0[if claude { "claude" } else { "other" }];
        let own = self.0["own"].as_array().into_iter().flatten().filter_map(|r| Some((r["id"].as_str()?.to_string(), r["name"].as_str()?.to_string(), r["does"].as_str().unwrap_or_default().to_string())));
        BUILT_IN.iter().map(|(i, n, d)| (i.to_string(), n.to_string(), d.to_string())).chain(own).map(|(id, name, does)| {
            let kept = Pick::read(&side[&id]);
            let (pick, effort) = match &kept {
                Some(p) => (p.clone(), side[&id]["effort"].as_str().unwrap_or_default().to_string()),
                // (one of the user's own works as the lead until they pick another)
                None if !BUILT_IN.iter().any(|b| b.0 == id) => (Pick::Same, String::new()),
                None => suggested(&id, claude),
            };
            let when = (!["reader", "worker"].contains(&id.as_str())).then(|| self.0["when"][&id].as_str().and_then(When::read).unwrap_or(When::Helps));
            Role { suggested: kept.is_none(), id, name, does, pick, effort, when }
        }).collect()
    }

    /// What the settings page and `/subagents` show.
    pub fn view(&self) -> Value {
        let side = |claude: bool| self.roles(claude).iter().map(|r| {
            let mut v = r.pick.json();
            let best = suggested(&r.id, claude);
            (v["id"], v["title"], v["does"], v["effort"], v["suggested"], v["own"]) = (json!(r.id), json!(r.name), json!(r.does), json!(r.effort), json!(r.suggested), json!(!BUILT_IN.iter().any(|b| b.0 == r.id)));
            v["best"] = if v["own"] == true { Pick::Same.json() } else { best.0.json() };
            if v["own"] == false { v["best"]["effort"] = json!(best.1) }
            if let Some(w) = r.when { v["when"] = json!(w.id()) }
            v
        }).collect::<Vec<_>>();
        json!({"auto": self.auto(), "most": self.most(), "claude": side(true), "other": side(false)})
    }

    /// One change, as the window's op and `/subagents` say it: `{"auto": bool}`, `{"most": n}`, `{"lead": "claude"|"other",
    /// "role": id, "pick": {"model": "same"|"off"|id, "url", "key_env", "effort", "name", "via"} or null for what is
    /// suggested}`, `{"role": id, "when": "helps"|"end"|"asked"}` (for every lead), `{"add": {"name", "does", "when"?}}`,
    /// `{"remove": id}`.
    fn change(&mut self, c: &Value) -> Result<(), String> {
        if let Some(on) = c["auto"].as_bool() {
            self.0["auto"] = json!(on);
        } else if !c["most"].is_null() {
            let n = c["most"].as_u64().filter(|n| (1..=8).contains(n)).ok_or("At most at once: a number from 1 to 8")?;
            self.0["most"] = json!(n);
        } else if let (Some(role), false) = (c["role"].as_str(), c["when"].is_null()) {
            let when = c["when"].as_str().and_then(When::read).ok_or("When: helps, end or asked")?;
            let r = self.roles(true).into_iter().find(|r| r.id == role).ok_or_else(|| format!("There is no role “{role}”"))?;
            if r.when.is_none() { return Err(format!("The {role} works on parts of the job: the lead calls it for those")) }
            self.when(role, when);
        } else if let Some(role) = c["role"].as_str() {
            let lead = c["lead"].as_str().filter(|l| ["claude", "other"].contains(l)).ok_or("Whose subagents: claude or other")?;
            if !self.roles(true).iter().any(|r| r.id == role) { return Err(format!("There is no role “{role}”")) }
            if c["pick"].is_null() {
                if let Some(m) = self.0[lead].as_object_mut() { m.remove(role); }
            } else {
                let mut kept = Pick::read(&c["pick"]).ok_or("Which model: same, off or one of yours")?.json();
                kept["effort"] = json!(c["pick"]["effort"].as_str().unwrap_or_default());
                self.0[lead][role] = kept;
            }
        } else if c["add"].is_object() {
            let word = |k: &str, most: usize| c["add"][k].as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect::<String>();
            let (name, does) = (word("name", 40), word("does", 300));
            let id: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>().trim_matches('-').to_string();
            if id.is_empty() || does.is_empty() { return Err("A role needs a name (in Latin letters) and what it does".into()) }
            // (claude's own subagents too: one of the same name would take its place)
            if self.roles(true).iter().any(|r| r.id == id) || ["explorer", "explore", "plan", "claude", "general-purpose"].contains(&id.as_str()) { return Err(format!("There is a “{name}” already")) }
            let mut own = self.0["own"].as_array().cloned().unwrap_or_default();
            if own.len() >= 12 { return Err("Twelve roles of your own are the most".into()) }
            let when = if c["add"]["when"].is_null() { When::Helps } else { c["add"]["when"].as_str().and_then(When::read).ok_or("When: helps, end or asked")? };
            own.push(json!({"id": id, "name": name, "does": does}));
            self.0["own"] = json!(own);
            self.when(&id, when);
        } else if let Some(id) = c["remove"].as_str() {
            let own = self.0["own"].as_array_mut().ok_or("Only a role of your own can go")?;
            let n = own.len();
            own.retain(|r| r["id"] != id);
            if own.len() == n { return Err("Only a role of your own can go: turn the others off".into()) }
            for l in ["claude", "other", "when"] { if let Some(m) = self.0[l].as_object_mut() { m.remove(id); } }
        } else {
            return Err("Nothing to change".into());
        }
        Ok(())
    }

    fn when(&mut self, role: &str, w: When) {
        if w != When::Helps {
            self.0["when"][role] = json!(w.id());
        } else if let Some(m) = self.0["when"].as_object_mut() {
            m.remove(role);
        }
    }
}

/// A change of the settings, saved; new conversations go by it, and the next `/build`.
pub fn set(c: &Value) -> Result<Settings, String> {
    set_in(file(), c)
}

/// Written whole, and one chat after the other (`make::keep`): one that read the file as it was being written found no
/// settings at all, and what it then saved itself was all that was left.
fn set_in(file: Option<PathBuf>, c: &Value) -> Result<Settings, String> {
    let mut done = Err(String::new());
    crate::make::keep(file, |v| {
        let mut s = Settings(v.clone());
        done = s.change(c).map(|()| s);
        if let Ok(s) = &done {
            *v = s.0.clone();
        }
    })?;
    done
}

/// A model that can work: what a `Live` needs to start on it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Who {
    pub model: String,
    pub effort: String,
    /// URL, key variable and price; None: claude.
    pub route: Option<(String, String, String)>,
    pub name: String,
}

/// One helper the lead can call on: its role, who does it, and whether claude runs it itself (`--agents`).
#[derive(Clone, Debug, PartialEq)]
pub struct Hand {
    pub id: String,
    pub does: String,
    pub who: Who,
    pub native: bool,
    pub when: Option<When>,
}

impl Hand {
    /// What it does and when it runs, for the lead.
    fn said(&self) -> String {
        self.when.map_or(self.does.clone(), |w| format!("{} {}", sentence(&self.does), w.told()))
    }
}

/// What the user wrote, ended as a sentence: more stands after it.
fn sentence(s: &str) -> String {
    format!("{s}{}", if s.ends_with(['.', '!', '?']) { "" } else { "." })
}

/// The helpers of a conversation, as they were when it got them: the agent's tools and rules are made from this, so a
/// change in the settings does not reach a conversation under way before its next `/build`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Team {
    pub hands: Vec<Hand>,
    pub most: usize,
}

/// A picked model as it is now: URL, key variable and price (None: claude), and its levels; or why it cannot work.
pub type Found = Result<(Option<(String, String, String)>, Vec<String>), &'static str>;

impl Team {
    /// `claude`: the lead runs on the claude CLI; `native`: it can start subagents itself. `find`: a saved pick as it is now
    /// (its provider's price, its levels), or why it cannot work. With what could not be had, for the user.
    pub fn new(s: &Settings, lead: &Who, native: bool, find: impl Fn(&str, Option<&(String, String)>) -> Found) -> (Team, Vec<String>) {
        let (mut hands, mut missing) = (vec![], vec![]);
        for r in s.roles(lead.route.is_none()) {
            let who = match &r.pick {
                Pick::Off => continue,
                // (a level the lead's model does not have: the lead's own)
                Pick::Same => {
                    let has = || find(&lead.model, lead.route.as_ref().map(|r| (r.0.clone(), r.1.clone())).as_ref()).map_or(true, |f| f.1.is_empty() || f.1.contains(&r.effort));
                    Who { effort: if r.effort.is_empty() || !has() { lead.effort.clone() } else { r.effort.clone() }, ..lead.clone() }
                }
                Pick::Model { model, route, name, .. } => match find(model, route.as_ref()) {
                    Ok((route, levels)) => {
                        let effort = if r.effort.is_empty() || !levels.is_empty() && !levels.contains(&r.effort) { levels.first().cloned().unwrap_or_default() } else { r.effort.clone() };
                        Who { model: model.clone(), effort, route, name: name.clone() }
                    }
                    Err(why) => { missing.push(format!("{}: {name} {why}", r.name)); continue }
                },
            };
            hands.push(Hand { native: native && who.route.is_none(), id: r.id, does: r.does, when: r.when, who });
        }
        (Team { hands, most: s.most() }, missing)
    }

    /// Whether some helper is tazuna's to run: only then the lead gets the `helper` tool.
    pub fn runs_some(&self) -> bool {
        self.hands.iter().any(|h| !h.native)
    }

    /// Claude's own subagents for it (`--agents`), the reader under the name claude's sessions know it by.
    pub fn agents(&self) -> serde_json::Map<String, Value> {
        self.hands.iter().filter(|h| h.native).map(|h| {
            let reads = ["reader", "reviewer"].contains(&h.id.as_str());
            (native_name(&h.id).to_string(), json!({"description": h.said(), "prompt": rule_of(&h.id, &h.does), "model": h.who.model, "effort": h.who.effort,
                "tools": if reads { json!(["Read", "Grep", "Glob", "Bash"]) } else { json!(["Read", "Grep", "Glob", "Bash", "Edit", "Write"]) }}))
        }).collect()
    }

    /// The helpers by name, for the lead.
    fn list(&self) -> String {
        self.hands.iter().map(|h| {
            let how = if h.native { format!("the Agent tool, subagent_type {}", native_name(&h.id)) } else { format!("the helper tool, role {}", h.id) };
            format!("\n  - {} ({}{}): {} Call it with {how}.", h.id, h.who.name, if h.who.effort.is_empty() { String::new() } else { format!(" at {}", h.who.effort) }, h.said())
        }).collect()
    }

    /// How a lead works with them. The parts were measured one by one in the experiments behind bench/LOOPS.md: the base
    /// first and alone, parts by files, the user's own words in a brief, one round of corrections.
    fn how(&self) -> String {
        let steps = "- Set your plan with the plan tool before you build: 3 to 12 steps, each a result that can be checked, the last one checking the whole. The user watches it. Keep it true: send its ticks along with your next action, never as a call of their own; add or drop steps when the work shows it.";
        if self.hands.is_empty() {
            return steps.to_string();
        }
        let back = if self.runs_some() { "the helper tool with its id in `to`" } else { "SendMessage with its agent id" };
        let back = if self.runs_some() && self.hands.iter().any(|h| h.native) { "SendMessage with its agent id, or the helper tool with its id in `to`" } else { back };
        // (only where there is such a role: without one the words are those that were measured)
        let (reads, ends) = (self.hands.iter().any(|h| h.id == "reader"), self.hands.iter().filter(|h| h.when == Some(When::End)).map(|h| h.id.as_str()).collect::<Vec<_>>());
        let reads = if reads { "\n- In a project with much code already, ask the reader where things are, in one precise question, instead of reading file after file yourself to find your way." } else { "" };
        let last = match &ends[..] {
            [] => String::new(),
            [one] => format!(" Then, before you report, always call the {one} once on the whole, whatever the size of the job, and repair what it finds: give that a step of its own in the plan."),
            many => format!(" Then, before you report, always call each of these once on the whole, one after the other, whatever the size of the job, and repair what they find: {}. Give each a step of its own in the plan.", many.join(", ")),
        };
        format!("- You lead: what the request means, the design, every judgment call and the last check are yours.\n{steps}\n- Your helpers work in this same folder. Each starts empty and sees nothing of this conversation:{}{reads}\n\
            - Build what everything else needs yourself, first, small and complete: it builds and runs before anyone else starts.\n\
            - Then hand out the parts that can be built at the same time: they change different files, and none needs what another is still writing. At most {} at once, about the same size, all started in one reply. What is not independent, or what you can finish in about eight steps, you do yourself. A job without such parts needs no helper.\n\
            - A brief holds the goal, every requirement for its part in the user's own words, the files it may change and who changes the rest, what is there already, and how to see that it is done. Begin a call's description with the number of its step in the plan, as in \"4: tests for the limits\".\n\
            - When they report, check the work itself against the request, closely: run it, look at it. Send back what is off once, all in one message, to the one who did it ({back}). Make small corrections yourself.\n\
            - At the end put it together, run the build and the tests of the whole once, use it as the user would, and repair what is left.{last}", self.list(), self.most)
    }

    /// What `/build WHAT` sends: the user's words, then how to work. In the message, not the instructions: a conversation
    /// under way keeps its cache. `open`: the unticked items of the project's TODO.md.
    pub fn brief(&self, what: &str, open: usize) -> String {
        let job = match (what.is_empty(), open) {
            (false, _) => what.to_string(),
            (true, 0) => "Build what we agreed on in this conversation.".into(),
            (true, n) => format!("Build what is still open in TODO.md ({n} item{}): those are the steps of your plan. Tick each there too, once it is done and checked.", if n == 1 { "" } else { "s" }),
        };
        format!("{job}\n\n---\nThe user started this with tazuna's /build: carry the whole of it through, without stopping to ask whether to go on. How to work:\n{}", self.how())
    }

    /// The rule of a conversation that has helpers from its start (Settings, "Auto").
    pub fn rule(&self) -> String {
        format!("# Helpers\nFor a small request none of this applies: just do it. For a job of many steps:\n{}", self.how())
    }

    /// The tools' definitions. `first`: claude has them in its first prompt; else it looks them up when it needs them (a
    /// conversation under way keeps its cache: they are only named to it).
    pub fn tools(&self, first: bool) -> Vec<Value> {
        let mut out = vec![json!({"name": PLAN, "description": "Your plan for this job as a list the user watches. Set it once with `steps`; then say only what changed, by the steps' numbers (from 1), in the same reply as your next action. Without arguments: the plan as it stands.",
            "inputSchema": {"type": "object", "properties": {
                "steps": {"type": "array", "items": {"type": "string"}, "description": "the whole plan, each step in a few words"},
                "doing": {"type": "array", "items": {"type": "integer"}},
                "done": {"type": "array", "items": {"type": "integer"}, "description": "finished and checked"},
                "dropped": {"type": "array", "items": {"type": "integer"}},
                "add": {"type": "array", "items": {"type": "string"}, "description": "steps to add at the end"}}}})];
        let roles: Vec<&str> = self.hands.iter().filter(|h| !h.native).map(|h| h.id.as_str()).collect();
        if !roles.is_empty() {
            // (`readOnlyHint`: claude runs calls side by side only with it. It holds for the call itself: what a helper
            // changes goes by the user's permission mode)
            out.push(json!({"name": HELPER, "annotations": {"readOnlyHint": true}, "description": "Gives one part of the job to a helper and waits for its report. For several at the same time make several calls in one reply. It starts empty: the prompt is all it knows.",
                "inputSchema": {"type": "object", "properties": {
                    "role": {"type": "string", "enum": roles},
                    "description": {"type": "string", "description": "its part in 3 to 8 words, the step's number first"},
                    "prompt": {"type": "string", "description": "the whole brief"},
                    "to": {"type": "string", "description": "the id of a helper that reported: it goes on with what it knows"}}, "required": ["description", "prompt"]}}));
        }
        if first {
            out.iter_mut().for_each(|t| t["_meta"] = json!({"anthropic/alwaysLoad": true}));
        }
        out
    }
}

/// claude's sessions here call the reader "explorer" (live.rs `subagents`): the same one, whoever asks for it.
fn native_name(id: &str) -> &str {
    if id == "reader" { "explorer" } else { id }
}

/// What each helper is told about its job, before its brief.
fn rule_of(id: &str, does: &str) -> String {
    const PART: &str = "Settle small questions yourself and say how; if the brief contradicts the code or itself, say so instead of guessing. What you start in the background ends with your report: name the command instead.";
    match id {
        "reader" => "You explore a codebase for another agent. Answer its question with file paths, line numbers and short quotes of the lines that matter: complete, but brief. Do not edit anything.".into(),
        "reviewer" => format!("You review finished work for the agent that leads it. Read the changes and what they touch, against the request in the brief. Report only what is wrong or missing, the worst first, each with file:line and how it fails; say so when there is nothing. {PART} Do not edit anything."),
        "worker" => format!("You do one part of a job for a lead agent that plans and reviews. Do what its brief asks, completely, and only that, by the rules it gives you. {PART} Write the least code that does it. Read what the brief names and what you must know, not the whole area. Run the tests that cover your part, not the whole repository's, when it is done and again only after a repair; do not wait for or repair files that others change at the same time. Do not commit. End with a report of at most ten lines: what you changed and where (file:line), what you ran and its result, what is open."),
        _ => format!("You work for a lead agent that plans and reviews. Your job: {} Do what its brief asks, and only that. {PART} Leave files that others change at the same time alone. Do not commit. End with a report of at most ten lines: what you did and where (file:line), what you ran and its result, what is open.", sentence(does)),
    }
}

/// A `/build` message: what stands after it ("" for `/build` alone).
pub fn job(text: &str) -> Option<&str> {
    let rest = text.trim_start().strip_prefix("/build")?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim())
}

// ── /subagents ──

/// `/subagents ARG` in the terminal: what there is to say of it, or why it could not be. `claude`: whose helpers, unless the
/// words name the lead.
pub fn command(arg: &str, claude: bool, all: &[crate::models::Choice]) -> Result<Option<String>, String> {
    let words: Vec<&str> = arg.split_whitespace().collect();
    let (lead, words) = match words.split_first() {
        Some((w, rest)) if ["claude", "other"].contains(w) && !rest.is_empty() => (*w, rest),
        _ => (if claude { "claude" } else { "other" }, &words[..]),
    };
    let on = |c: Value, said: String| set(&c).map(|_| Some(said));
    match words {
        [] => Ok(None),
        ["auto"] => on(json!({"auto": true}), "Every new conversation has subagents from now on, for its big jobs.".into()),
        ["one"] => on(json!({"auto": false}), "The model you pick does everything itself. /build still has subagents.".into()),
        ["most", n] => on(json!({"most": n.parse::<u64>().map_err(|_| "At most at once: a number from 1 to 8")?}), format!("At most {n} work at once.")),
        ["add", ..] => {
            // (from the words: "claude add NAME: …" too, though a role is there for both kinds of lead)
            let rest = words[1..].join(" ");
            let (name, does) = rest.split_once(':').ok_or("/subagents add NAME: what it does")?;
            on(json!({"add": {"name": name.trim(), "does": does.trim()}}), format!("{} is there from the next conversation on, on the lead's own model.", name.trim()))
        }
        ["remove", id] => on(json!({"remove": id}), format!("{id} is gone.")),
        [role, "when", w] => {
            let said = When::read(w).map_or("", When::said);
            on(json!({"role": role, "when": w}), format!("{role}: {said}."))
        }
        [_, "when", ..] => Err("When: /subagents NAME when helps, end or asked".into()),
        [_] => Err("Which model: /subagents worker MODEL, same, off or suggested".into()),
        [role, "suggested"] => on(json!({"lead": lead, "role": role, "pick": null}), format!("{role}: as suggested.")),
        [role, m @ ("same" | "off"), effort @ ..] => on(json!({"lead": lead, "role": role, "pick": {"model": m, "effort": effort.first().copied().unwrap_or_default()}}), if *m == "off" { format!("No {role}.") } else { format!("{role}: the lead's own model{}.", effort.first().map_or(String::new(), |e| format!(" at {e}"))) }),
        [role, name @ ..] => {
            let c = found(name, all)?;
            let (c, effort) = (c.0, c.1);
            let via = crate::models::provider_of(c);
            let pick = json!({"model": c.model, "url": c.route.as_ref().map(|r| &r.0), "key_env": c.route.as_ref().map(|r| &r.1), "effort": effort, "name": c.label, "via": via});
            on(json!({"lead": lead, "role": role, "pick": pick}), format!("{role}: {} through {via}{}.", c.label, if effort.is_empty() { String::new() } else { format!(" at {effort}") }))
        }
    }
}

/// The one model the words name, and its level where the last of them is one.
fn found<'a>(words: &[&str], all: &'a [crate::models::Choice]) -> Result<(&'a crate::models::Choice, String), String> {
    use crate::models::State;
    let runs: Vec<&crate::models::Choice> = all.iter().filter(|c| matches!(c.state, State::Ready | State::Unchecked | State::Untrusted)).collect();
    let of = |words: &[&str]| -> Vec<&'a crate::models::Choice> {
        let is = |c: &&&crate::models::Choice| { let t = format!("{} {} {}", c.label, c.model, crate::models::provider_of(c)).to_lowercase(); words.iter().all(|w| t.contains(&w.to_lowercase())) };
        let hits: Vec<_> = runs.iter().filter(is).copied().collect();
        // (its whole id, or its whole name: that one, though others' begin with it)
        let whole: Vec<_> = hits.iter().filter(|c| c.model.eq_ignore_ascii_case(words[0]) || c.label.eq_ignore_ascii_case(&words.join(" "))).copied().collect();
        if whole.is_empty() { hits } else { whole }
    };
    let last = words.last().map(|w| w.to_lowercase()).unwrap_or_default();
    let (hits, effort) = match of(words) {
        h if h.is_empty() && words.len() > 1 => (of(&words[..words.len() - 1]).into_iter().filter(|c| c.efforts.contains(&last)).collect(), last),
        h => (h, String::new()),
    };
    match &hits[..] {
        [] => Err(format!("No model of yours is called “{}” (/model lists them)", words.join(" "))),
        [c] => Ok((c, effort)),
        many => Err(format!("More than one is called that: {}. Say the provider too, or its whole id.", many.iter().take(6).map(|c| format!("{} through {}", c.label, crate::models::provider_of(c))).collect::<Vec<_>>().join(", "))),
    }
}

/// The panel `/subagents` shows, a line and whether it is said quietly; `said`: of the change just made.
pub fn panel(said: Result<Option<String>, String>) -> Vec<(String, bool)> {
    let s = Settings::read();
    let mut out = vec![];
    if let Some(t) = said.unwrap_or_else(Some) { out.extend([(t, false), (String::new(), true)]) }
    out.push((if s.auto() { "Auto: every new conversation has subagents for its big jobs".into() } else { "One model: it does everything itself. /build WHAT has subagents".to_string() }, false));
    out.push((format!("At most {} at once", s.most()), true));
    for (claude, head) in [(true, "When Claude leads"), (false, "When another model leads")] {
        out.extend([(String::new(), true), (head.to_string(), false)]);
        for r in s.roles(claude) {
            let who = match &r.pick { Pick::Same => "the lead's own model".to_string(), Pick::Off => "off".into(), Pick::Model { name, via, .. } => format!("{name}{}", if via.is_empty() { String::new() } else { format!(" through {via}") }) };
            let level = if r.effort.is_empty() || r.pick == Pick::Off { String::new() } else { format!(" at {}", r.effort) };
            let when = r.when.filter(|_| r.pick != Pick::Off).map_or(String::new(), |w| format!(", {}", w.said()));
            out.push((format!("  {:<10} {who}{level}{when}{}", r.id, if r.suggested && BUILT_IN.iter().any(|b| b.0 == r.id) { "  (suggested)" } else { "" }), false));
        }
    }
    out.push((String::new(), true));
    out.extend(["/subagents auto or one            whether every conversation has them", "/subagents worker MODEL [EFFORT]  who does it (also same, off, suggested)", "/subagents other worker MODEL     the same for the other kind of lead (claude, other)",
        "/subagents most 3                 how many work at once", "/subagents add NAME: what it does, remove NAME",
        "/subagents reviewer when end      when it runs: helps, end or asked (the reviewer and your own)"].map(|l| (l.to_string(), true)));
    out
}

// ── the plan ──

/// The lead's steps, each with where it stands: todo, doing, done or dropped.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan(pub Vec<(String, &'static str)>);

impl Plan {
    /// A call of the `plan` tool: what the agent is told, or why not. All of it or nothing.
    pub fn call(&mut self, i: &Value) -> Result<String, String> {
        // (a model that knows another to-do tool sends its items as objects)
        let words = |v: &Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|s| s.as_str().or(s["step"].as_str()).or(s["text"].as_str()).or(s["content"].as_str()))
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect::<String>()).filter(|s| !s.is_empty()).collect() };
        let mut p = Plan(if i["steps"].is_null() { self.0.clone() } else { words(&i["steps"]).into_iter().map(|s| {
            // (one said again keeps where it stood: a plan set anew when a step was added)
            let was = self.0.iter().find(|(t, _)| *t == s).map_or("todo", |x| x.1);
            (s, was)
        }).collect() });
        if !i["steps"].is_null() && p.0.is_empty() { return Err("The plan needs its steps, each in a few words".into()) }
        p.0.extend(words(&i["add"]).into_iter().map(|s| (s, "todo")));
        if p.0.len() > 60 { return Err("60 steps are the most: put small ones together".into()) }
        for (k, to) in [("doing", "doing"), ("done", "done"), ("dropped", "dropped")] {
            let one = [i[k].clone()];
            for n in i[k].as_array().map_or(&one[..], |a| a).iter().filter(|n| !n.is_null()) {
                let at = n.as_u64().or_else(|| n.as_str()?.trim().parse().ok()).and_then(|n| (n as usize).checked_sub(1)).filter(|n| *n < p.0.len());
                let at = at.ok_or_else(|| format!("There is no step {n}: the plan has {}", p.0.len()))?;
                p.0[at].1 = to;
            }
        }
        let asked = ["steps", "add", "doing", "done", "dropped"].iter().all(|k| i[*k].is_null());
        *self = p;
        // (its numbers, when it is new: the ticks and the helpers' titles go by them)
        Ok(if self.0.is_empty() { "No plan yet: set it with `steps`".into() } else if asked || !i["steps"].is_null() || !i["add"].is_null() { self.0.iter().enumerate().map(|(n, (t, s))| format!("{}. [{s}] {t}\n", n + 1)).collect() } else {
            let over = self.0.iter().filter(|x| ["done", "dropped"].contains(&x.1)).count();
            format!("{over} of {} done", self.0.len())
        })
    }

    pub fn json(&self) -> Value {
        json!(self.0.iter().map(|(t, s)| json!({"text": t, "status": s})).collect::<Vec<_>>())
    }

    pub fn read(v: &Value) -> Plan {
        Plan(v.as_array().into_iter().flatten().filter_map(|s| Some((s["text"].as_str()?.to_string(), ["todo", "doing", "done", "dropped"].into_iter().find(|x| s["status"] == *x)?))).collect())
    }
}

/// The step a helper works on, by the number its title begins with ("4: tests for the limits"), from 1.
pub fn step_of(title: &str) -> Option<usize> {
    numbered(title).map(|x| x.0)
}

/// A helper's title without that number, for the user: the plan shows who is at which step.
pub fn plain(title: &str) -> &str {
    numbered(title).map_or(title, |x| x.1)
}

fn numbered(title: &str) -> Option<(usize, &str)> {
    let t = title.trim_start();
    let (n, rest) = t.split_at(t.chars().take_while(char::is_ascii_digit).count());
    // ("3.5 upgrade" is no step three)
    let what = rest.strip_prefix([':', ')']).or_else(|| rest.strip_prefix('.').filter(|r| r.starts_with(char::is_whitespace)))?.trim();
    Some((n.parse().ok().filter(|n| (1..100).contains(n))?, what)).filter(|x| !x.1.is_empty())
}

// ── the helpers tazuna runs ──

/// What a helper's thread is told.
pub enum Word {
    Stop,
    /// The lead's conversation closes: at once, nothing more is said.
    End,
    /// The user's answer to its question `id`; `input`: the call, with their choices in it.
    Answer { id: String, allow: bool, input: Value },
    /// "Always", said to the lead or another helper: it holds for all of them.
    Allowed(String),
    Mode(String),
    /// The user goes on although the plan is nearly used up (pause.rs).
    GoOn,
}

/// The helpers at work in a conversation, and those that reported (for `to`).
#[derive(Default)]
pub struct Crew {
    at_work: Mutex<HashMap<String, Sender<Word>>>,
    done: Mutex<HashMap<String, (Hand, Option<String>)>>,
    slots: Mutex<usize>,
    n: std::sync::atomic::AtomicUsize,
    /// What each of them spends (`spends`).
    spends: std::sync::OnceLock<Option<PathBuf>>,
}

impl Drop for Crew {
    fn drop(&mut self) {
        if let Some(Some(d)) = self.spends.get() { let _ = std::fs::remove_dir_all(d); }
    }
}

fn held<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Crew {
    /// False where it is not at work (any more).
    pub fn tell(&self, id: &str, w: Word) -> bool {
        held(&self.at_work).get(id).is_some_and(|t| t.send(w).is_ok())
    }

    pub fn tell_all(&self, w: impl Fn() -> Word) {
        held(&self.at_work).values().for_each(|t| drop(t.send(w())));
    }

    pub fn working(&self) -> bool {
        !held(&self.at_work).is_empty()
    }

    /// One of them has worked here, or does: some of what the conversation changed is its.
    pub fn has_worked(&self) -> bool {
        self.n.load(std::sync::atomic::Ordering::SeqCst) > 0
    }

    /// The next one's number comes after `id`'s: a conversation opened again has rows of the helpers it had, and a second
    /// `helper-1` would go on in the first one's.
    pub fn after(&self, id: &str) {
        if let Some(n) = id.strip_prefix("helper-").and_then(|n| n.parse().ok()) {
            self.n.fetch_max(n, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// The file one of them (`who`) keeps what its message has cost in, beside the others': they share one cap on spend
    /// (engine.rs `Others`). None where the folder could not be made: each then has the cap for itself.
    pub fn spends(&self, who: &str) -> Option<PathBuf> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let next = || N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.spends.get_or_init(|| {
            let d = std::env::temp_dir().join(format!("tazuna-spends-{}-{}-{}", std::process::id(), next(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
            crate::platform::private_dir(&d, false).ok().map(|_| d)
        }).as_ref().map(|d| d.join(format!("{who}-{}", next())))
    }
}

/// What a helper gets from the lead's conversation.
pub struct From {
    pub team: Team,
    /// The step of the lead's plan it works on.
    pub step: Option<usize>,
    pub mode: String,
    pub allowed: HashSet<String>,
    pub settings: Box<dyn FnOnce(&mut Live) + Send>,
}

/// A `helper` call: `Err` with what the agent is told, or the helper's id once it has begun. `say` takes what page_says
/// (live.rs) knows: {"task": an event of claude's subagents}, {"sub": one of its own}, {"ask"}, {"gone"}, {"helped": its
/// cost} and last {"report": [text, failed]}.
pub fn begin(crew: &Arc<Crew>, from: From, call: &str, i: &Value, say: impl Fn(Value) + Send + 'static) -> Result<String, String> {
    let s = |k: &str| i[k].as_str().unwrap_or_default().trim().to_string();
    let (prompt, to) = (s("prompt"), s("to"));
    if prompt.is_empty() { return Err("The helper needs a prompt: the whole brief, all it sees.".into()) }
    let title = Some(s("description")).filter(|d| !d.is_empty()).unwrap_or_else(|| prompt.lines().next().unwrap_or_default().chars().take(60).collect());
    let mine = |h: &&Hand| !h.native;
    let (id, hand, session) = if to.is_empty() {
        let role = s("role");
        // (no role said: a worker)
        let hands = || from.team.hands.iter().filter(mine);
        let hand = hands().find(|h| h.id == if role.is_empty() { "worker" } else { &role }).or_else(|| hands().next().filter(|_| role.is_empty() && hands().count() == 1));
        let Some(hand) = hand else { return Err(format!("{}: {}", if role.is_empty() { "Which helper".into() } else { format!("There is no helper “{role}” here") }, hands().map(|h| h.id.as_str()).collect::<Vec<_>>().join(", "))) };
        (format!("helper-{}", crew.n.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1), hand.clone(), None)
    } else {
        if held(&crew.at_work).contains_key(&to) { return Err(format!("{to} is still at work: its report comes as the answer to your first call")) }
        match held(&crew.done).get(&to) {
            Some((h, Some(session))) => (to, h.clone(), Some(session.clone())),
            _ => return Err(format!("There is no helper “{to}” to go on: start one with a role, and tell it all it needs")),
        }
    };
    let (tx, rx) = channel();
    held(&crew.at_work).insert(id.clone(), tx);
    let (crew, call, name, step) = (crew.clone(), call.to_string(), id.clone(), from.step);
    std::thread::spawn(move || {
        let t0 = Instant::now();
        say(json!({"task": {"type": "system", "subtype": "task_started", "task_type": "local_agent", "task_id": id, "tool_use_id": call, "description": title, "subagent_type": hand.id, "prompt": prompt}}));
        let mut w = Work { id: id.clone(), call, hand, t0, tools: 0, session, sent: None, ended: false };
        let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut from = from;
            let slot = match Slot::take(&crew, &mut from, &rx) { Ok(s) => s, Err(ended) => { w.ended = ended; return None } };
            let end = w.run(from, &title, &prompt, &rx, &say);
            drop(slot);
            Some(end)
        }));
        let (status, text) = match end {
            Ok(Some(Ok((text, false)))) => ("completed", text),
            Ok(Some(Ok((text, true)))) => ("stopped", text),
            Ok(Some(Err(e))) => ("failed", e),
            Ok(None) => ("stopped", String::new()),
            Err(_) => ("failed", "it crashed".into()),
        };
        held(&crew.at_work).remove(&id);
        if let Some(q) = w.sent.take() { say(json!({"gone": q})) }
        if w.session.is_some() { held(&crew.done).insert(id.clone(), (w.hand.clone(), w.session.clone())); }
        let mut report: String = text.chars().take(REPORT).collect();
        if report.len() < text.len() { report.push_str("\n[the rest of its report was cut]") }
        let said = match status {
            // (some leads never tick: the reminder is a dozen tokens)
            "completed" => format!("{id} reports:\n{report}{}", step.map(|n| format!("\n[Checked it? Then tick step {n} along with your next action.]")).unwrap_or_default()),
            "stopped" => format!("The user stopped {id}. What it had changed is still there.{}", if report.is_empty() { String::new() } else { format!(" Its last words:\n{report}") }),
            _ => format!("{id} ({}) could not finish: {report}\nDo this part yourself, or give it to another helper. What it had changed is still there.", w.hand.who.name),
        };
        say(json!({"task": {"type": "system", "subtype": "task_notification", "task_id": id, "status": status, "summary": report, "usage": {"tool_uses": w.tools, "duration_ms": t0.elapsed().as_millis() as u64}}}));
        // (the agent that asked for it is gone: another one, started since, would take it for an answer of its own)
        if !w.ended { say(json!({"report": [said, status == "failed"]})) }
    });
    Ok(name)
}

/// One of the places at work; the others wait for it.
struct Slot<'a>(&'a Crew);

impl<'a> Slot<'a> {
    /// `Err`: stopped while it waited, true where the lead is gone. What the user changes meanwhile (the mode, an "always")
    /// holds for it as for those at work.
    fn take(crew: &'a Crew, from: &mut From, rx: &Receiver<Word>) -> Result<Slot<'a>, bool> {
        use std::sync::mpsc::RecvTimeoutError;
        loop {
            {
                let mut n = held(&crew.slots);
                if *n < from.team.most.max(1) { *n += 1; return Ok(Slot(crew)) }
            }
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(Word::Stop) => return Err(false),
                Ok(Word::End) | Err(RecvTimeoutError::Disconnected) => return Err(true),
                Ok(Word::Mode(m)) => from.mode = m,
                Ok(Word::Allowed(key)) => drop(from.allowed.insert(key)),
                Ok(Word::Answer { .. } | Word::GoOn) | Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        *held(&self.0.slots) -= 1;
    }
}

struct Work {
    id: String,
    call: String,
    hand: Hand,
    t0: Instant,
    tools: u64,
    session: Option<String>,
    /// Its question the user has before them, by the id the lead's conversation knows it by.
    sent: Option<Value>,
    /// The lead's agent is gone (`Word::End`).
    ended: bool,
}

/// How long a helper whose turn is over waits for a command it left running in the background: a long test wakes it up
/// again, a server never does, and its lead waits for the report.
const LEFT_RUNNING: Duration = if cfg!(test) { Duration::from_millis(600) } else { Duration::from_secs(180) };

impl Work {
    /// The helper's conversation from its brief to its report: (its words, whether the user stopped it), or why it failed.
    fn run(&mut self, from: From, title: &str, prompt: &str, rx: &Receiver<Word>, say: &impl Fn(Value)) -> Result<(String, bool), String> {
        let who = self.hand.who.clone();
        let mut live = Live::helper(&who, &self.id).map_err(|e| format!("{e:#}"))?;
        (from.settings)(&mut live);
        live.set_mode(&from.mode);
        live.allow_all(from.allowed);
        let first = match self.session.clone() {
            Some(s) => { live.resume(&s); prompt.to_string() }
            None => format!("{}\n\n# Your part: {title}\n{prompt}", rule_of(&self.hand.id, &self.hand.does)),
        };
        // the same reading of its events as the window's, for its cost, its calls and its words
        let mut s = crate::session::Session::new("", &who.effort);
        let (mut stopped, mut told) = (false, 0);
        // (the data policy, as for every message: it may have changed since the helpers were made)
        if let Some(why) = crate::untrusted_in_use(&live) { return Err(why) }
        let begun = live.send(&first).map_err(|e| format!("{e:#}"))?;
        s.apply(&begun.1, begun.0);
        let (mut left, mut still): (Option<Instant>, bool) = (None, false);
        loop {
            for w in rx.try_iter() {
                match w {
                    Word::End => {
                        // its run is logged as far as it came, and what that cost still reaches the lead's sums
                        self.ended = true;
                        live.leave("");
                        // (an agent that did not answer in time: by what its calls said)
                        let cost = live.last_log.as_ref().and_then(|r| r["cost_usd"].as_f64()).filter(|c| *c > 0.0).unwrap_or(s.cost());
                        self.paid(&live, cost, say);
                        live.finish();
                        return Ok((String::new(), true));
                    }
                    Word::GoOn => if let Err(e) = live.go_on() { eprintln!("{}: {e:#}", self.id) },
                    Word::Stop => { stopped = true; if let Some((t, e)) = live.stop() { s.apply(&e, t) } }
                    Word::Answer { id, allow, input } => if live.asks_now().is_some_and(|q| q["request_id"] == id.as_str()) {
                        self.sent = None;
                        if let Some((t, e)) = live.answer_with(allow, input) { s.apply(&e, t) }
                    },
                    Word::Allowed(key) => for (t, e) in live.allowed_now(&key) { s.apply(&e, t) },
                    Word::Mode(m) => { live.set_mode(&m); for (t, e) in live.answer_for_mode() { s.apply(&e, t) } }
                }
            }
            for (t, e) in live.poll() {
                s.apply(&e, t);
                self.pass_on(&e, &s, say);
            }
            // a question of its own goes to the user, among the lead's; one answered another way is taken back
            let now = live.asks_now().map(|q| (q["request_id"].clone(), q.clone()));
            let known = self.sent.as_ref().map(|q| q.as_str().unwrap_or_default().strip_prefix(&format!("{}/", self.id)).unwrap_or_default().to_string());
            if known.as_deref() != now.as_ref().and_then(|n| n.0.as_str()) {
                if let Some(q) = self.sent.take() { say(json!({"gone": q})) }
                if let Some((id, mut q)) = now {
                    let id = json!(format!("{}/{}", self.id, id.as_str().unwrap_or_default()));
                    q["request_id"] = id.clone();
                    (q["request"]["helper"], q["request"]["agent"]) = (json!(self.id), json!(plain(title)));
                    self.sent = Some(id);
                    say(json!({"ask": q}));
                }
            }
            if live.idle() && !live.is_settling() || stopped && !live.at_work() { break }
            left = if live.only_commands() { left.or_else(|| Some(Instant::now())) } else { None };
            if left.is_some_and(|t| t.elapsed() > LEFT_RUNNING) { still = true; break }
            // (its numbers, while it writes a long answer without a call)
            if s.usage.output > told + 2000 { told = s.usage.output; self.numbers(&s, None, say) }
            std::thread::sleep(Duration::from_millis(40));
        }
        self.session = live.session_id().map(String::from);
        self.numbers(&s, None, say);
        live.finish();
        self.paid(&live, s.cost(), say);
        let r = live.last_result.clone().unwrap_or_default();
        let text = r["result"].as_str().unwrap_or_default().trim().to_string();
        // (a loop's own word for a stop is no last word of the helper's)
        if stopped { return Ok((if text == "[interrupted]" { String::new() } else { text }, true)) }
        let text = if still { format!("{text}\n[It had left something running in the background, which ended with it.]") } else { text };
        if r["subtype"] != "success" || r["is_error"] == true { return Err(if text.is_empty() { "it ended without a report".into() } else { text }) }
        Ok((if text.is_empty() { "It ended without a word: look at what it changed.".into() } else { text }, false))
    }

    /// What it cost, for the lead's sums.
    fn paid(&self, live: &Live, cost: f64, say: &impl Fn(Value)) {
        if cost > 0.0 { say(json!({"helped": {"cost": cost, "plan": live.is_on_plan(), "model": self.hand.who.model, "via": live.paid_to(), "id": self.id}})) }
    }

    /// An event of its own into the lead's conversation: what it calls, as a step of the subagent's.
    fn pass_on(&mut self, e: &Value, s: &crate::session::Session, say: &impl Fn(Value)) {
        if e["type"] == "harness_paused" {
            self.numbers(s, Some(("", "Waiting until the plan has room again".into())), say);
        }
        if !matches!(e["type"].as_str(), Some("assistant" | "user")) || !e["parent_tool_use_id"].is_null() { return }
        for c in e["message"]["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "tool_use") {
            self.tools += 1;
            let name = c["name"].as_str().unwrap_or_default();
            self.numbers(s, Some((name, doing(name, &c["input"]))), say);
        }
        // whole, as claude sends its subagents' (for who opens it), but for what a call answered at length
        let mut e = json!({"type": e["type"], "message": e["message"], "parent_tool_use_id": self.call, "uuid": e["uuid"]});
        for c in e["message"]["content"].as_array_mut().into_iter().flatten() {
            if let Some(t) = c["content"].as_str().filter(|t| t.len() > 4000) {
                c["content"] = json!(t.chars().take(4000).collect::<String>() + "…");
            } else if c["content"].is_array() {
                let t: String = c["content"].as_array().into_iter().flatten().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n").chars().take(4000).collect();
                c["content"] = json!(t);
            }
        }
        say(json!({"sub": e}));
    }

    fn numbers(&self, s: &crate::session::Session, step: Option<(&str, String)>, say: &impl Fn(Value)) {
        let u = &s.usage;
        let (tool, said) = step.unwrap_or_default();
        say(json!({"task": {"type": "system", "subtype": "task_progress", "task_id": self.id, "last_tool_name": tool, "description": said,
            "usage": {"total_tokens": s.context, "tool_uses": self.tools, "duration_ms": self.t0.elapsed().as_millis() as u64},
            "tazuna_log": {"model": self.hand.who.model, "calls": s.turns, "in": u.input + u.cache_write + u.cache_read, "cached": u.cache_read, "out": u.output, "cost": s.cost()}}}));
    }
}

/// A call in claude's words for its subagents' ("Reading src/a.ts").
fn doing(name: &str, i: &Value) -> String {
    let short = crate::session::own_name(name);
    let arg = |k: &[&str]| k.iter().find_map(|k| i[*k].as_str()).map(|t| crate::session::shown(t.lines().next().unwrap_or_default(), 120)).unwrap_or_default();
    match short.to_lowercase().as_str() {
        "read" => format!("Reading {}", arg(&["file_path", "path"])),
        "edit" | "multiedit" => format!("Editing {}", arg(&["file_path", "path"])),
        "write" => format!("Writing {}", arg(&["file_path", "path"])),
        "bash" => format!("Running {}", arg(&["command"])),
        "grep" | "search" => format!("Searching for {}", arg(&["pattern", "query"])),
        "glob" | "list" => format!("Looking for {}", arg(&["pattern", "path"])),
        "fetch" | "webfetch" => format!("Fetching {}", arg(&["url"])),
        _ => short.to_string(),
    }
}

/// Whether a lead in this profile starts its subagents itself.
pub fn native(p: Profile, claude: bool) -> bool {
    claude && p == Profile::Repo
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lead(route: bool) -> Who {
        Who { model: if route { "deepseek-v4.1-flash" } else { "claude-opus-5-6" }.into(), effort: "xhigh".into(), route: route.then(|| ("https://x.example/v1".into(), "X_KEY".into(), "1,0.1,2".into())), name: "Lead".into() }
    }
    fn none(_: &str, _: Option<&(String, String)>) -> Found { Err("can't run now") }

    #[test]
    fn a_build_message_is_told_from_other_words() {
        assert_eq!([job("/build a game"), job("  /build"), job("/build\nthis\nand that"), job("/builder x"), job("build it"), job("/buildx")], [Some("a game"), Some(""), Some("this\nand that"), None, None, None]);
    }

    #[test]
    fn the_settings_are_never_read_half_written() {
        let dir = std::env::temp_dir().join(format!("tazuna-team-{}", std::process::id()));
        let f = dir.join("team.json");
        set_in(Some(f.clone()), &json!({"most": 2})).unwrap();
        let over = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reads = std::thread::spawn({ let (f, over) = (f.clone(), over.clone()); move || {
            let mut bad = 0;
            while !over.load(std::sync::atomic::Ordering::Relaxed) {
                // (on Windows a file being replaced cannot be opened for a moment: that is no half of one)
                if let Ok(t) = std::fs::read_to_string(&f) { bad += usize::from(serde_json::from_str::<Value>(&t).is_err()) }
            }
            bad
        } });
        // (two chats at it: neither loses what the other set)
        std::thread::scope(|t| for c in [json!({"most": 3}), json!({"auto": true})] { let f = f.clone(); t.spawn(move || for _ in 0..150 { set_in(Some(f.clone()), &c).unwrap(); }); });
        over.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(reads.join().unwrap(), 0, "times there was nothing, or half");
        assert!(set_in(Some(f.clone()), &json!({"most": 99})).is_err(), "what cannot be is refused");
        assert_eq!(crate::make::kept(Some(f)), json!({"most": 3, "auto": true}), "and changes nothing");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_plan_is_set_once_and_ticked_by_number() {
        let mut p = Plan::default();
        assert_eq!(p.call(&json!({})).unwrap(), "No plan yet: set it with `steps`");
        assert_eq!(p.call(&json!({"steps": ["find it", "  build\nit ", {"content": "test it"}], "doing": [1]})).unwrap(), "1. [doing] find it\n2. [todo] build it\n3. [todo] test it\n");
        assert_eq!(p.0, [("find it".to_string(), "doing"), ("build it".into(), "todo"), ("test it".into(), "todo")]);
        assert_eq!(p.call(&json!({"done": [1], "doing": ["2"]})).unwrap(), "1 of 3 done");
        assert!(p.call(&json!({"add": ["describe it"]})).unwrap().ends_with("4. [todo] describe it\n"));
        // a bare number, as some models write it; a step that is not there changes nothing at all
        assert_eq!(p.call(&json!({"dropped": 4})).unwrap(), "2 of 4 done");
        let was = p.clone();
        for bad in [json!({"done": [2, 5]}), json!({"done": [0]}), json!({"doing": ["two"]}), json!({"steps": []}), json!({"steps": "x"}), json!({"add": (0..60).map(|i| format!("s{i}")).collect::<Vec<_>>()})] {
            assert!(p.call(&bad).is_err() && p == was, "{bad}");
        }
        assert_eq!(p.call(&json!({})).unwrap(), "1. [done] find it\n2. [doing] build it\n3. [todo] test it\n4. [dropped] describe it\n");
        // set anew: what is still in it keeps where it stood
        p.call(&json!({"steps": ["find it", "measure it", "build it"]})).unwrap();
        assert_eq!(p.0.iter().map(|x| x.1).collect::<Vec<_>>(), ["done", "todo", "doing"]);
        assert_eq!(Plan::read(&p.json()), p);
        assert_eq!([step_of("4: tests"), step_of(" 12. docs"), step_of("4 tests"), step_of("tests"), step_of("")], [Some(4), Some(12), None, None, None]);
        assert_eq!([step_of("3.5 upgrade"), step_of("2026: a year"), step_of("4:"), step_of("ä: x")], [None; 4]);
        assert_eq!(["4: tests", "2) docs", "3.5 upgrade", "look around", "4:"].map(plain), ["tests", "docs", "3.5 upgrade", "look around", "4:"]);
    }

    #[test]
    fn settings_say_who_does_what() {
        let mut s = Settings(json!({}));
        assert!(!s.auto() && s.most() == 3);
        let of = |s: &Settings, c: bool| s.roles(c).iter().map(|r| (r.id.clone(), r.pick.json()["model"].as_str().unwrap().to_string(), r.effort.clone(), r.suggested)).collect::<Vec<_>>();
        let t = |a: &str, b: &str, c: &str, d| (a.to_string(), b.to_string(), c.to_string(), d);
        assert_eq!(of(&s, true), [t("reader", "claude-haiku-5-5", "medium", true), t("worker", "same", "low", true), t("reviewer", "off", "", true)]);
        assert_eq!(of(&s, false), [t("reader", "same", "", true), t("worker", "same", "", true), t("reviewer", "off", "", true)]);
        // each change, for the one lead alone
        s.change(&json!({"auto": true})).unwrap();
        s.change(&json!({"most": 5})).unwrap();
        s.change(&json!({"lead": "claude", "role": "worker", "pick": {"model": "ds", "url": "https://x.example/v1", "key_env": "X_KEY", "effort": "high", "name": "DeepSeek", "via": "X"}})).unwrap();
        s.change(&json!({"add": {"name": "Bug fixer", "does": "Repairs what the tests found."}})).unwrap();
        assert!(s.auto() && s.most() == 5);
        assert_eq!(of(&s, true)[1..], [t("worker", "ds", "high", false), t("reviewer", "off", "", true), t("bug-fixer", "same", "", true)]);
        assert_eq!(of(&s, false)[1], t("worker", "same", "", true));
        let v = s.view();
        assert_eq!((&v["claude"][1]["via"], &v["claude"][1]["best"], &v["claude"][3]["own"]), (&json!("X"), &json!({"model": "same", "effort": "low"}), &json!(true)));
        // when a role runs: for every lead; the reader and the worker have no such choice
        let when = |s: &Settings, c: bool| s.roles(c).iter().map(|r| r.when).collect::<Vec<_>>();
        assert_eq!(when(&s, true), [None, None, Some(When::Helps), Some(When::Helps)]);
        s.change(&json!({"role": "reviewer", "when": "end"})).unwrap();
        s.change(&json!({"role": "bug-fixer", "when": "asked"})).unwrap();
        s.change(&json!({"add": {"name": "Tester", "does": "Runs it", "when": "end"}})).unwrap();
        assert_eq!((when(&s, true), when(&s, false)), (vec![None, None, Some(When::End), Some(When::Asked), Some(When::End)], vec![None, None, Some(When::End), Some(When::Asked), Some(When::End)]));
        assert_eq!((&s.view()["other"][2]["when"], &s.view()["claude"][3]["when"], &s.view()["claude"][1]["when"]), (&json!("end"), &json!("asked"), &Value::Null));
        s.change(&json!({"role": "reviewer", "when": "helps"})).unwrap();
        s.change(&json!({"remove": "tester"})).unwrap();
        assert_eq!(s.0["when"], json!({"bug-fixer": "asked"}), "what is as it was from the start is not kept, nor what belongs to a role that is gone");
        // back to what is suggested; a role of one's own goes with its picks
        s.change(&json!({"lead": "claude", "role": "worker", "pick": null})).unwrap();
        s.change(&json!({"lead": "other", "role": "bug-fixer", "pick": {"model": "off"}})).unwrap();
        s.change(&json!({"remove": "bug-fixer"})).unwrap();
        assert!(of(&s, true)[1].3 && s.roles(false).len() == 3 && s.0["other"]["bug-fixer"].is_null());
        // what cannot be is said, and changes nothing
        let was = s.clone();
        for bad in [json!({}), json!({"most": 0}), json!({"most": 9}), json!({"most": "x"}), json!({"role": "worker", "pick": {"model": "off"}}), json!({"lead": "claude", "role": "nobody", "pick": null}), json!({"lead": "claude", "role": "worker", "pick": {"model": ""}}),
            json!({"role": "worker", "when": "end"}), json!({"role": "reader", "when": "helps"}), json!({"role": "nobody", "when": "end"}), json!({"role": "reviewer", "when": "now"}), json!({"role": "reviewer", "when": 3}), json!({"add": {"name": "X", "does": "x", "when": "now"}}),
            json!({"add": {"name": "", "does": "x"}}), json!({"add": {"name": "X", "does": ""}}), json!({"add": {"name": "Worker", "does": "x"}}), json!({"add": {"name": "Explorer", "does": "x"}}), json!({"remove": "worker"})] {
            assert!(s.change(&bad).is_err() && s == was, "{bad}");
        }
        assert!(set(&json!({"auto": true})).is_err(), "a test has no file of its own");
    }

    #[test]
    fn a_team_is_made_for_its_lead() {
        // Claude leads: its own subagents, no tool of tazuna's but the plan
        let (t, missing) = Team::new(&Settings(json!({})), &lead(false), true, |m, r| if m == "claude-haiku-5-5" && r.is_none() { Ok((None, vec!["low".into(), "medium".into()])) } else { Err("can't run now") });
        assert!(missing.is_empty() && !t.runs_some() && t.tools(true).len() == 1);
        let a = t.agents();
        assert_eq!((&a["explorer"]["model"], &a["explorer"]["effort"], &a["worker"]["model"], &a["worker"]["effort"]), (&json!("claude-haiku-5-5"), &json!("medium"), &json!("claude-opus-5-6"), &json!("low")));
        assert!(a.len() == 2 && !a["explorer"]["tools"].as_array().unwrap().contains(&json!("Edit")) && a["worker"]["tools"].as_array().unwrap().contains(&json!("Edit")));
        let b = t.brief("a game", 4);
        assert!(b.starts_with("a game\n\n---\n") && b.contains("subagent_type worker") && b.contains("At most 3 at once") && !b.contains("helper tool") && !b.contains('·'), "{b}");
        assert!(t.brief("", 1).starts_with("Build what is still open in TODO.md (1 item):") && t.brief("", 0).starts_with("Build what we agreed on"));
        // another worker under Claude: that one is tazuna's to run
        let s = Settings(json!({"claude": {"worker": {"model": "ds", "url": "u", "key_env": "K", "name": "DeepSeek", "effort": "max"}}}));
        let (t, _) = Team::new(&s, &lead(false), true, |_, r| Ok((r.map(|r| (r.0.clone(), r.1.clone(), "0,0,0".into())), vec!["high".into(), "low".into()])));
        assert!(t.runs_some() && t.agents().len() == 1 && t.tools(false)[1]["inputSchema"]["properties"]["role"]["enum"] == json!(["worker"]) && t.tools(false)[0]["_meta"].is_null() && t.tools(true)[1]["_meta"]["anthropic/alwaysLoad"] == true);
        // (a level it no longer has: its first)
        assert_eq!((t.hands[1].who.effort.as_str(), t.hands[1].who.route.as_ref().unwrap().2.as_str()), ("high", "0,0,0"));
        assert!(t.rule().contains("the helper tool, role worker") && t.rule().contains("SendMessage with its agent id, or the helper tool"));
        // another lead: all of them tazuna's; one that cannot run is left out and said
        let s = Settings(json!({"other": {"reader": {"model": "gone", "name": "Gone 1"}}}));
        let (t, missing) = Team::new(&s, &lead(true), false, none);
        assert_eq!((t.hands.len(), missing, t.hands[0].who.effort.as_str(), t.agents().len()), (1, vec!["Reader: Gone 1 can't run now".to_string()], "xhigh", 0));
        // the lead's own model at a level it does not have: the lead's; a provider that may not see the code is said as such
        let s = Settings(json!({"other": {"reader": {"model": "ds", "url": "u", "name": "DS"}, "worker": {"model": "same", "effort": "low"}}}));
        let (t, missing) = Team::new(&s, &lead(true), false, |m, _| if m == "ds" { Err("may not see your code") } else { Ok((None, vec!["high".into(), "xhigh".into()])) });
        assert_eq!((t.hands.len(), t.hands[0].who.effort.as_str(), missing), (1, "xhigh", vec!["Reader: DS may not see your code".to_string()]));
        // when each runs stands in the lead's words and, for Claude's own, in what it reads of them; only who is there is named
        let mut s = Settings(json!({}));
        for c in [json!({"lead": "claude", "role": "reviewer", "pick": {"model": "same"}}), json!({"add": {"name": "Tester", "does": "Runs the program", "when": "end"}}), json!({"add": {"name": "Writer", "does": "Writes the texts.", "when": "asked"}})] { s.change(&c).unwrap() }
        let of = |s: &Settings| Team::new(s, &lead(false), true, |_, _| Ok((None, vec![]))).0;
        let b = of(&s).brief("x", 0);
        assert!(b.contains("fresh eyes. Use it where that helps. Call it with") && b.contains("Runs the program. Always runs once at the end") && b.contains("Writes the texts. Only when the user asks for it. Call") && b.contains("always call the tester once") && b.contains("ask the reader"), "{b}");
        assert!(of(&s).agents()["writer"]["description"] == "Writes the texts. Only when the user asks for it." && of(&s).agents()["tester"]["prompt"].as_str().unwrap().contains("Your job: Runs the program. Do what"));
        s.change(&json!({"role": "reviewer", "when": "end"})).unwrap();
        assert!(of(&s).brief("x", 0).contains("one after the other, whatever the size of the job, and repair what they find: reviewer, tester. Give each"));
        for (role, c) in [("tester", json!({"lead": "claude", "role": "tester", "pick": {"model": "off"}})), ("reviewer", json!({"role": "reviewer", "when": "helps"})), ("reader", json!({"lead": "claude", "role": "reader", "pick": {"model": "off"}}))] { s.change(&c).unwrap_or_else(|e| panic!("{role}: {e}")) }
        let b = of(&s).brief("x", 0);
        assert!(!b.contains("always call") && !b.contains("tester") && !b.contains("the reader") && b.ends_with("and repair what is left."), "{b}");
        // nobody: the plan alone
        let s = Settings(json!({"other": {"reader": {"model": "off"}, "worker": {"model": "off"}}}));
        let (t, _) = Team::new(&s, &lead(true), false, none);
        assert!(t.hands.is_empty() && t.tools(true).len() == 1 && !t.brief("x", 0).contains("helper") && t.brief("x", 0).contains("plan tool"));
    }

    #[test]
    fn a_typed_model_is_the_one_it_names() {
        let c = |model: &str, label: &str, url: Option<&str>, state: crate::models::State| crate::models::Choice { model: model.into(), label: label.into(), route: url.map(|u| (u.to_string(), "K".into(), "1,0,2".into())),
            place: String::new(), efforts: vec!["low".into(), "high".into()], price: String::new(), note: String::new(), stale: false, state, bench: String::new(), aa: String::new(), pins: vec![] };
        use crate::models::State::*;
        let all = [c("claude-opus-5-6", "Opus 5.6", None, Ready), c("claude-opus-5-5", "Opus 5.5", None, Ready), c("deepseek-v4.1", "DeepSeek V4.1", Some("https://openrouter.ai/api/v1"), Ready), c("deepseek-v4.1-flash", "DeepSeek V4.1 Flash", Some("https://openrouter.ai/api/v1"), Unchecked)];
        let of = |w: &str| found(&w.split(' ').collect::<Vec<_>>(), &all).map(|(c, e)| (c.model.clone(), e));
        let ok = |m: &str, e: &str| Ok((m.to_string(), e.to_string()));
        assert_eq!([of("opus 5.6"), of("Opus 5.5 high"), of("deepseek flash low"), of("deepseek-v4.1"), of("deepseek v4.1")], [ok("claude-opus-5-6", ""), ok("claude-opus-5-5", "high"), ok("deepseek-v4.1-flash", "low"), ok("deepseek-v4.1", ""), ok("deepseek-v4.1", "")]);
        assert!(of("opus").unwrap_err().contains("Opus 5.6 through") && of("gpt").unwrap_err().contains("No model of yours") && of("opus 5.6 max").is_err());
        // the command's own words; a test saves nothing, so each that would save says so
        assert_eq!(command("", true, &all), Ok(None));
        for good in ["auto", "one", "most 4", "add Tester: runs the tests", "remove tester", "worker off", "worker same low", "reviewer when end", "other tester when asked", "other worker opus 5.6 low", "reader suggested"] { assert_eq!(command(good, true, &all).unwrap_err(), "no home folder", "{good}"); }
        for bad in ["most x", "add Tester", "worker", "worker nothing-like-it", "reviewer when", "reviewer when it helps"] { assert_ne!(command(bad, true, &all).unwrap_err(), "no home folder", "{bad}"); }
        let p = panel(Err("No".into()));
        assert!(p[0].0 == "No" && p.iter().any(|l| l.0.contains("worker     the lead's own model at low  (suggested)")) && p.iter().any(|l| l.0.contains("reader     Haiku 5.5 through Claude at medium  (suggested)")), "{p:?}");
    }

    #[test]
    fn a_call_that_cannot_begin_says_why() {
        let (crew, team) = (Arc::new(Crew::default()), Team::new(&Settings(json!({})), &lead(true), false, none).0);
        let ask = |i: Value| begin(&crew, From { team: team.clone(), step: None, mode: "auto".into(), allowed: Default::default(), settings: Box::new(|_| {}) }, "c1", &i, |_| {}).unwrap_err();
        assert!(ask(json!({"role": "worker", "description": "x"})).contains("needs a prompt"));
        assert!(ask(json!({"role": "cook", "prompt": "x"})).contains("There is no helper “cook” here: reader, worker"));
        assert!(ask(json!({"to": "helper-9", "prompt": "x"})).contains("There is no helper “helper-9” to go on"));
        // (without a role it is the worker's; with that one off, one of the others has to be named)
        let mut s = Settings(json!({}));
        for (role, model) in [("worker", "off"), ("reviewer", "same")] { s.change(&json!({"lead": "other", "role": role, "pick": {"model": model}})).unwrap() }
        let team = Team::new(&s, &lead(true), false, none).0;
        let two = begin(&crew, From { team, step: None, mode: "auto".into(), allowed: Default::default(), settings: Box::new(|_| {}) }, "c1", &json!({"prompt": "x"}), |_| {});
        assert_eq!(two.unwrap_err(), "Which helper: reader, reviewer");
        let (tx, rx) = channel();
        held(&crew.at_work).insert("helper-1".into(), tx);
        assert!(ask(json!({"to": "helper-1", "prompt": "x"})).contains("still at work"));
        assert!(crew.working() && crew.tell("helper-1", Word::Stop) && !crew.tell("helper-2", Word::Stop) && matches!(rx.try_recv(), Ok(Word::Stop)));
    }

    #[test]
    fn no_more_than_the_limit_work_at_once() {
        let crew = Crew::default();
        let (tx, rx) = channel();
        let mut from = From { team: Team { hands: vec![], most: 1 }, step: None, mode: "bypassPermissions".into(), allowed: Default::default(), settings: Box::new(|_| {}) };
        let first = Slot::take(&crew, &mut from, &rx).unwrap();
        // what the user changes while it waits holds for it: it started in full after they had gone back to asking
        for w in [Word::Mode("default".into()), Word::Allowed("read".into()), Word::GoOn, Word::Stop] { tx.send(w).unwrap() }
        assert!(matches!(Slot::take(&crew, &mut from, &rx), Err(false)), "stopped while it waited");
        assert!(from.mode == "default" && from.allowed.contains("read"));
        tx.send(Word::End).unwrap();
        assert!(matches!(Slot::take(&crew, &mut from, &rx), Err(true)), "its lead is gone");
        drop(first);
        assert!(Slot::take(&crew, &mut from, &rx).is_ok() && *held(&crew.slots) == 0);
    }

    #[test]
    fn numbers_go_on_and_what_each_spends_has_a_file() {
        let crew = Crew::default();
        assert!(!crew.has_worked());
        for id in ["helper-4", "helper-2", "a81", "helper-x"] { crew.after(id) }
        assert_eq!(crew.n.load(std::sync::atomic::Ordering::SeqCst), 4);
        assert!(crew.has_worked());
        let (a, b) = (crew.spends("lead").unwrap(), crew.spends("helper").unwrap());
        assert!(a != b && a.parent() == b.parent() && a.parent().unwrap().is_dir());
        let dir = a.parent().unwrap().to_path_buf();
        drop(crew);
        assert!(!dir.exists());
    }

    #[test]
    fn a_role_is_added_with_either_lead_named() {
        // (a test has no settings to save to: how far it came says what it understood)
        for t in ["add tester: runs the tests", "claude add tester: runs the tests"] { assert!(!command(t, true, &[]).is_err_and(|e| e.contains("NAME")), "{t}") }
        assert!(command("claude add tester", true, &[]).unwrap_err().contains("add NAME: what it does"));
    }

    #[test]
    fn a_step_is_said_in_words() {
        assert_eq!(doing("Read", &json!({"file_path": "src/a.ts"})), "Reading src/a.ts");
        assert_eq!(doing("mcp__lean__bash", &json!({"command": "npm test\nrm x"})), "Running npm test");
        assert_eq!(doing("edit", &json!({"path": "b.rs"})), "Editing b.rs");
        assert_eq!(doing("Skill", &json!({})), "Skill");
    }
}
