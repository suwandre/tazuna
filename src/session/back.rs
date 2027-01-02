//! A session put together again from its view (`Session::view`), for the terminal that shows another computer's
//! conversation (far/term.rs): the screen draws from a session, and only the view comes over. A view leaves little out:
//! an edit's line numbers, the end of a very long output, the reason a run failed on (its words are there).

use super::*;

/// How a session's blocks stand to the lines they came from.
#[derive(Default)]
pub struct Came {
    /// so many of them are the conversation's; behind them stands what this computer says beside it, then what the
    /// terminal itself said since
    theirs: usize,
    beside: usize,
}

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_string()
}

fn usage_of(v: &Value) -> Usage {
    let n = |k: &str| v[k].as_u64().unwrap_or(0);
    Usage { input: n("input"), cache_write: n("cache_write"), cache_read: n("cache_read"), output: n("output") }
}

fn price(v: &Value) -> Option<(f64, f64, f64)> {
    let p = v.as_array().filter(|p| p.len() == 3)?;
    Some((p[0].as_f64()?, p[1].as_f64()?, p[2].as_f64()?))
}

impl Basis {
    fn from_name(n: &Value) -> Self {
        [Self::Balance, Self::AtLeast, Self::RestNext].into_iter().find(|b| n.as_str().is_some() && b.name() == n.as_str()).unwrap_or_default()
    }
}

/// `files_view`'s, back.
fn files_of(v: &Value) -> Option<Vec<FileChange>> {
    Some(v.as_array()?.iter().map(|f| { let (n, bits) = (|i: usize| f[i].as_u64().unwrap_or(0), f[3].as_u64().unwrap_or(0)); FileChange { path: f[0].as_str().unwrap_or_default().into(), added: n(1), removed: n(2), rewritten: bits & 1 > 0, uncounted: bits & 2 > 0, clean: bits & 4 > 0 } }).collect())
}

impl LostWhy {
    fn from_key(k: &Value) -> Option<Self> {
        [Self::Pause, Self::Model, Self::Provider, Self::Gone].into_iter().find(|w| k == w.key())
    }
}

impl Need {
    fn from_name(n: &Value) -> Option<Self> {
        [Self::Key, Self::SignIn, Self::Claude, Self::Balance].into_iter().find(|x| n == x.name())
    }
}

impl Activity {
    fn from_name(n: &str) -> Self {
        [Self::Starting, Self::Waiting, Self::Thinking, Self::Writing, Self::Tool, Self::Verifying, Self::Done].into_iter().find(|a| format!("{a:?}") == n).unwrap_or(Self::Ready)
    }
}

impl Session {
    /// A `view` line as the window takes it (its blocks from `from` on, its calls from `calls_from` on), and `beside`: what
    /// this computer has to say behind them. `now_ms`: the terminal's clock.
    pub fn take_view(&mut self, v: &Value, beside: &[Value], came: &mut Came, now_ms: f64) {
        // (its times are on the wall clock; this one's own stops while the computer sleeps)
        let epoch = wall_ms() - now_ms;
        if (epoch - self.epoch_ms).abs() > 1000.0 {
            self.epoch_ms = epoch;
        }
        self.now_ms = now_ms;
        // (known first: the files a message changed are named from this folder)
        self.cwd = text(v, "cwd");
        let thought = |bs: &Blocks| bs.last().and_then(|b| if let Block::Thinking { tokens, live: true, .. } = b { Some(*tokens) } else { None });
        // (what the terminal itself said stays at the end)
        let mine = self.blocks.split_off(came.theirs + came.beside);
        self.blocks.truncate(came.theirs);
        let before = thought(&self.blocks);
        let mut started: std::collections::HashMap<String, f64> = Default::default();
        let from = v["from"].as_u64().unwrap_or(0) as usize;
        let list = v["blocks"].as_array().map_or(&[][..], |a| a);
        if from <= came.theirs {
            // (a step that runs on keeps its clock)
            started = self.blocks[from..].iter().filter_map(|b| if let Block::Tool(t) = b { Some((t.id.clone(), t.started_ms)) } else { None }).collect();
            self.blocks.truncate(from);
            self.queued.clear();
        } else {
            self.queued.truncate(from - came.theirs);
        }
        self.unmark(|i| i >= from);
        if from == 0 {
            (self.check_at, self.plans) = (None, vec![]);
        }
        let had = self.blocks.len();
        for b in list {
            if b["queued"] == true {
                self.queued.push_back(text(b, "text"));
            } else {
                let b = self.block_of(b, &started, now_ms);
                self.blocks.push(b);
            }
        }
        self.retry = self.blocks.len().checked_sub(1).filter(|&i| matches!(&self.blocks[i], Block::Retry(r) if r.next_ms.is_some()));
        // (a count that grew is counted up to on the screen)
        if let Some(n) = thought(&self.blocks).filter(|n| before != Some(*n)) {
            self.think_from = (before.filter(|b| *b < n).unwrap_or(0), now_ms);
        }
        self.new_blocks += self.blocks.len().saturating_sub(had);
        came.theirs = self.blocks.len();
        self.take_top(v, now_ms);
        self.take_calls(v);
        self.take_live(&v["live"], v["quiet_since"].as_u64());
        for b in beside {
            let b = self.block_of(b, &started, now_ms);
            self.blocks.push(b);
        }
        came.beside = beside.len();
        mine.into_iter().for_each(|b| self.blocks.push(b));
    }

    /// What the terminal said by itself goes: a message was sent since.
    pub fn drop_mine(&mut self, came: &Came) {
        self.blocks.truncate(came.theirs + came.beside);
    }

    fn block_of(&mut self, b: &Value, started: &std::collections::HashMap<String, f64>, now_ms: f64) -> Block {
        let at = self.blocks.len();
        match b["kind"].as_str() {
            Some("prompt") => {
                self.last_prompt = text(b, "text");
                Block::Prompt(text(b, "text"))
            }
            Some("text") => {
                // (the answer to the pass note stood apart: `check_split` finds it again)
                let t = match b["check"].as_str() {
                    Some(c) => {
                        self.check_at = Some(at);
                        format!("{c}\n\n{}", text(b, "text"))
                    }
                    None => text(b, "text"),
                };
                Block::Text { text: t, live: b["live"] == true }
            }
            Some("thinking") => Block::Thinking { tokens: b["tokens"].as_u64().unwrap_or(0), live: b["live"] == true, exact: b["exact"] == true, text: text(b, "text") },
            Some("tool") => Block::Tool(self.tool_of(b, started, now_ms)),
            Some("done") => self.done_of(b),
            Some("verify") => {
                let w = &b["whole"];
                let files = files_of(&w["changed"]).unwrap_or_else(|| self.files_since(self.asked_from()));
                let whole = w.is_object().then(|| Whole { files, fixes: w["fixes"].as_u64().unwrap_or(0), cost: w["cost"].as_f64(), estimate: w["estimate"] == true, basis: Basis::from_name(&w["basis"]),
                    plan: w["plan"] == true, secs: w["secs"].as_f64().unwrap_or(0.0) });
                Block::Verify(Verify { cmd: text(b, "cmd"), no_tests: b["no_tests"] == true, timed_out: b["timed_out"] == true, cannot_run: b["cannot_run"] == true, stopped: b["stopped"] == true,
                    round: b["round"].as_u64().unwrap_or(0), ok: b["ok"].as_bool(), secs: b["secs"].as_f64().unwrap_or(0.0), output: text(b, "output"), whole })
            }
            Some("earlier") => {
                let r = crate::recap::Recap::of(b);
                r.chats.iter().for_each(|c| crate::chats::know(&c.handle, &c.title));
                Block::Earlier(r)
            }
            _ => self.notice_of(b, now_ms),
        }
    }

    fn tool_of(&mut self, b: &Value, started: &std::collections::HashMap<String, f64>, now_ms: f64) -> Tool {
        let (id, running) = (text(b, "id"), b["running"] == true);
        // (its card: here for the terminal's own commands on it, which draws none)
        if b["made"].is_object() {
            self.made.retain(|m| m.0 != id);
            self.made.push((id.clone(), b["made"].clone()));
        }
        let mut result = b["result"].as_str().map(String::from);
        // (the words for the model are left out of a view, and the screen knows a refused call by them)
        if b["declined"] == true && result.is_none() {
            result = Some("The user declined this.".into());
        }
        // (a long one's beginning came, how many lines it has, and its last: how a command ended is there)
        let lines = b["lines"].as_u64().map(|n| n as usize);
        if let (Some(r), Some(n)) = (&mut result, lines) {
            *r = match n.saturating_sub(r.lines().count()) {
                // (all that is missing is the end of the line it was cut in)
                0 => format!("{r}\n[… the rest is on the computer it ran on]"),
                1 => format!("{r}\n{}", text(b, "tail")),
                more => format!("{r}\n[… {} more {} on the computer it ran on]\n{}", more - 1, if more == 2 { "line" } else { "lines" }, text(b, "tail")),
            };
        }
        let secs = b["secs"].as_f64().unwrap_or(0.0);
        // (an older core does not say since when one runs: from when it was seen here first)
        let since = b["since"].as_f64().map(|t| (t - self.epoch_ms).min(now_ms));
        let start = since.or_else(|| started.get(&id).copied()).unwrap_or(now_ms - secs * 1000.0);
        let tests = b["tests"].as_array().and_then(|t| Some((t.first()?.as_u64()?, t.get(1)?.as_u64()?)));
        let mut t = Tool { id, name: text(b, "name"), input: b["input"].clone(), result, error: b["error"] == true || b["declined"] == true, started_ms: start,
            done_ms: (!running).then_some(start + secs * 1000.0), sub: b["sub"].as_object().map(|s| (s["calls"].as_u64().unwrap_or(0) as usize, text(&b["sub"], "last"))), at: serde_json::from_value(b["at"].clone()).ok(), tests, word: None, lines };
        if b["stopped"] == true && !t.stopped() && let Some(r) = &mut t.result {
            *r += "\n[stopped by the user]";
        }
        // (what says how it went is the tests' count, or the command's own last word)
        if tests.is_some_and(|x| x.1 > 0) && t.result.as_deref().and_then(exit_line).is_none() {
            t.error = false;
        }
        if t.is_command() && !t.error && let Some(r) = &t.result {
            t.word = ran::last_word(crate::ui::tool_arg(&t, "command"), r);
        }
        if t.name == "TodoWrite" {
            self.todos = t.input["todos"].as_array().into_iter().flatten().map(|x| (text(x, "status"), text(x, "content"))).collect();
        }
        if !running {
            self.finished_tools += 1;
        }
        t
    }

    fn done_of(&mut self, b: &Value) -> Block {
        let bill = b["model"].is_string().then(|| Bill { model: text(b, "model"), plan: b["plan"] == true, provider: b["provider"].as_str().map(String::from), price_m: price(&b["price_m"]),
            providers: b["providers"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)).collect() });
        if let Some(p) = bill.as_ref().and_then(|b| b.plan_name().map(|n| (n.to_string(), b.unpriced_plan()))).filter(|p| !self.plans.contains(p)) {
            self.plans.push(p);
        }
        Block::Done(Summary { ok: b["ok"] == true, secs: b["secs"].as_f64().unwrap_or(0.0), turns: b["turns"].as_u64().unwrap_or(0), cost: b["cost"].as_f64().unwrap_or(0.0), usage: usage_of(&b["usage"]),
            stopped: b["stopped"] == true, routed_chat: b["routed_chat"] == true, run_cost: b["run_cost"].as_f64(), run_usage: usage_of(&b["run_usage"]), bill, estimate: b["estimate"] == true,
            basis: Basis::from_name(&b["basis"]), uncounted: b["uncounted"].as_u64().unwrap_or(0) as u32, sub_calls: b["sub_calls"].as_u64().unwrap_or(0) as usize, changes: files_of(&b["changed"]).unwrap_or_else(|| self.run_changes()),
            tests: ran::at_the_end(&self.blocks, &self.cwd), compaction: b["compaction"] == true, ended_at: b["ended_at"].as_f64(), cut: false, need: Need::from_name(&b["need"]), settling: None,
            heard: b["heard"].as_array().into_iter().flatten().filter_map(|h| Some((h[0].as_str()?.to_string(), h[1].as_f64()?, h[2].as_str().unwrap_or("hear").to_string()))).collect(), made: b["made"] == true,
            helped: b["helped"].as_array().into_iter().flatten().filter_map(|h| Some((h[0].as_str()?.to_string(), h[1].as_f64()?, h[2] == true))).collect() })
    }

    /// A notice; a call that is tried again says so in one sentence, and the screen counts to its next try.
    fn notice_of(&mut self, b: &Value, now_ms: f64) -> Block {
        let (t, error) = (text(b, "text"), b["error"] == true);
        if b["rejected"] == true {
            self.rejected.push(self.blocks.len());
        }
        let Some(tries) = b["tries"].as_u64() else { return Block::Notice { text: t, error, ended: b["ended"] == true } };
        let (why, rest) = t.split_once(&format!(": {tries} tr")).unwrap_or((&t, ""));
        let raw = rest.split_once('(').map_or("", |r| r.1).strip_suffix(')').unwrap_or_default();
        let next_ms = b["retry_at"].as_f64().map(|t| t - self.epoch_ms);
        Block::Retry(Retry { why: why.into(), raw: raw.into(), tries: tries as u32, of: b["of"].as_u64().map(|n| n as u32), since_ms: now_ms, next_ms, gave_up: error })
    }

    fn take_top(&mut self, v: &Value, now_ms: f64) {
        let pair = |v: &Value| v.as_array().and_then(|a| Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?)));
        (self.model, self.effort, self.cwd, self.profile) = (text(v, "model"), text(v, "effort"), text(v, "cwd"), text(v, "profile"));
        if let Some(m) = v["mode"].as_str() {
            self.mode = m.into();
        }
        self.activity = Activity::from_name(v["activity"].as_str().unwrap_or_default());
        (self.usage, self.turns, self.context) = (usage_of(&v["usage"]), v["turns"].as_u64().unwrap_or(0), v["context"].as_u64().unwrap_or(0));
        (self.context_window, self.context_window_full) = (v["context_window"].as_u64(), v["context_window_full"].as_u64());
        (self.limits, self.limits_at, self.limits_reset, self.balance) = (pair(&v["limits"]), v["limits_at"].as_u64(), v["limits_reset"].as_u64(), v["balance"].as_f64());
        self.waiting_note = v["waiting"].as_str().map(String::from);
        self.stopping = v["stopping"] == true;
        self.plan = v["plan"].as_array().into_iter().flatten().map(|p| Step { text: text(p, "text"), secs: p["secs"].as_f64(), since: None,
            status: ["doing", "done", "dropped"].into_iter().find(|s| p["status"] == *s).unwrap_or("todo") }).collect();
        self.worktree = v["worktree_isolated"]["path"].as_str().map(String::from);
        self.add_dirs = v["add_dirs"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(String::from)).collect();
        self.compacting = (v["compacting"] == true).then(|| v["compacting_since"].as_f64().map_or(now_ms, |t| t - self.epoch_ms));
        let (ttl, until) = (v["cache"]["ttl_ms"].as_f64(), v["cache"]["warm_until"].as_f64());
        (self.cache_ttl_ms, self.last_call_ms, self.cold_since) = (ttl, until.zip(ttl).map(|(u, t)| u - self.epoch_ms - t), None);
        // what its runs came to: the last one's bill says who is paid now, unless the model changed since
        let runs: Vec<&Summary> = self.blocks.iter().filter_map(|b| if let Block::Done(d) = b { Some(d) } else { None }).collect();
        let last = runs.last().and_then(|d| d.bill.as_ref()).filter(|b| b.model == self.model);
        let own = last.is_some_and(|b| b.provider.is_some() || !b.plan) && !self.model.starts_with("claude-") || last.is_some_and(|b| b.provider.is_some());
        let (provider, price_m, plan_route) = (last.filter(|_| own).and_then(|b| b.provider.clone()), last.filter(|_| own).and_then(|b| b.price_m), last.is_some_and(|b| b.plan && b.provider.is_some()));
        let claude_billed = last.is_some_and(|b| !b.plan) && self.model.starts_with("claude-") && !own;
        let split = |plan: bool| runs.iter().filter(|d| d.bill.as_ref().is_some_and(|b| b.plan) == plan).filter_map(|d| d.run_cost).sum::<f64>();
        let (paid, plan, busy) = (split(false), split(true), runs.iter().map(|d| d.secs * 1000.0).sum::<f64>());
        let (estimated, at_least) = (runs.iter().any(|d| d.estimate), Basis::of_sum(runs.iter().copied()) == Basis::AtLeast);
        // the total as its computer has it; what the run in progress used so far is what came since the last one ended
        let at_result = runs.last().map(|d| d.usage).filter(|u| u.input <= self.usage.input && u.cache_write <= self.usage.cache_write && u.cache_read <= self.usage.cache_read && u.output <= self.usage.output);
        let ended = !runs.is_empty();
        (self.results, self.sitting) = (runs.len(), runs.len());
        (self.provider, self.price_m, self.plan_route, self.claude_billed) = (provider, price_m, plan_route, claude_billed);
        (self.paid_base, self.plan_base, self.busy_ms, self.estimated, self.at_least) = (paid, plan, busy, estimated, at_least);
        self.usage_at_result = at_result.unwrap_or(if ended { self.usage } else { Usage::default() });
        // (the own loop's cache: from when on it has probably expired)
        self.last_step = v["own_cache"]["cold_from"].as_f64().map(|from| LastStep { at: Some(from - OWN_CACHE_MS), model: self.model.clone(), provider: self.provider.clone(), sent: self.context, hit: true });
        (self.told_cost, self.exact_cost) = (v["cost"].as_f64(), v["cost"].as_f64().filter(|_| ended));
        // the question in front, by the step it is about
        let asks = &v["asking"];
        self.asked.clear();
        if let Some(tool) = asks["tool"].as_str() {
            let step = self.blocks.iter().rev().find_map(|b| match b { Block::Tool(t) if t.open() && own_name(&t.name) == own_name(tool) => Some((t.name.clone(), t.input.clone())), _ => None });
            self.asked.push_back(step.unwrap_or_else(|| (tool.into(), Value::Null)));
        }
        let works = !matches!(self.activity, Activity::Ready | Activity::Done);
        if !works {
            self.run_since = None;
        } else if let Some(t) = v["works_since"].as_f64() {
            (self.run_since, self.asked_ms) = (Some((t - self.epoch_ms).min(now_ms)), 0.0);
        } else {
            self.run_since.get_or_insert(now_ms);
        }
        // (the wait for the user's answer is no work of the agent's)
        match (self.asked.is_empty(), self.asking_since) {
            (false, None) => self.asking_since = Some(now_ms),
            (true, Some(_)) => self.answered(now_ms),
            _ => {}
        }
    }

    fn take_calls(&mut self, v: &Value) {
        let from = (v["calls_from"].as_u64().unwrap_or(0) as usize).min(self.turn_usage.len());
        self.turn_usage.truncate(from);
        self.call_blocks.truncate(from);
        self.call_bill.truncate(from);
        self.calls.truncate(self.call_bill.iter().rev().find_map(|b| b.timing).map_or(0, |i| i + 1));
        for c in v["calls"].as_array().into_iter().flatten() {
            let out = c["out"].as_u64().unwrap_or(0);
            self.turn_usage.push(Usage { input: c["fresh"].as_u64().unwrap_or(0), cache_write: 0, cache_read: c["cached"].as_u64().unwrap_or(0), output: out });
            self.call_blocks.push(c["block"].as_u64().unwrap_or(0) as usize);
            let timing = c["total_ms"].as_f64().map(|total_ms| {
                let gen_ms = c["tps"].as_f64().filter(|t| *t > 0.0).map_or(0.0, |t| out as f64 / t * 1000.0);
                self.calls.push(CallTime { ttft_ms: c["first_ms"].as_f64(), gen_ms, out, total_ms });
                self.calls.len() - 1
            });
            let role = match c["role"].as_str() { Some("Compaction") => Some("Compaction"), _ => None };
            self.call_bill.push(CallBill { timing, plan: c["plan"] == true, model: text(c, "model"), price: None, provider: c["provider"].as_str().map(String::from), cost: c["cost"].as_f64(), unreported: c["cost"].is_null(), uncounted: 0, role, chat: false,
                idle_ms: c["lost"]["idle_ms"].as_f64(), lost: LostWhy::from_key(&c["lost"]["why"]).map(|why| Lost { why, idle_ms: c["lost"]["idle_ms"].as_f64(), all: c["cached"].as_u64().unwrap_or(0) == 0 }) });
        }
        self.billed = self.call_bill.len();
    }

    /// The call in flight, and since when nothing came.
    fn take_live(&mut self, live: &Value, quiet: Option<u64>) {
        let at = |v: &Value| v.as_f64().map(|t| t - self.epoch_ms);
        let (started, first) = (at(&live["started"]), at(&live["first"]));
        (self.call_start, self.first_token, self.call_est) = (started, first, live["out"].as_f64().unwrap_or(0.0));
        (self.call_deltas, self.call_row) = (live["deltas"].as_u64().unwrap_or(0) as u32, live["row"].as_u64().unwrap_or(0) as usize);
        let cached = live["cached"].as_u64().unwrap_or(0);
        self.call_in = live["in"].as_u64().map(|n| Usage { input: n.saturating_sub(cached), cache_read: cached, ..Usage::default() });
        self.heard_wall = quiet.map_or_else(wall_ms, |q| q as f64);
        self.heard_ms = self.heard_wall - self.epoch_ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The recording's lines, each as it was applied: (ms, event).
    fn events(path: &std::path::Path) -> Vec<(f64, Value)> {
        crate::rec::read(path).unwrap().lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| Some((v["t"].as_f64()?, v["e"].clone()))).collect()
    }

    /// One session as it is, and the same one from the lines a window gets of it, after every `every`th event.
    fn both(events: &[(f64, Value)], every: usize, mut look: impl FnMut(&Session, &Session, f64)) {
        let (mut here, mut there, mut came, mut calls) = (Session::new("", "high"), Session::new("", ""), Came::default(), vec![]);
        for (i, (t, e)) in events.iter().enumerate() {
            here.apply(e, *t);
            if i % every == 0 || i + 1 == events.len() {
                let (from, mut v) = here.view_since(&mut calls);
                v["from"] = json!(from);
                there.take_view(&v, &[], &mut came, *t);
                look(&here, &there, *t);
            }
        }
    }

    /// What the two views do not agree on: but for the times, which go by each one's clock.
    fn apart(a: &Session, b: &Session) -> Vec<String> {
        let (a, b) = (a.view(), b.view());
        let mut out = vec![];
        for (k, x) in a.as_object().unwrap() {
            let y = &b[k];
            // (a subagent's own steps are asked for; a list's own length; what a call cost to the last digit)
            if matches!(k.as_str(), "subagents" | "cache" | "live" | "quiet_since" | "works_since" | "calls" | "compact" | "cost" | "compacting_since") {
                continue;
            }
            if k == "blocks" {
                let (x, y) = (x.as_array().unwrap(), y.as_array().unwrap());
                if x.len() != y.len() {
                    out.push(format!("{} blocks, {}", x.len(), y.len()));
                }
                for (i, (p, q)) in x.iter().zip(y).enumerate() {
                    for (k, v) in p.as_object().unwrap() {
                        let near = v.as_f64().zip(q[k].as_f64()).is_some_and(|(a, b)| (a - b).abs() < 1.5);
                        if q[k] != *v && !near && k != "word" && k != "since" {
                            out.push(format!("block {i} ({}) {k}: {v} {}", p["kind"], q[k]));
                        }
                    }
                }
            } else if x != y {
                out.push(format!("{k}: {x} {y}"));
            }
        }
        if (a["cost"].as_f64().unwrap() - b["cost"].as_f64().unwrap()).abs() > 1e-6 {
            out.push(format!("cost {} {}", a["cost"], b["cost"]));
        }
        out
    }

    #[test]
    fn a_view_gives_the_session_back() {
        let ev = events(std::path::Path::new("recordings/caddy-opus-medium.jsonl"));
        let mut n = 0;
        both(&ev, 7, |a, b, t| {
            n += 1;
            let d = apart(a, b);
            assert!(d.is_empty(), "at {t} ms: {d:#?}");
        });
        assert!(n > 20);
    }

    #[test]
    fn what_git_had_a_word_in_comes_back_file_by_file() {
        let f = |path: &str, added, removed, bits: u8| FileChange { path: path.into(), added, removed, rewritten: bits & 1 > 0, uncounted: bits & 2 > 0, clean: bits & 4 > 0 };
        let all: Vec<_> = (0..8).map(|b| f(&format!("src/{b}.rs"), 3 + u64::from(b), 1, b)).collect();
        assert_eq!(files_of(&files_view(&all).unwrap()).unwrap(), all);
        // (as the edits say it themselves: nothing more goes over the line)
        assert!(files_view(&[f("a.rs", 1, 1, 0), f("b.rs", 1, 1, 1)]).is_none() && files_view(&[]).is_none() && files_of(&Value::Null).is_none());
    }

    /// The same over recordings of one's own: SESSIONS=folder cargo test back:: -- --ignored --nocapture
    #[test]
    #[ignore]
    fn views_of_real_sessions() {
        let mut files: Vec<_> = std::fs::read_dir(std::env::var("SESSIONS").unwrap()).unwrap().flatten().map(|e| e.path()).collect();
        files.retain(|p| std::fs::metadata(p).is_ok_and(|m| (20_000..1_000_000).contains(&m.len())));
        files.sort_by(|a, b| b.cmp(a));
        let (mut kinds, mut seen) = (std::collections::BTreeMap::<String, (usize, String)>::new(), 0);
        for f in files.iter().take(std::env::var("N").ok().and_then(|n| n.parse().ok()).unwrap_or(200)) {
            let ev = events(f);
            both(&ev, 1 + ev.len() / 40, |a, b, _| {
                seen += 1;
                for d in apart(a, b) {
                    let what: String = d.split(": ").next().unwrap_or_default().chars().filter(|c| !c.is_ascii_digit()).collect();
                    let e = kinds.entry(what).or_insert((0, d.chars().take(300).collect()));
                    e.0 += 1;
                }
            });
        }
        // and what the screen shows of the two, at the end of each
        for f in files.iter().take(60) {
            let ev = events(f);
            let mut last = vec![];
            both(&ev, ev.len(), |a, b, t| last = [crate::ui::Design::Cockpit, crate::ui::Design::Zen].iter().flat_map(|d| {
                let mut v = crate::view(*d, true, 1.0);
                (v.clock_ms, v.expand_all) = (t, true);
                let text = |s: &Session, v: &crate::ui::View| crate::ui::transcript_lines(s, v, 110).iter().map(|l| l.spans.iter().map(|x| x.content.as_ref()).collect::<String>().trim_end().to_string()).collect::<Vec<_>>();
                let (x, y) = (text(a, &v), text(b, &v));
                x.iter().filter(|l| !y.contains(l)).map(|l| format!("- {l}")).chain(y.iter().filter(|l| !x.contains(l)).map(|l| format!("+ {l}"))).collect::<Vec<_>>()
            }).collect());
            for l in last {
                // (an opened result's own lines are cut on purpose)
                let what = if ["▎", "    "].iter().any(|x| l[1..].trim_start_matches(' ').starts_with(x) || l[1..].starts_with("     ")) { "a result" } else { "a row" };
                kinds.entry(format!("screen, {what} {}", &l[..1])).or_insert((0, l)).0 += 1;
            }
        }
        println!("{seen} views");
        kinds.iter().for_each(|(k, (n, first))| println!("{n:>6}  {k}{}", if std::env::var_os("SHOW").is_some() { format!("   e.g. {first}") } else { String::new() }));
    }
}
