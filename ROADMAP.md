# Roadmap

The north star for tazuna, the ideas we have tested or parked, and the order of work. Read this before proposing or
starting new work. A change of direction is fine, but it gets a line in the decision log below, with the reason.

## Goals

1. **Small footprint, clean UI/UX.** As little CPU, RAM and storage as possible without giving anything up, and a clean
   terminal UI.
2. **Token efficiency and output quality.** As few tokens (and dollars) as possible per task at the best output quality we
   can reach: "metric-maxxing", measured against the other harnesses (Claude Code, Codex, OMP, OMO, OMH, Hermes, pi, maki,
   dirge, opencode, kilocode, cline). Beat them, or at least match them.

**Method.** Start from the leanest setup, benchmark it, then add one thing at a time and keep it only if the numbers say
so (CHANGELOG.md records every measured change; tiers and noise thresholds are defined there).

**Constraint for Claude.** Use the official `claude` CLI on the user's subscription. No impersonation (no Claude Code
headers or user agent, no reuse of its OAuth token outside the CLI). Everything has to come from what the CLI exposes:
flags, system prompt, tools, MCP, settings, hooks. Other providers get tazuna's own agent loop later.

**Limits to keep in mind.** On Claude, the `claude` CLI underneath (~200 MB, ~1 s start) sets the floor for footprint;
tazuna's own part is small (2.4 MB binary, ~7 MB RAM, ~1% CPU). Real footprint wins come with tazuna's own loop.

## PC benchmark phases (2026-12-14, v0.4.9)

**Resume here: the Mac and Linux again on the versions of the Windows round (tazuna 0.9.0; decision log 2026-12-22).** The Windows round is done (2026-12-23), the Mac's and Linux's on 0.4.24 too (2026-12-19). Keep the release binaries fixed for a round. [Benchmark notebook and commands](bench/PC.md)
record the protocols, exclusions and raw data; the [generated report](docs/PC-BENCHMARKS.md) compares qualifying runs.
A screen is a first comparison, not full validation of every CLI. Do not pool results across machines or power modes.

| Phase | Status | Progress and remaining work |
|---|---|---|
| 0. Preparation | Done on Mac | Pinned v0.4.9, inventoried 22 harnesses, isolated profiles and local fixtures. Recheck versions before each round. |
| 1. Footprint | Done on Mac | Install, startup, idle CPU/RAM, wakeups, disk and cleanup. Validated input on six CLIs and idle on nine. Cold starts done 2026-12-16 (tazuna 44.5 ms to input cold, Claude Code 455.9; [cold launches](bench/PC.md#cold-launches-2026-12-16)). Network at launch, onboarding, composer visibility and exit done 2026-12-17 ([network](bench/PC.md#network-at-launch-onboarding-and-exit-2026-12-17)); no CLI left helpers after real work in the 0.4.9 round; outliers were first launches ([outliers](bench/PC.md#outliers-2026-12-17)). Phase 1 done on the Mac. |
| 2. Working efficiency | Screened on Mac | Local Chat Completions, Responses and Messages simulator; working resources, typing, rendering, 100 turns, storage, resume and concurrency, on 0.4.9. Open: more clients and repetitions where a cell ran three to five times; the report's panels are still the 0.4.9 round (next: ten minutes of work again on 0.4.19, then a full round). |
| 3. Advanced tests | Done on Mac | Physical footprint, energy pilot, large workloads, streaming cancellation, a short scripted session, external-command cancellation and ten-minute steady sessions with retention (2026-12-15). Found then: Escape did not stop a running shell command on either tazuna path (fixed in 0.4.10), and the own loop used 2.9× Claude Code's CPU over ten minutes (level since 0.4.12). Whole-Mac battery effect unresolved (below background variation). See the [notebook](bench/PC.md#remaining). |
| 4. Other machines | Linux and Windows rounds done | Linux VM round on 0.4.24 done 2026-12-19 ([results](bench/PC.md#0424-round-mac-and-linux-2026-12-18-to-12-19)); its constrained-resource tests are open. Windows x86-64 round on 0.9.0 done 2026-12-23 ([results](bench/PC.md#090-round-windows-2026-12-23), [how](bench/PC.md#windows)): first input of 15 CLIs (209 ms, Claude Code 748) and smallest idle footprint (2.1 MiB). Fixed since: Escape stops a running shell command (0.12.0), and ten minutes of steady work take 8.8-10.2 s of CPU, not 21.2-22.7, beside Claude Code's 10.0 (0.13.0; [where it went](bench/PC.md#ten-minutes-of-steady-work-on-windows-2026-12-24)). Large pastes, which arrived key by key (16 KiB 9.2 s, 64 KiB over 45 s), take 0.1 s for 64 KiB and 1.1 s for 1 MiB, as in Claude Code (0.14.0; [how](bench/PC.md#large-pastes-on-windows-2026-12-24)). Record hardware, limits and VM contention. Freeze separate baselines for all three before tuning. |
| 5. Reporting | Mac report and limits done | Raw-data generator, nine chart pairs, README and CI freshness check. Changes since 0.4.9 and regression limits per change (2026-12-16, `bench/pc_regress.py`; [check](bench/PC.md#regression-check-2026-12-16)): the check runs by hand on the Mac, not in CI. Extend to Windows/Linux. |
| 6. Optimization | **Started on Mac** | Escape bug fixed in 0.4.10; 0.4.11: the own loop's ten minutes of steady work 32.7 → 11.3 s CPU, level with Claude Code, wakeups at rest 56.4 → 9.8 a second, and in a 100,000-file repo input after 187 → 91 ms and the UI thread's git per turn end 380 → 195 ms (released 2026-12-15; [results](bench/PC.md#ten-minutes-of-steady-work-2026-12-15), [repository](bench/PC.md#repository-size-2026-12-14)). 0.4.12 (released 2026-12-15): a 1 MiB paste's peak in the screen process 126.3 → 39.9 MiB ([paste](bench/PC.md#large-input-and-output-2026-12-14)). Released 0.4.12 against 0.4.10 on AC: CPU 32.2 → 11.1 s own loop, 39.8 → 16.1 s Claude path (Claude Code 11.6), wakeups while working 58 → 33 and 68 → 44 a second ([round](bench/PC.md#ten-minutes-of-steady-work-2026-12-15)). 0.4.13 (released 2026-12-16): terminal bytes over ten minutes 3.85 → 2.70 MB (Claude Code 1.63), CPU unchanged. 0.4.14 (released 2026-12-16): a message leaves the box in 3 ms, not 118, at 100,000 files, and recordings 13-31% smaller. 0.4.16 (released 2026-12-16): half the bytes to the terminal while a reply streams (the terminal moves the rows that moved; level with Claude Code), the first message at 100,000 files 48 → 4 ms, git per turn there halved; UI memory +0.3-0.4 MB. 0.4.17 (released 2026-12-16): no git before the first frame; on AC input is ready at 27.9 ms, not 106.8, the quickest of six CLIs ([launch](bench/PC.md#remaining)). 0.4.19 (released 2026-12-17): a launch fetches the model catalogs only when the kept copy is over an hour old, 3.86 MB → 4.9 KB downloaded, CPU 174 → 130 ms. Next: Windows and Linux. Preserve input latency, replay and correctness. |
| 7. Model benchmarks | Later | Resume the separate same-model harness comparisons on both paths. The simulated PC workloads say nothing about model quality or token efficiency. |

## Where we stand (2026-10-12, v0.0.41)

Two paths, chosen by where the code may go (`--data trusted|any`):

- **Claude path (default; code that must stay with Anthropic, e.g. company work).** Official `claude` CLI on the
  subscription; router (tiny repos Sonnet, else Opus 5.5 medium), Haiku explorer, diagnostics after edits, verification
  (tests + type check, two fix rounds); `--run` on Opus directs from a boss by default (Haiku subagents do the work, 0.0.49).
  Company tickets, one judge pool, 10 runs each: stock Claude Code 6.15 at $2.67 per ticket, tazuna without boss 5.90 at
  $2.18, with boss 5.25 at $1.38 (judge within noise, cost −37%). Go tasks: tazuna without boss 7.46 (judge without
  reference) at $3.97 for 6 tasks vs stock 7.58 at $5.46; boss 7.33 at $2.70. No plugin (ECC, superpowers,
  caveman, graphify, GStack) beat stock; the Sonnet + Opus advisor stays opt-in (−0.6 judge on tickets).
- **Cascade (code that may leave the machine; any `--provider`; `--preset reviewed` since 0.1.4: DeepSeek 1017 on
  SubRouter plus the Opus medium reviewer, replacing `--preset cascade`).** tazuna's own loop with DeepSeek
  V4.1 Flash at max effort on CheaperInference, no time limit, $1 per task; a task it cannot finish goes to Opus 5.5 medium
  on claude (high measured: 3-10x the cost, no gain). October tasks (merged after DeepSeek's release, 14 runs): 13/14 fully
  solved, judge 7.79 / 8.32 (without / with reference), $8.36, vs tazuna on Opus 9/14, 6.79 / 6.93, $38.90. Best quality
  per dollar measured in every set where it is allowed. Other cheap models (GPT-6 Luna, Qwen3.8 Flash, GLM-5.3 Flash) and
  own-loop ideas (elision, plan tool, few-turns prompt) did not beat it.
- **Footprint:** binary 3.35 MB (rustls, strip, LTO); UI 7.3 MB RAM, 7 ms to first frame, ~1.5% CPU; tool server 2.1 MB
  (Tier 0 at 0.0.50). A whole agent run (`bench/agent_footprint.py`, one small fix): **own loop 21-22 MB peak RAM**
  (engine 18-19 MB, UI 3 MB; 27 MB at 0.0.41), 0.1 s CPU; **claude path 262-282 MB** (the `claude` CLI 248-267 MB, tazuna 7 MB, tool server 7 MB), 0.6-0.7 s CPU.
  The own loop needs ~10x less memory; on that task it took 29-69 s against 5-6 s, all of it waiting for the provider.
- **Measurement:** the benchmark kit lives in `bench/` (runner, blind Opus judge with and without reference, usage guard,
  cheap-judge calibration). Judge rounds run one pass by default and print their call count first; the guard blocks judging
  without a fresh meter reading after a chained judge round spent extra usage (2026-10-12).
- **Shipped:** live UI (four designs), headless `--run`, recordings and replay, run log and labels (`/good`, `/bad`,
  `--label-git`), router, repo / repo-lean / lean profiles, verification, diagnostics, `--self-review`, `--review-model`,
  permission modes and plan mode, resume, slash commands, `@` files, images, `!` shell mode, explorer/tester/boss subagents,
  `--advisor`, presets, data policy with a trusted-provider list, own loop for OpenAI-compatible providers (Chat Completions
  and Responses; CheaperInference and Experiential Labs price lists), cascade hand-over.

## Done

1. ~~Benchmark repo-lean~~ (2026-10-07; v0.0.17 then lifted it to stock quality at stock cost: stays opt-in).
2. ~~Re-run the cross-harness table~~ (2026-10-07, README).
3. ~~Quality experiments~~: diagnostics after each edit (kept, default); self-review turn (+0.38 judge, +31% cost: opt-in);
   fresh-context reviewer with Haiku 5.5 implementing (worse than Opus alone: opt-in).
4. ~~Cost experiments~~: stuck detection and hash-anchored edits ruled out by 210 recorded runs (no loops; edits ~0.2% of
   cost).
5. ~~Footprint and UI~~: Tier 0 measures startup, UI CPU and memory; multi-line input; select mode (ctrl-s); cache misses in
   the Cockpit; Claude Code's own edits shown as diffs. Thinking text: not possible (the CLI streams only token counts).

## Next

**The user's next features** (2026-12-24, order and reasons in the decision log): finding earlier conversations
(0.13.0); automations, prompts on a schedule (0.14.0); the phone, with a way to this computer from any network (0.18.0, docs/PHONE.md, through Tailscale; the relay serves the user's own computers); the website, with
sign-in and synced usage (both built, the sign-in online for the user alone; docs/SYNC.md), settings later; a browser the agent drives too (0.20.0); the chats of the user's other computers (0.22.0, docs/COMPUTERS.md). Each is designed first, and measured where it touches tokens or quality.

1. **Daily-driver gaps** (the user's bar for real use: "not comfortable yet"). Done in 0.0.18: permission modes and plan
   mode, input editing and history, resume, subagents under their call. Done after 0.0.18: slash commands (claude runs
   them in stream mode; tazuna shows their output, marks /clear and /compact, completes them with tab), `@` file
   completion, the to-do list as a checklist, images (`@shot.png`, dragged paths, `ctrl-v`), `!` shell mode. Left (nice to
   have): all done. Own loop ask and edits modes (0.0.42; plan mode claude-only), `ctrl-g` external editor (0.0.43),
   `ctrl-b` background-task view with stop (0.0.44), `/rewind` files and conversation (0.0.45; claude path, Claude Code's
   own edit tools), `ctrl-x` stash and `/vim` (0.0.46).
2. **Cheap `claude` levers** before the own loop: ~~5-minute prompt cache~~ (v0.0.20: −10%, same judge; headless default; boss mode back to 1 hour in 0.1.78),
   ~~a lower Bash output limit~~ (+30%: ruled out), ~~repo map~~ (v0.0.21: no gain, the agent reads as much),
   ~~Sonnet explorer subagent~~ (v0.0.23: −35% turns but +12% cost), ~~Haiku explorer~~ (v0.0.24: −28% cost, judge −0.25;
   default since 0.0.25), Haiku test-runner worker (v0.0.26: −14% cost, judge −0.40; a second judge agrees: opt-in),
   ~~earlier compaction~~ (ruled out from 313 recorded runs: at most ~9% of reads, see below). Each an A/B against the
   default.
3. **Own agent loop for other providers** (design: [docs/OWN_LOOP.md](docs/OWN_LOOP.md)): tazuna calls provider APIs directly (OpenAI-compatible, Anthropic
   with an API key), runs its own tools and reuses the event format, so the UI, run log, diagnostics, verification and
   reviewer keep working. Unlocks cheap non-Anthropic implementers with a Claude reviewer and the footprint floor (no
   `claude` process). Claude on the subscription stays on the CLI path. Needs an API key and a spending limit: first tests on a $15 prepaid
   CheaperInference test account (90+ models; the prepaid balance is the limit).
4. **Real use and labels** once 1 is good enough: rate runs (`/good`, `/bad`, `--label-git`); the Jev router needs ~100-200.
5. **Model picker per role** (after 3; the front end of the learning router, "Where tazuna can lead" 1). New models beat
   old ones in one category every few weeks; re-benchmarking by hand does not keep up. Three layers:
   - **Shortlist from public data:** models from a whitelist (or what a login exposes; OpenRouter lists 600+) ranked per
     role from Artificial Analysis (has an API), vals.ai, Terminal-Bench, SWE-style and domain benchmarks. Implementer:
     coding score, tokens per task, speed. Reviewer: strongest coding score. Explorer: cheapest with good long context.
   - **Our gauge decides:** a model entering a shortlist gets a 1-ticket A/B against the current pick (same judge, usage
     guard); it replaces the pick only if it wins on price to performance. Public scores alone would have picked wrong
     here: Fable 5.1 xhigh as reviewer (3.4× cost, same judge), Sonnet explorer (+12% cost), Haiku + Opus reviewer.
   - **Real use refines it:** labels (Next 4) adjust the per-role pick.
   First step: a hand-written role table and a weekly Artificial Analysis check that flags a whitelisted model beating the
   current pick; the flag starts the gauge. Built (2026-10-12): `bench/roles.json` and `bench/model_check.py` over
   Artificial Analysis and Epoch AI (~1,000 models, ~80 benchmarks, scaled and weighted per role, compared at the pick's
   effort and price), daily at 9:00 with a notification. First run: 7 flags, the strongest for the cascade's cheap step
   MiMo V2.6 Pro (+0.08), Ling 3.1 Flash and Haiku 5.5 max (all on Experiential Labs). Gauged MiMo (2026-10-13):
   same 7/7 and judge 9 as DeepSeek on caddy-unix at ~30x the cost; not adopted. Public scores miss tokens per task, so
   the check now compares cost per task: our own runs first (MiMo 33x), then Epoch's cost columns (MiMo 1.3x: public
   cost data understates it on our loop), then the token price. Other sources
   checked: SWE-bench's and Aider's own leaderboards stopped in Feb 2026 / Oct 2025 (Epoch carries current SWE-bench
   and Aider numbers); LMArena, vals.ai and tbench.ai offer HTML only (Terminal-Bench is in both sources). Scraping more sites waits until that loop proves useful (check their terms).
8. ~~**Profiles with a model and effort per role**~~ (0.0.36 `--preset`; 0.0.35 `--data trusted|any`) (user, 2026-10-10): main model, explorer, implementer, tester and the
   cascade's cheap and strong model each set per profile (for example a cheap default, an expensive "max" profile with Opus
   at max effort, a ZDR-only profile), overridable by hand. The model picker (5) fills them later.
7. **Tiers instead of a swarm** (2026-10-09, after the own-loop benchmark: model choice is worth ~10×, splitting 10-30%).
   Each tier is an A/B against Opus alone and DeepSeek alone on the Go tasks and the hard tasks:
   - **Cascade:** the cheap model on the own loop first; tests, type check and diagnostics decide; on failure the task goes
     to Opus with the cheap attempt (cross-engine escalation, reusing the router's `escalate`).
   - **Planner → executor:** Opus plans in plan mode (files, exact changes, how to verify), a cheap model executes the plan
     (DeepSeek on the own loop; Haiku for code that must stay on the subscription), Opus is called again only when
     verification fails. ~~Tried 2026-10-10~~ (`plan-haiku`, `plan-ds`: 1.6× the default's cost, lower judge; dropped). On
     the own loop the reviewer does this job cheaper: Opus medium after DeepSeek, not a plan before it (2026-10-29).
   - ~~**Cheap explorer for Claude:**~~ an MCP tool backed by a DeepSeek sub-loop (0.0.48, `--explorer MODEL@URL`): +9% cost,
     same quality, slower; Opus kept reading itself. Opt-in.
6. **Stock Claude Code with popular efficiency plugins vs tazuna** (user idea, 2026-10-09; done 2026-10-11 for ECC,
   superpowers, caveman, graphify and GStack, none beat stock: decision log; only headroom left): caveman, headroom (context
   compression between Claude Code and the API), superpowers, ECC (affaan-m/ECC: discipline hooks, memory), GStack
   (garrytan/gstack: role team, /review, /qa), graphify alone (only tested with ponytail and agent-skills); ponytail + graphify + agent-skills already measured (−1.2
   judge, 2× slower). Same Go tasks and company tickets, 2 runs each, Opus xhigh judge; one plugin per 5-hour window.

## Next main item (2026-10-14): beat each model's own harness with that model

Goal (user): tazuna's own loop beats other harnesses, the model maker's own one included, with any model, not only
DeepSeek. So far the own loop was only measured with DeepSeek, and never against another harness running the same model.
Without subscriptions, pay per token:
1. DeepSeek V4.1 Flash: own loop vs Claude Code (official `claude` CLI with `ANTHROPIC_BASE_URL` on the provider's
   Anthropic-compatible route; DeepSeek, GLM and MiniMax recommend it) vs one open harness (pi or opencode). October
   tasks, 2 runs each: hidden tests, judge, tokens, time, cost.
2. If tazuna loses: find the cause in the transcripts, then a per-model profile (the tool names and formats the model
   knows, its thinking settings, a tuned prompt).
3. Model by model: GPT (Codex CLI), GLM and MiniMax (Claude Code), Kimi (Kimi CLI, 1 task: $3/$15 per M).
First data (0.0.53, rclone): GPT-6 Luna in Codex 3/3, judge 8, 453 s, 4.7M input; in tazuna's own loop 3/3, judge 7,
1451 s, 14.6M. A gap with GPT: find where the 3x input goes (tool output size, file reads, repeats) before more runs.
0.0.54 (read window): Luna's input -37% at the same result; judged again: Codex 8, tazuna 8 (input 6.3M vs 4.7M).
0.0.55: a headless task that stops without any change gets a nudge (two gateway runs had ended empty). 0.0.56:
streamed calls, empty replies asked again. Luna on BeatAPI vs Codex: 8 and 5 vs 8: tazuna can match Codex but is less
consistent; more runs and a second judge pass are needed before calling it. Next: the DeepSeek A/B on a steadier
provider. DeepSeek in the own loop: judge 9 (best in the pool). BeatAPI's `deepseek-v4.1-flash-hc` is a second provider on par
with CheaperInference (3/3, judge 9, $0.027, 641 s).
0.0.57, Haiku 5.5 on rclone: Claude Code (subscription) 2/3, 118 turns, 47.6M input; own loop on BeatAPI 3/3, 1/3, 2/3
at $0.03-0.06 per run (the 1/3 ended in empty replies: thinking lost in the OpenAI format); UnoRouter 2/3.
0.0.58-0.0.61 (see CHANGELOG): Claude on the Messages API (no more empty replies; costly at max effort on BeatAPI), GPT
with `prompt_cache_key` (BeatAPI cache 18-47% -> 96-97%: Sol 3/3 $0.39, Luna 3/3 twice at $0.08-0.11), server-side
clearing of old tool results for Claude, no more cut streams. DeepSeek 0.0.57 beats 0.0.53 (tests 23/24 vs 17/24, cost
-42%). Server-side clearing of tool results removed again in 0.0.62 (Haiku re-read and looped: 163 turns, 0 edits).
0.0.63: UnoRouter caches only unstreamed calls; with that, Luna on its si group ran rclone in 7-9 minutes at 92-96%
cached for ~2 cents (3/3, 2/3); MiMo V2.6 Flash there 3/3 at 98.5% cached for ~3 cents (on BeatAPI it never edited a
file); DeepSeek V4.1 Flash there 3/3 in 30 minutes at 97.4% cached for ~3.2 cents (174 turns, 18.7M input).
Judged 2026-10-17 (CHANGELOG): DeepSeek on CheaperInference 9 stays the best quality per dollar; Sol 8 on BeatAPI and
UnoRouter; Luna 7 on BeatAPI and Codex but 2-4 on UnoRouter; MiMo 7; Haiku 3-8; tazuna 0.0.57 beats 0.0.53 (8.33 vs
6.83). Through UnoRouter the same model scores lower (likely less reasoning upstream): cheap there is not better.
0.0.65 (2026-10-17): Luna on a vetted UnoRouter group 6 (slower and dearer than BeatAPI's 7); DeepSeek on UnoRouter's
default key 9, 7, 4, 9, 9, 9 against CheaperInference 8-9, but costlier than estimated (dearer groups) and caching less.
Haiku 5.5 high on tazuna's Claude path 7-8 (3/3 x3, ~1% of the 5-hour window per run); through UnoRouter a group that
answered in Chinese, 1-3. Sol through UnoRouter: 54% cached, dearer than BeatAPI, group offline; the $5 balance is used up.
UnoRouter so far: cheap and good for DeepSeek and MiMo at some hours; unsafe for Claude and GPT (cut reasoning, a
substituted model, prices that moved 2-30x in a day).
With the full check (`bench/uno_route.py`: price incl. output vs OpenRouter, cache, long reasoning with tools, identity)
DeepSeek on a pinned group (a7-burngate-5609) ran rclone 3/3 at 91% cached for 1.9 cents in 27 minutes, judge 8
(CheaperInference: 8 at 2.4-5.2 cents).

**UnoRouter config uno-1 (2026-10-18); only runs made with it count** (`bench/realwork/uno-runs.jsonl`, written by
`uno_run.sh`; `leaderboard.py` reads it). tazuna 0.0.65 or newer (no streaming on UnoRouter, 413 or empty 200 sent again as
a stream, `max` retried at `xhigh`, cache key for GPT, Messages API for Claude, `TAZUNA_HEADER` for the group); before each
run `uno_route.py MODEL` (price incl. output vs OpenRouter, at least 50% cached on a grown conversation, a long reasoning
call that comes back (asked again without tools if the model calls one), an English answer near the right number,
PIN <group>); at the start `--price` (live price, cap 5x the estimated run, refused when the group is gone or over budget);
during the run a stop when the group goes, its input price rises over 1.5x or under 50% is cached after 15 calls; effort
max; tasks rclone, caddy-unix, caddy-retry. Default model on UnoRouter: the cheapest with 3+ runs, a judge floor (mean
minus one standard error) of 7 or more and at most one failure in five. A config change is a new version (uno-2) with its
own runs. Earlier runs measured our mistakes (streaming without cache, cut calls, unpinned groups) and do not count.

**Group switching in the own loop: built in 0.0.68-0.0.69 (dropouts, upstream 400s, failing cache; prices still watched
outside); config uno-2.** DeepSeek on three tasks: judge 9, 9, 7, 98% cached, ~0.4 cents a run, no failure: the first
default under the rule (CheaperInference: 8-9 at 2.4-5 cents). Still open: a live group switch, more runs and models. uno-1 (one pinned
group) for DeepSeek: judged 8.5, 9, 4 and two runs lost to vanished groups.
**The design it follows** (the price log, 29 hours, CHANGELOG 2026-10-18: DeepSeek's cheapest group vanished within the
hour half the time, groups listed for 3 hours one time in ten; prices of a group that stays moved little within a run). Today a run pins one group (`TAZUNA_HEADER`); when it drops out, the calls
fail for ~15 minutes and the task ends. Instead, per model a dated list of groups that passed the check, ranked by the
live price of a whole run (input, cache, output; the price list is public and free), and at each call the group to use:
- switch at once to the next group on `get_channel_failed`, repeated 5xx/429, or an empty reply after the stream fallback;
- switch when the last 10 calls cached under 70%;
- prices: read before each run (groups listed 3 hours or more first) and every few minutes during it, but only to stop
  a run whose whole cost (input, cache, output) rose over 1.5x; no switch for a lower price (a fraction of a cent against
  a cache miss);
- no listed group left: a fixed provider (CheaperInference, BeatAPI or OpenRouter) or stop and ask;
- new groups enter the list only through the check, in the background, with a daily cent cap.
Measured as usual: the same tasks with switching vs one pinned group, cost, cache, judge. Then: `uno_route.py` becomes a
provider-neutral check (base URL + model) for any new pay-as-you-go provider; stability round 2 for DeepSeek on the list;
Haiku at high effort once BeatAPI is topped up; CheaperInference top-up for the cascade.

## Where tazuna can lead (gaps no other harness fills, 2026-10-08)

1. **A router that learns from the user's own outcomes** (`/good`, `/bad`, git kept/discarded): model and effort per kind
   of task, cheaper and better with use. Needs real use and labels (Next 4) and the Jev router (parked).
2. **The Claude subscription and cheap API models in one harness, without impersonation:** Claude through the official CLI
   as planner or reviewer, other models implementing through the own loop (Next 3).
3. **Measured by default:** per-version metrics, A/B tests on the user's repos, cache health and cost per turn, shown to
   the user; the CHANGELOG with numbers is part of the product.
4. **Agent config that travels:** `CLAUDE.md` and `AGENTS.md`, the repo's hooks and skills applied to any model, not only
   the one whose vendor defined the format.
5. **Session replay** as a review tool.

Worth borrowing: an OS sandbox for commands (Codex), checkpoints and rewind (parked).

## Parked (not tested yet)

- **Monthly API credits on Max/Team plans** (Anthropic, 2026-10-07: $100 Max 5x, $200 Max 20x, up to $500 Team; Claude
  API, Agent SDK and `claude -p` with an API key; not Claude Code). Usage with a key from the linked Console organization
  draws from the credits, not the 5h/weekly limits, and stops when they run out (never extra usage). Uses: benchmarks and
  the judge on credits; the claude path on an API key as an option; later Claude in the own loop through the Messages API
  (27 MB instead of ~270 MB). The impersonation rule is unchanged: the update allows the official channels, not reusing
  Claude Code's OAuth token. Waiting on the user (plan, claimed credits, key in `~/.anthropic-key`).

- **DeepSeek Harness (`dsh`) as a rival for the own loop** (own-loop phase, after the Claude engine). DeepSeek's official
  harness, 0.2.1-rc.5 (MIT, developer preview, signed by Hangzhou DeepSeek), installed by the user. Plugins on Cordis:
  subagents (spawn and fork, up to 8 live), plan mode, goals with a goal-round driver (keeps working until the goal is
  met: a likely source of the reported higher quality at more time and cost), web search through DeepSeek. The CLI runs
  the desktop app's own core, so its numbers stand for the app. Benchmarkable: `dsh headless --json "task"` (events as
  NDJSON). Default model `deepseek-flash` on `deepseek-official`; other providers through `llm-pi-ai` (a config patch in
  `~/.dsh/profiles/headless/cordis.patch.yml`). Claims found: no benchmark numbers, anecdotes only. Plan: tasks/ six x
  two with DeepSeek V4.1 Flash 1017 on SubRouter (the own loop's model) against the own loop, judged together; then, if
  it wins, find which plugin does it and borrow the idea. Never with company code (it calls DeepSeek's API). Cost:
  likely above the $0.50 weekly SubRouter cap; estimate first.
- Hand-off to a fresh session with a structured summary instead of compaction (Amp, pi): not needed yet (decision log
  2026-10-29); the own loop compacts near its window since 2026-11-27 (a safety net).
- Checkpoints and rewind (OMP).
- A careful lane (phased effort): 7.17 vs 6.33 judge at 2.5-3× the cost of Opus medium, in an early test.
- A heavy profile with subagents (Haiku explorer, Opus planner, Sonnet implementer).
- Jev router beside the rules (needs labels; one call per decision, pinned version, falls back to the strong option, must
  beat a simple classifier first).
- Memory layers (jevmem, Memmy experiment). Picking an earlier conversation for a message shipped in 0.3.0 (decision log
  2026-12-07), with a lookup into the picked conversation since 0.9.0 (2026-12-21) and a search over the project's
  conversations on demand (2026-12-24); an always-loaded memory file stays out.
- Own-loop rules for other providers: byte-stable prompt and tools, large outputs to disk, repeat the goal, every loop has
  done/check/stop/budget; Jev context trimming.
- Other providers: Codex as the OpenAI path, Kimi K3, MiniMax M3.
- Cross-provider pairs: a cheap non-Anthropic implementer (GPT-6 Luna, MiMo 2.6 Pro, DeepSeek V4.1 Flash) with a Claude
  reviewer (`--review-model` already works with any implementer). Needs tazuna's own loop for the implementer. Only
  Haiku 5.5 high + Opus 5.5 medium reviewer has been tried (2026-10-08: worse than Opus alone); other pairs and a stricter
  reviewer are untested.
- `--fallback-model`, `--advisor`; a cross-family judge; real sandboxing; git tags and a fixed scoreboard.
- A cheaper or stricter review (Sonnet, or acceptance criteria one by one at high effort).
- In-loop five-lens review (`--review-model`, 0.0.51): first run on 5 company tickets inconclusive (3 of 5 reviews ran
  before boss mode's subagents finished; fixed). Rerun those 3 with the fix, defect check and a judge pass, after the
  weekly reset; adopt only if it removes defects at a cost below the no-review run's +65%.
- The 5 company PRs with a peer's round-1 findings as ground truth (bench/company, t-838/841/842/845/851) are the
  better ticket set: candidate standard set for Tier 1 on company work.
- Smaller items: a verification shortcut.
- sgrep (Context.dev, local ripgrep plus static-embedding rerank; -21% cost claimed on SWE-bench Verified with GPT-6 Luna,
  70 vs 68 of 100): a nearby smart-search tool (jevgrep) cost judge on Opus. If tested, then as the own loop's `search`
  on the long October tasks (turns, tokens, time), after reading its code.

## Tried or ruled out (do not retry without a new reason)

| Idea | Result | Reason |
|---|---|---|
| Own loop: four neutral lines instead of the coding rules in a folder that is no git repository; earlier reasoning in its own field instead of as text (2026-12-25, DeepSeek V4.1 Flash low, Terminal-Bench 2.1) | 55 pairs on 30 tasks: 15.7 calls each (95% -12 to +12%), 43 passed against 44; 43 pairs on 24 tasks: 14.0 calls each, 37 against 38 | meant to save calls on small tasks, no effect on calls, cost or passes; two bugs were what cost them (0.16.9: pictures read as bytes, a shell whose folder was gone) |
| jevgrep in cc-mid | −0.7 to −0.8 judge | no saving on Opus medium |
| Own loop: covering tests while working, the changed packages once at the end (`TAZUNA_OWN_TEST_FOCUS`, 2026-11-12) | hugo and k6, 3 runs each, Fable judge: 5.00 vs 4.33 and 6.00 vs 5.67 (within noise), but 20-79 min vs 16-43 | meant to save test time, it ran longer; the speed gap had closed anyway (0.1.104-0.1.106) |
| Claude path at Opus low instead of medium (tazuna 0.1.106, 2026-11-12) | six tasks x 3 runs, Fable judge: 5.83 vs 6.83, hidden 60 vs 63/72, $6.29 vs $12.43, 4 vs 7 min | lower on 5 of 6 tasks, a point beyond noise: half the price is not worth it; medium stays |
| Own loop: what already fails on the last commit, told with the first test run (`TAZUNA_BASELINE`, 2026-11-11) | hugo 3+3 runs (Fable judge): 4.00 vs 3.33, hidden 14 vs 13/24, but 56-64 min vs 39-67, more calls | the note arrived in every run and test time stayed (33-38 min); the background suite competes for the CPU |
| Own loop: exported-API rule only for code outside the repo (`TAZUNA_API_SCOPE`, 2026-11-11) | hugo 3+3 runs: judge 4.33 vs 5.00 (Opus; Fable re-judge 4.33 vs 4.33), hidden 15/24 both, −18% calls | the design faults the judge names (template boundary, editing the fork) stayed; not the rule's doing |
| ponytail + graphify + agent-skills | −1.2 judge, 2× slower | always-on skill/memory layers cost quality |
| Per-turn model switching | rejected | breaks the prompt cache (per subagent is fine) |
| LongHarness (arXiv 2610.13075: open questions steer reading, an evidence ledger) | not tested | document QA, not coding; plan tool and elision (nearby ideas) already failed; its backbones did not finish our tasks |
| Ouro (a harness that writes its own loop via eval) | rejected | thought experiment without guardrails; self-modifying code is against tazuna's safety rules |
| Reasoning window (only the last 8-24 turns' DeepSeek reasoning back, 0.0.86) | judge -0.1 to -1, cost +27% against all of it | each step breaks the cached history; with less of its own reasoning the model writes more |
| LobeHub self-improving harness on Kimi K3 | not adopted | preliminary (selected retries); Kimi K3 is $3/$15 at 41 tok/s with a lower Terminal-Bench than DeepSeek; automated tuning on our few tasks would overfit |
| Boss + Opus high reviewer (tickets) | same judge as boss (5.20), +56% cost | fixes widened the patches (scope −0.4); 0.0.49 follow-up |
| Impersonating Claude Code | rejected | ban risk; Hermes, OMP, Empryo do it |
| Multiple agents on sequential tickets | rejected | 39-70% worse in the cited data; ~7× tokens for swarms |
| xhigh / max effort | rejected | ~4× cost of medium for the same score |
| Haiku for coding, low effort on real work | rejected | quality drops |
| More verification work | neutral | Claude already tests its own work |
| Bash output cap | neutral | rarely triggers |
| Tool search, OmniRoute | skipped | no expected gain; dropped by the user |
| Stuck detection | not built | 0 of 184 tazuna runs repeated a call with the same failure |
| Hash-anchored edits | not built | old text in edits is 0.6% of output tokens, ~0.2% of cost |
| Bash output capped at 8,000 chars | +30% cost | the agent re-runs commands to see what was cut |
| `--repo-tools core` (14 of 32 Claude Code tools, 2026-11-02) | judge -0.50 (6.38 vs 6.88), tokens -13%, cost +9% | under noise both ways, lower on 4 of 6 tasks; fewer tokens did not make it cheaper: opt-in |
| Repo profile instead of lean where a repo has no agent files (2026-12-20, Sonnet 5.5 high, tazuna 0.4.27; terraform x4, telegraf x3 per arm; on the v046 grid lean trailed Claude Code on terraform, 3 vs 7 of 9) | hidden tests 4/12 vs 4/12 and 4/6 vs 3/6; Astra 5.50 vs 5.62 and 6.67 vs 6.67; the repo profile ~40% dearer a run | a tie: the lean profile is not why terraform trails (every run of both arms fixed the reported case and missed the per-instance parent override). Astra scores the repo profile's tests ~1 point higher on both, lean's scope higher. telegraf's suite failed in every run of both arms inside the Mac's jail and passed outside it (a run's patch rechecked): the jail, not the patches |
| `--repo-tools trim` (only the 13 Claude Code tools none of 1,438 recorded runs called, 3.5k tokens a call; 2026-12-19, branch feat/trim-tools, not released) | six Go tasks x 3 on Opus low, Astra judge 6.47 vs 6.33, hidden 63 vs 61/72, cost +6% ($3.09 vs $2.91 a set), slower | a tie on quality; the run-to-run spread in calls (k6: 21 vs 14) dwarfs the saving per call. With `core`: cutting tool definitions does not make the repo profile cheaper |
| Boss mode's workers at the session's effort (xhigh in the user's sessions, 2026-11-02) | Haiku xhigh $1.02 a run vs medium $0.45, judge 6.55 vs 6.79 | the dearest and slowest for no gain: workers default to medium (0.1.36) |
| Lean profile on Opus 5.5 medium (2026-11-02) | judge 6.71 vs 6.75, cost +16%, 24% faster | 42% more calls with four plain tools eat the smaller prompt: opt-in |
| `--batch-calls` (one prompt rule: independent tool calls in one turn, 2026-11-02) | judge -0.17 (6.62 vs 6.79), calls 22.4 vs 21.9, tokens +13%, cost +9% | Claude Code already batches where it can; the rule did not cut calls: opt-in |
| `--rtk` (rtk's Claude hook, 2026-11-02) | judge +0.12 (7.00), tokens +15%, cost +6% | command output -53%, but the agent made more calls: no saving in tazuna: opt-in |
| `--boss-pick` (the boss's lead picks each worker call's effort, Sonnet for hard changes, 2026-11-03) | tasks/ judge 6.62 vs 7.00 at +53% cost; tasks-hard 7.12 vs 6.19 at 2.1x cost, +34% time | the lead sent the main change to Sonnet in 17 of 21 runs, also on easy tasks; the hard-task gain is mostly one task: opt-in |
| Splitting a long run into a fresh conversation with a summary (2026-11-03, simulated on 75 recorded Opus runs, 15 with 40+ calls, up to 99) | best split point saves 0% on a typical run, 3% median on the 40+ call runs, none over 15% | Opus 5.5 reads its cache at 0.05x, so a long context costs little next to a hand-off (new prefix written, files read again). Model: agents ≈ calls × √(new tokens per call ÷ 2 × hand-off cost), ~1 at 20 calls, ~2 at 50. Only quality or time could justify splitting; untested |
| Sonnet 5.5 medium as the default's lead (2026-11-03) | judge 5.18 vs 7.54, hidden 35/48 vs 43/48, cost -55% | stops sooner and misses parts of the task |
| Opus 5.5 low effort as the lead (2026-11-03) | judge 5.79 vs 7.54, hidden 35/48 vs 43/48, cost -34% | same: fewer calls, less finished; medium is the floor for the lead |
| `--search-tools` / `--batch-own` in the own loop (DeepSeek, from DeepSeek's own harness, 2026-11-04) | tools: -13% time, -5% calls, hidden 30/39 vs 33/39; plus the few-calls rule: +22% calls, +22% time | inside noise or worse; the harness's speed comes from elsewhere (its prompt, a test subagent, effort high): opt-in |
| Repo map in the first message | +3% cost, same judge | the agent still reads the files it changes in full |
| Sonnet explorer subagent (`--explorer sonnet`) | +12% cost, −35% turns, same judge | the reading moves, it does not shrink |
| Haiku tester subagent (`--tester haiku`) | −14% cost, judge −0.40 | Fable judge agrees (lower, −0.21 of 5 vs Opus −0.32); the gap is one no-change run on T-946, even without it; saving at the noise line: opt-in |
| Earlier compaction (at ~80k) | at most −9% reads, before the summary's cost | median run peaks at 58k; only 8.8% of read tokens sit above 80k (313 runs, no benchmark) |
| Fable 5.1 xhigh reviewer (`--review-model`) | 3.4× cost, same judge (1 ticket) | the review costs twice the run; it talked Opus out of the root-cause fix |
| GPT-6 Astra or Opus 5.5 max reviewer behind DeepSeek 1017 (`tazuna-ownsubxrev`, `-ownsubxopus`) | judge 7.17 / 7.67 vs 7.00 alone, hidden 10/10 vs 9/10 (3 tasks × 1, 2026-10-29) | both caught terraform's gap; out-of-task findings cost −2.0 once each; Astra ~$0.016 a review but stalls at max |
| Best of two cheap attempts, Opus picks with their test results (`tazuna-ownsubxbest2`) | judge 7.08 vs 6.92 one run (Luna, 3 tasks x 2, 2026-10-24); the pick took the better attempt 4 of 5 times | +0.16 within noise for twice the calls and the slower attempt's time; at most an opt-in for hard tasks |
| Five-lens review + one fix round on the own loop (DeepSeek 1017 implementing, Opus 5.5 high reviewing, `tazuna-ownsubgate`) | judge 6.6 vs 8.2 alone, hidden tests 5/9 vs 9/9, +46% turns (3 tasks × 3 runs, 2026-10-22; 5 of those gate runs saw the reference fix). Clean redo on 0.0.83 (2026-10-25, 1 round): 6.5 vs 7.3 alone, same hidden tests, turns 355 vs 414 | findings in 3 of 9 runs; every fixed run judged lower (the fix widens the patch); the cheap model alone beat Opus on these tasks, and still does with clean runs |
| Haiku explorer subagent (`--explorer haiku`) | −28% cost, −41% turns, judge −0.25 | default since 0.0.25 (price to performance) |
| Own-loop subagents (`--subagents`, 0.1.256: `agent` tool, up to 4 side by side; DeepSeek V4.1 Flash 1017 high on Mistral, 12 tasks x 3, round sa, 2026-12-02) | median 485 s vs 390 s (+24%), cost +15%, +13% calls, Opus judge 6.75 vs 6.61 (5 tasks better, 5 worse), all-pass 27/36 vs 26/36 | slower and dearer for the same quality: single-focus fixes give little to split, and each subagent reads again what the lead already read (as with the explorer). Opt-in, off by default |
| Sites rule and fields rule (TAZUNA_SITES_RULE / TAZUNA_FIELDS_RULE, 0.1.257; DeepSeek 1017 on Mistral, 8 tasks x 3, round ab2; SWE-2.1 on Devin, 12 x 3, round dv) | DeepSeek: judge 6.29 / 6.29 vs 6.56, cost +23% / +5%, time +25% / +16%; SWE-2.1: 6.12 / 6.24 vs 6.65 (base better on 6-2 / 8-2 tasks) | lower on both models: rejected, off |
| Earlier reasoning back on Caffeine's router (it sends nothing back by default; rounds cr, cs, 2026-12-02/03, 6 tasks x 2) | as text: 4.3 min a run vs 12.2, $0.24 vs $0.34, 61 calls vs 87, judge 6.38-6.42 vs 6.71-6.79; in the field: 4.6 min, $0.31, 72 calls, 6.08 | a speed-for-quality trade on this model (on GLM sending it back raised quality): text by default where the probe finds the field kept or stripped (0.1.264/0.1.266), the setting to switch it off |
| Effort as a speed setting (rounds sp, sw, 2026-12-03) | Caffeine at effort none: judge 3.17 vs 6.25, 151 calls a run, half the runs at the $1 cap; SWE-2.1 at low: 5.91 vs 6.77 (worse on 9 of 11 tasks) at a third of the time | no thinking breaks agent runs; low is an honest faster setting where it exists (the picker says so); none never for coding |
| Thorough lane on the own loop: plan, implement, verify as three messages (`…ph` arms, TAZUNA_NO_NUDGE; rounds sp, sw) | Caffeine: 6.96 vs 6.25 (5 of 6 tasks better), +37% cost, +32% time; SWE-2.1: 6.70 vs 6.77 (7 better, 4 worse), +52% time | helps on one model, flat on another: no slider; a third model first if it comes back |
| Own loop without the pass note (`TAZUNA_NO_GREEN`, round ng: DeepSeek V4.1 Flash 1017 high on Qwen Cloud, tazuna 0.1.239, 12 tasks x 3, six of them judged, 2026-11-30) | Sol judge 6.79 vs 6.79, turns +41% (82 vs 58 a run on the judged tasks), all hidden tests 11 vs 12 of 18 | the note costs no quality and saves the checking it cuts short: it stays at high and max (thinking off sends none since 0.1.236) |
| Own-loop self-review (`--self-review` on the own loop, round qs, 12 tasks x 3, 2026-11-30) | no gain on the 10 of 12 tasks no arm read reference material on (CHANGELOG, bench leak 2026-11-30); no fuller numbers recorded | stays off |
| Own-loop review against the request, sentence by sentence, with the whole suite once (DeepSWE, 22 tasks, mortera-cloud low, 44 pairs, 2026-12-26) | 32 vs 33 passed, +42% calls, +55% time; graded before and after the review 42 of 46 runs the same, one saved, one broken | the second no for this idea (first 2026-11-30): out again; not a third time without a model that profits from it |
| Own loop: the final check also tests the packages that import a changed one (`TAZUNA_VERIFY_IMPORTERS`, round oa, 12 tasks x 3, 2026-11-30) | judge 6.91 vs 7.03, +73% time (CHANGELOG 0.1.238); no gain on the 4 of 12 tasks clean after the bench leak | more test time for nothing: stays off; two packages with a time limit came back in 0.16.7 (decision log 2026-12-25) |
| t3code as a rival (0.1.7, 2026-11-08, one-line fix, Opus 5.5 medium) | first call 34.7k tokens vs 17.6k for stock `claude -p`, ~725 MB RAM vs 250 MB (its server alone 418 MB idle) | on Claude it runs the `claude` CLI through the Agent SDK with Claude Code's full prompt plus its own Artifact tool (33.7k chars); nothing leaner to borrow. Its idle compaction before the cache expires is parked |
| Context Mode (mksglu/context-mode 2.2.20: big tool outputs kept in a local store, the agent searches it; Haiku 5.5 low, 2026-12-14) | Go PRs: +28% calls for tazuna and Claude Code alike, tazuna +52% cost, Claude Code +1%, hidden tests 41 vs 46 and 49 vs 52; analyses: +57% calls, +23% cost, quality level | big outputs are 4-11% of what tazuna's Claude runs re-read; it cut reads as small as a 4 KB README and the model searched for the rest (as rtk and the bash cap: less output, more calls) |
| Own loop without the cover-all rule (`TAZUNA_NO_COVER_ALL`, DeepSeek V4.1 Flash 1017 high on Qwen, 8 tasks-shapes x 3, 2026-12-13) | analyses 22.8 vs 22.9 calls, 141/147 vs 147/147 checks; builds 31.1 vs 36.0 calls (15-68 in either arm), 261/261 both | the gap to pi it was meant to close was mostly noise; the rule stays |
| A nudge for the own loop's long tail at thinking off (2026-12-13) | not built | a note at off reads as an order to stop (0.1.236); the tail is the model chasing a check it set itself, not a repeated call; at high its calls are level with pi, OMP and OpenCode |
| Faster final check on the Claude path (2026-12-14) | not built | 1-4% of run time in every grid setup, a second fix round in about 1 run of 40 |
| The test-scope rule reworded to drop only the hand-off to tazuna's check (`TAZUNA_SCOPE_V2`, branch only, Sonnet 5.5 low, 2026-12-13) | 49/72 hidden, 8 of 18 runs passing all, against 55 and 54 without the rule | the narrow testing itself kept the model from a second code path |

## Decision log

- 2026-12-31, voices and music, the second and third kind of `make` (the user: "next are music and voices", yes). The same tool, card, folder and price first; with pictures alone its text is the same byte for byte, all three together are 228 tokens
  more. Several voices read a line, since nobody can say beforehand which one suits; tazuna picks them by the text's language and the words asked for, from the provider's own list, a woman and a man in turn. No list of all voices to scroll through (one
  model has over 500): the voice chosen last is offered by name instead. The agent hears nothing, so it is told to leave the choice to the user and not to make more to compare (a free model had one line read six times to find out whether two readings were
  two voices). What is paid by the second has no price beforehand, only that of a second. Not taken: a default model, a voice cloned from a recording (someone else's voice is not ours to offer), songs written with lyrics of their own.
- 2026-12-31: add release SHA-256 verification, Homebrew/Winget manifest rendering, and build provenance.
  Added `SHA256SUMS.txt` verification alongside minisign in `src/versions.rs` (`tazuna upgrade`/`rollback`),
  plus `install.sh` and `install.ps1` (fail-closed on mismatch or when `TAZUNA_REQUIRE_CHECKSUM=1`,
  backward-compatible with older releases), added `packaging/render.py` and `packaging/README.md` for
  Homebrew (`tazuna.rb`) and Winget manifests, and wired provenance attestation into
  `.github/workflows/release.yml` and checksum/manifest publishing into `.github/workflows/sign.yml`.

- 2026-12-31: add Windows PowerShell/MSYS guard parity and fail-closed Linux `bwrap` sandbox.
  `risky.rs` parses PowerShell/cmd destructive commands (`Remove-Item`/`ri`/`del`/`erase`/`rd`/`Clear-Content`/`clc`,
  `Set-Acl`/`icacls`/`takeown`, `runas`, `Format-Volume`/`Clear-Disk`/`Stop-Computer`/`Restart-Computer`/`diskpart`,
  `powershell`/`pwsh -Command`/`-EncodedCommand`, `cmd /c`, `Set-Location`/`sl`/`chdir`) and normalizes Git Bash
  MSYS paths (`/c/proj` <-> `C:\proj`). `sandbox.rs` adds a fail-closed Linux `bwrap` sandbox (`--unshare-net/pid/ipc/uts`,
  `--ro-bind / /`, fresh `/dev`/`/proc`/`/tmp`/`/var/tmp`/`/run`, `CREDENTIALS` masking, writable project/added/cache
  roots, existing `RUN_LATER` `--ro-bind` locks, cached runtime probe, and env scrubbing).

- 2026-12-31: add declarative `.tazuna.json` repo contract + universal diagnostics/verification.
  `.tazuna.json` lets any language/monorepo declare `verify`, `typecheck`, `typecheck_extensions`, and
  `worktree.include` behind the existing repo trust gate (`trust.rs`), `verify::new_type_errors` diffs
  `path:line[:col]: error` / ` - error` diagnostics across TypeScript, Rust, mypy, and pyright, and `diag`
  runs `cargo check --message-format=short` on `.rs` edits.

- 2026-12-31, every branch in the window (the user: "shouldn't it show all git branches?"; `src/changes/branch.rs`, `Branches.tsx`). It showed only the one the folder is on. Now a list, and a pick either switches the folder or starts a new branch in a folder of its
  own. git decides whether a switch goes through: nothing is stashed, forced or overwritten, ignored files included, and a refusal names the files. A folder of its own is made by the first message, so looking around leaves no folders behind. A branch switched since the
  last reply is told to the model once, in one line, and only then: nothing is added otherwise. The user's yes to a project covers its own branches; a new folder from a branch only the remote has asks again, as nobody here has read its settings. Not taken: deleting,
  renaming and merging branches (the terminal has them), and the list in the terminal and on the phone for now.
- 2026-12-31, an Outbox for each computer after the phone review. Switching computers used to send offline work to whichever connection was open. Bind the message and attachments to the selected computer at enqueue, and recover old unaddressed items by hand rather than guessing. Keep review about the whole repository and label the chat's own count separately. No broader CLI or desktop redesign in this update.
- 2026-12-31, models for single jobs, pictures first (the user: tazuna "all in one"). A model that draws, speaks or writes down cannot lead a conversation, so it is no choice in the model picker's list of chat models: it is picked once for its job, and
  the one you talk to calls it, or you do without it. Off until picked: 413 tokens a conversation while on, none while off. One tool, `make`, for all that follows (music, voices, video), so more kinds cost words, not tools. What is made lies in
  tazuna's own folder, not in the project: the user chooses first, and a project's git stays clean. A stop does not pretend: what a provider has begun is paid for, so it is kept when it comes. Prices are the providers' own lists; one that names none is
  asked about, then goes by what the last one cost. Not taken: a default model (the first test decides that), a gallery of all pictures (each stands in its chat), syncing them.
- 2027-01-01, speech to text as the next job (the user: "lets go and build it"). The same tool `make` with one more kind, so a chat pays for no new tool. What is spoken at the message box stands there to be read, never sent by itself. A recording's
  text goes to the agent inline up to 60,000 letters, a longer one with the file it is in. What a model does not say (times, who speaks) is not guessed. The microphone is tazuna's own window's alone; no provider's page and no page in the browser gets it. Not taken:
  live words while you speak (other models, another connection), a model on this computer (an app would grow by hundreds of MB), a suggested model before a test.
- 2026-12-31, `/build` with subagents on models of the user's choice (the user's idea and yes; `src/team.rs`). They want it as an option even where tests show no gain: a frontier model can lead while free ones work. Tests set what is suggested, not whether it exists.
  "One model" stays the default. One lead that plans, builds the base and checks, with up to three subagents beside it: item by item in fresh conversations (`/loop`'s way) lost clearly on both loops. On Claude they are Claude Code's own subagents; on any
  other model tazuna runs them as conversations of their own, answered over the channel the browser uses. Suggested where Claude leads: Haiku 5.5 reads, the lead's own model at low works, no reviewer (it found nothing in two rounds); elsewhere the lead's own model, so that no provider gets code nobody picked.
- 2026-12-31, Firecrawl as the second way to a page for the own loop (the user's idea and yes; `src/firecrawl.rs`), asked only when `fetch` falls short: turned away, empty without a browser, a PDF, too slow; and for a search when Exa does not
  answer, which 2026-11-22 left open. No key needed. Of 14 pages picked to be hard, `fetch` alone read 5 and both together 12. Not for Claude's own loop: 8 of 321 reads there since 2026-11-26 failed in a way it could mend, and
  it hands over whole pages where WebFetch gives an answer. Not their code (AGPL). A key counts only when saved in tazuna: one in the environment is a project's.
- 2026-12-31, Firecrawl says once what it is before it gets anything (the user's yes). It was on without a word: a page's address going to a company the user never heard of is theirs to allow, in a public tool all the more. A question that waits, not a line in
  passing: a line comes too late for the page it is about. In every mode, `full` too; runs that nobody watches do without until someone has said OK.
- 2026-12-31, `fetch` reads pages properly (`src/html.rs`), found by reading 599 addresses with it and with Firecrawl on the user's free credits (about 820; the pages stay on the Mac, out/webpages). Of 573 that exist: 496 before, 511 now, 564 with
  Firecrawl behind it. No indented code sample had come intact. Links stay their words only, as before: with their addresses a page is much longer. Exa stays first for searches (official site first in 40 of 46 against 37 of 50), Firecrawl second.
- 2026-12-31, no rewrite in Blood or Rattle (the user asked, then "maybe later"). The gains shown for such rewrites are over JavaScript; tazuna is native already, and claude's ~200 MB stay. Blood is pre-alpha with a memory checker that lets
  some faults through, its Windows support experimental, its own TLS unaudited; Rattle is unmaintained and builds for x86-64 Linux alone. Look again when Blood has Windows, an audited TLS and no known holes in its checker.
- 2026-12-31, Claude's chats can pause at 99% of the plan (the user, whose test runs and other chats share one plan: "tell the other current open chats to also pause at 99%, and continue once 5h or weekly goes back"). A switch, off by default: nobody expects a chat to stand still for hours unasked. A run waits in a `PreToolUse` hook, so between two steps, with no call to Claude under way, and in its subagents too; ending the run and starting it again would have lost the step and asked for a new message. All open chats read one small file, there only while a window is full, so they stop together and the hook costs one `test -f` otherwise. Tried with the real CLI (2.1.358, Haiku): a message and a step held and released, "go on now", a stop in the middle of the pause.
- 2026-12-31, tokens a second over the whole call (the user: Antseed's speed "is utter bullcrap", "is there a way for us to use the true tokens/second?"). Antseed divides the tokens by the time after the first one (its `service-performance.js`). In 2,026 of the user's own calls 36% of its speeds are over 300 and the highest is 147,250; over the whole call the fastest is 402 and the middle one 107. As an order of sellers its figure is worth nothing (rank correlation with the real one -0.02 over nine pairs of seller and model).
  Now: tokens over start to end, from the gateway's log of the user's calls, else rebuilt as TTFT plus tokens at the claimed speed, with the length of the seller's answers from the chain. Against 11 pairs with real times that is within 4% in the middle and 38% at worst. Calls under 150 tokens are left out: they are nearly all wait. One seller reports the same figures to the digit for 45 models, films and pictures among them; such reports are dropped, TTFT and success too.
- 2026-12-31, Antseed's sellers in a window of their own instead of a menu (the user: "basically all the data that antseed provides that is useful to choose between a model?", "create a standalone modal kind of like when opening settings"). Thirteen numbers a seller do not fit a menu. "Wait" is gone (the user: "un-AI jargon"): TTFT stands in its place. Use and trust come from antscan.co's documented GraphQL, all sellers of a model in one request: for DeepSeek V4.1 Flash 34 of 37 cache rates stand after 2.4 s, before it was 20 s and more. Free limits and what a stake adds are in the gateway's own list.
  The user's picture without data was our fault: in a chat of another computer the question went to the computer in front, which does not know the other's sellers, and the window blamed Antseed's explorer. The other computer is asked now, and one that is too old for it is named. Not built: the user's own stake beside a seller's steps (the gateway's console knows it).
- 2026-12-30, the own loop's summary keeps what the user typed word for word and gets more room (0.30.5; the user's question: isn't a longer summary far cheaper than what it loses?). It is: 1,000 tokens more cost $0.003 over the next 100 steps on GPT-6.3 Astra, 47k tokens read again $0.09. Reverses "the summary prompt needs no change" (2026-11-27), which looked at the outcome of short tasks, not at what a long chat still knows.
  When to compact stays as it is, at 90% of the window: a replay of real chats promised 26 to 35% less at 200k, a run of both side by side showed no saving over the three messages it got through and was cut short by its spending limit. Not proven, so not built.
- 2026-12-29, a model that hears listens for the ones that do not (the user's Claude: "What I can't do is listen to the result"). The browser's `listen` gives numbers and values, which tell a tone from a tone and not a jump from a fall. So a second model writes down what it hears, as a tool beside the
  browser's, `hear`. Off until the user picks who listens, as recordings go to a provider outside; then 233 tokens a conversation, and nothing while it is off. Which model is measured, not believed (`bench/hearing`): of nine ways to a model that takes sound three lost it on the way, and the model answered all
  the same. So a way is chosen by a test sound it has to describe, and what can be measured here (length, loudness, silence, clipping) is measured here and said beside it. Asked "it should fall, does it?" the listeners tended to agree; with what they hear written down first and the answer last, GPT-6.3 Astra
  contradicted 20 of 20 wrong assumptions and Gemini Helium 14, 10 before. Its money is said as a provider's on a plan too. Not done: a listener inside the model's own provider (none of Claude's hears), speech to text by itself (whisper needs a download of its own), music longer than three minutes in one go.
- 2026-12-29, Claude's cache is kept warm over a break, on by default (the user: "if it's a net positive by default, go ahead"). The one real loss in the user's own cache is a pause over the hour it lives.
  Their 253 Claude conversations of 40 days replayed at API prices with what is built (from 100k tokens, at 50 and 100 minutes, twice at most), the renewals for nothing counted: 3.6% less in the window, which ends an idle conversation's
  process when another is opened (220 renewals, 46 breaks saved, 90 for nothing), 3.4% at the least, 6.7% where every conversation stays open. The first replay took the last case for all of them. All of it comes from conversations of 16 messages and more; the shorter ones cost $1.06 together, and four in five never reach 100k. Open: whether a conversation left for another should be kept as well (42 more breaks). A third to eighth renewal adds at most one point. A renewal pays off below a fifth of what storing takes: at API prices it is a fortieth,
  on the plan's 5-hour meter a twelfth at most (40 renewals moved it by under 2 points; $22 of benchmark runs moved it by 9 with nothing else running).
  Two real chats of 225,700 tokens left open: renewed twice and picked up after 115 minutes, coming back cost $0.14 in all with 8 tokens stored; not renewed, after 75 minutes, $1.68.
  How: claude's side question over the control channel (`side_question`, 2.1.357) on the running process, no second process: it reads the whole cache, has no tools and leaves the conversation and its transcript alone. It does set off `SubagentStop` hooks, so not where there are any.
  Claude Code's own answer to the same loss is to summarise a conversation over 200k tokens after 54 idle minutes (since 2.1.290, in its terminal only: none of the 234 compactions in those 40 days, all under tazuna, came from it).
  A summary also saves on every later message, and loses detail; the renewal keeps everything. Not taken: a second `claude --resume --fork-session` (starts the project's MCP servers and hooks again), `get_usage` for the check (exact, but reads the whole history: 1.8 s of CPU).
- 2026-12-29, chats by their ID (the user: "wouldnt it make sense to mark chats with an ID so i can copy the ID so i can tell them to reference a particular chat?"). The box shows the title in the ID's place: with a chip above the text as well, one thing stood there twice,
  and whoever took the ID out lost the chip (the user, on the preview). What was said in the chat goes along once instead of only the tool to look it up: a model with the ID alone needed nine steps where it now needs four, and cannot see another project. A long chat
  goes by its outline (6,000 characters), not by the 16,000 a picked conversation gets: as many right answers at two thirds of the cost (`bench/earlier/named.py`). On four real chats that saving was gone at first: the model read whole messages of 30,000 characters before it looked for words. So `query` with `conversation` looks in that chat alone and shows the places, not the messages: a third cheaper than the full summary there too, a fifth cheaper than the outline alone. The tool's description says nothing of IDs, so a message without one costs nothing. Titles are kept in the
  run log with the message, so a list never has to look one up. Open: whether the outline also does for a picked conversation (`@`, Continue). There the point is to go on, not one fact, and the pointer missed 3 of 8 on real ones (2026-12-21), so it wants its own round.
- 2026-12-29: Antseed's $/answer is no measure of an agent's cost (9 tokens in, 400 out, nothing cached, $0.0002 a second of waiting: 78% of it is waiting in the middle), so the seller menu sorts by the wait instead and shows the score as a sum (the user could not tell what it was). Sellers are ranked at their own cache rate, public on antscan.co; a rate needs 20 calls averaging 10K tokens, and a seller without one is taken at the others' middle rate, or the unknown would come first.
- 2026-12-29, the pages and a terminal of another computer (the user: "would be great if we can get access to the browser AND CLI of the other connected PC"). Reverses a part of the 2026-12-28 decision, by which both stayed on the computer itself. A page is
  brought, not copied: each request goes over the sealed line the chats have, so what is seen is what is there now, a server's live connection works, and nothing listens on the other computer or has to be let through its firewall. Not taken: copying the
  folder (stale at the next change, and what a page asks for only shows when it runs), a link through Tailscale (not everybody has it), a public address for it (others could open it). "Only read" gives files of a chat's folder alone; what runs there can
  do things when asked, so it wants "Read and answer". The terminal has a yes of its own although an agent with that right can run commands too: it asks before risky ones, and a shell does not. Chats keep their turn: pages take only as much of
  the line as arrives without queueing. Open: seeing and steering the other computer's own Browser tab, which is a film and not a page; only if it is missed.
- 2026-12-29, the saving next to Claude Code is a one-off run's (the user's yes). `--run` writes the prompt cache for five minutes (1.25 x input), live sessions for an hour (2 x). Claude Code takes an hour on a subscription and five minutes on an API key.
  Round 0424 was all `--run` on a subscription. Its tokens priced at the hour's rate (`ranges.py`, "at one hour"): 11 to 14% less on Opus and 5% on Sonnet without agent files, 6 to 16% dearer with them. Both at five minutes (one-off runs on an API key):
  10 to 11% and 4% less, 7 to 15% dearer. The pages say "in one-off runs" and give the estimate beside it. Round 0240 measures it (`bench/realwork/round-0240`, rules first) and its figures become the main ones, also if they are smaller.
- 2026-12-29, what we say about Claude Code (an AI engineer's review, checked against round 0424's rows; the user's yes). The saving is given twice, 18 to 27% without a `CLAUDE.md` or `AGENTS.md` and 4 to 12% with one, because many projects have one and
  the repo profile there sends 7 to 20% more input than Claude Code. "Level" is said only where the whole 95% range is inside 0.75, "no worse" where it stays above -0.75 (`bench/realwork/round-0424/ranges.py`). The pages say that all tasks were used while
  building tazuna, and that the small memory is the own loop's. Next: a round on unseen tasks, half of them with agent files, rules written first and never tuned on; and where the repo profile's extra input comes from.
- 2026-12-28, what a folder may run by itself. A project's own checks ran in any folder, a stranger's just cloned included. Now they wait for one yes where tazuna is new; every folder it has worked in counts as said, and so does an empty
  one, so that nobody is asked about their own projects. Not put into the trust prompt: that one is for hooks, skills and servers, and most projects have none. Where a repository's git settings start programs, git is off rather than
  run with those settings overridden: a filter that encrypts would then let a commit through in the clear.
- 2026-12-28, `auto` asks before a command or an edit changes `~/.ssh`, tazuna's hooks file or a repository's Git hooks (the user, after the audit). It still writes anywhere else without a question, shell profiles included: agents do that
  often and on request, and a question one sees daily is answered without reading.
- 2026-12-28, releases are signed in a CI job of their own, for file and version, and `tazuna upgrade` takes nothing else. A Mac file built by hand goes through the same job, so no draft is published by hand any more.
- 2026-12-28, a turn's trees leave out files over 10 MB that git does not know: a copy of each state filled `.git` and held every message back. Undo names them and leaves them alone. A setting for the size was not built: nobody asked.
- 2026-12-28, sound in the browser (the user: "does the browser agent use also include audio? if not, can we please have this?"). Until now it only found and saved the sound files a page names. Now `listen`, one more action of the same tool. Claude takes
  no sound in, nor do most models agents run on, and a recording to a second model would cost money and lose the values. So the page itself tells: a script of ours goes in before the page's own, follows what is played (files, what scripts make, players, frames of
  the same site) and says it in the page's own numbers. That is exact and costs a few hundred tokens. The files are the page's, byte for byte; only what a script makes is recorded. Left out: what a site protects against copying, calls and the microphone.
  Nothing is followed unless the agent asked to listen. For the user a speaker in the address bar and a player for sounds, since a browser that plays needs an off switch.
  Frames of other sites were heard too at first, each telling the page around it. A review before the release showed that a page could ask in tazuna's place, and read what was typed into a card form in it. Now such a frame has nothing of ours in it and is only named;
  the agent opens it as a page of its own. What a page answers is taken as a stranger's word: checked for its shape, its size and its kind.
- 2026-12-28, the chats of other computers are shown, not synced (0.22.0, [docs/COMPUTERS.md](docs/COMPUTERS.md)). A chat works on files, keys and models of one computer; a copy on another would be a second truth with none of them, and would need
  rules for two that go on differently. So it stays where it is and the other computer draws it, on the phone's way and seal. Its yes is one of its own, given on the computer whose chats they are after comparing a number: being linked for usage
  shows nothing. The other computer may do what a phone may, and undo, edit, rename; not what changes the computer itself. In the terminal a chat from there takes the screen, and the terminal's own goes on behind it (the user was not sure how it
  should be there): one view and one set of keys, no second layout.
- 2026-12-28: Antseed's expected cost per answer is an optional seller order, not a token price. It accounts for waiting and failures; the cache-weighted agent call stays the default. A pin fixes the seller, so only Any seller or a missing limit needs the conservative model window.
- 2026-12-28, review 56 (0.20.0, terminal, window and phone): the user took the first four of its fixes. Two change a rule. Whose a file is no longer goes by time alone: each conversation notes what its tools can have written, and
  Undo touches only what is this one's for sure (it had deleted another conversation's file). And a destructive command is asked about each time in every mode that asks, with its reason, as auto did.
- 2026-12-28, how the browser is built. The page is made through wry itself, not as a child view of Tauri's: those are "unstable", take the window's shortcuts from every page and give a page a way to the app's commands. No browser-use and no
  Playwright (each brings a browser or a server of its own, and tens of tools): one tool, `browser`, several actions in a call, the page as numbered text, later only what changed. Claude gets it over the `claude` CLI's own channel for tools of
  the program that started it, so no server and no port. Against both, ten jobs, one run each, Opus 5.6 low: $0.65, $1.30, $1.52, all ten done by each; the browser part alone about 40% cheaper than Playwright and 10% than browser-use, the rest is
  the smaller prompt. Driving the installed Chrome, the way back had ours been clearly worse, is not needed.
- 2026-12-28, frames of other sites and what is drawn by script are pressed at a point of a picture, not read: reading such a frame wants a way of its own on each of the three engines, and helps with no drawing. On a site
  each such press is asked about (tazuna cannot say what the button does), with one yes for all in that frame. Opus 5.6 low did a consent wall and a map at the first try, 9 s and $0.06 to $0.08 each.
- 2026-12-28, pages one has left are not kept in memory for a quicker way back (WebKit's default, the last two whole, 200 MB after three pages): footprint is the first goal, and "back" loads the page again in under a second.
- 2026-12-28, several sites in the browser: a row that leads back to each, no pages side by side, since each open page holds memory of its own. Told to try out three sites, a model had opened two in the tab and the third only in a browser it
  started from the shell. A sentence about that in every conversation changed nothing (Opus 5.6 low opened every named site without it, 8 of 8 runs; a free model went to its own browser in 2 of 4 runs with and without), and one that named sites
  sent a question about prices to the browser. So no conversation pays for a sentence: the command itself is held back, once, when it starts a browser on a site that is not this computer's, and the model is told of the tab. Whoever needs the
  command runs it again. A browser on this computer's own pages, as a project's tests start one, is never held back.
- 2026-12-27, the order from here (the user's yes): usage sync goes out as 0.19.0, then a browser in the work panel, then the chats of other computers. The browser is the tab picked on 2026-11-29 (v14, S3 a), with one thing turned
  round: the agent drives it too (the user: "the agent should also be able to control it"), in the one tab the user sees and can take over. It keeps sign-ins of its own, asks once for each new site and before anything is sent,
  bought or deleted, and reads a page as short text, a picture only where it needs one; its tokens are measured against browser-use. First a test whether the system's own web view can be driven well enough, and where signing in
  is refused; then a preview to click through. X's developer rules answer browser automation with a suspended account, so nothing of ours suggests it there.
- 2026-12-27, 0.19.0 goes out with new accounts closed: everybody gets `/sync`, so the server tells a computer that links (`closed`) and the sign-in page has it from its build (`OPEN`). Opening them later needs no new tazuna.
- 2026-12-26, a license of tazuna's own: free to use, at work too, the code there to read, all other rights kept (the user: not open source yet). Until now there was none, so nobody had a clear right even to use it, and the
  desktop app's `Cargo.toml` said MIT by mistake. MIT, Apache 2.0 or the FSL can still follow; none of them can be taken back for a version that is out. The downloads carry LICENSE and THIRD-PARTY-LICENSES.txt, which
  `desktop/scripts/credits.mjs` writes from what is built (`release.sh` checks it). Open: OpenAI's guide describes the ChatGPT sign-in as one for "open-source and locally hosted apps"; its terms don't ask for a license.
- 2026-12-25, a chat's reply that opens with "past my training, so I don't know" is a hand-off as well (the user: other harnesses "wouldve searched about it directly", people "might think tazuna is dumber because of this chat mode"). By its wording,
  since the prompt's line already asks for it and a longer one made ordinary answers shorter (0.1.194). Free to check: 2 of 3,155 recorded answers caught, both rightly, 0 of 1,123 ordinary ones. Tools in the chat itself stay out: measured no better, and dearer (0.1.123).
- 2026-12-25, 0.18.0 comes without a relay: phones go through the user's own Tailscale, and `phone.tazuna.fyi` serves the author's computers alone (the user's yes). Reason: a relay open to everybody is a public service, and in Germany
  that needs a name and a postal address on it, which the user is not sure about. What it costs: a first setup of three steps in another app, shown one after the other. What it gains: nothing of ours in between, and the page from
  the user's own computer. A relay can be set (`tazuna phone relay`), so ours can be switched on for all with one line once an address is published.
- 2026-12-25, each part of tazuna online has an address of its own: `tazuna.fyi` the public page, `app.tazuna.fyi` what one signs in to, `phone.tazuna.fyi` the phone's page and relay (the user's idea for the app:
  clearer, and it can grow into a whole web app). A browser keeps addresses apart, so a fault in the public page cannot reach the key and the numbers the app keeps there. The phone moves before its first release:
  a phone belongs to the address it was connected at. Chats in the web app would come through the same relay and be connected on their own, since signing in shows numbers and a chat steers a computer.
- 2026-12-26: a run that commits its work is checked like any other, and the final check leaves more of what failed before alone. A review turn against the request was tried for a better place on the Harness
  Leaderboard and dropped (table above). One of the eleven tasks lost there, eicrud, cannot be passed on our machines: its MongoDB stops with "too many open files" in every run, old and new build alike.
- 2026-12-26: the own loop takes a message in at its next step instead of after the whole run, as Claude Code and pi do (0.17.1: tokens
  -29% on DeepSeek 1214 and -42% on Muse Ember 1.1, quality level). It reaches the terminal; the window keeps its queue with Send now
  (the user's choice, 0.1.115).
- 2026-12-25, design review 55 (0.16.1 in the terminal and the window beside opencode, T3 Code, Claude Code, Codex, pi, omp and kilo): the user took the whole list, 8 bugs, 4 ideas,
  6 things to add and 7 to remove ([what came of each](docs/UI-UX-ROADMAP.md#review-55-beside-seven-harnesses-2026-12-24-to-12-25)). Where it changes a direction:
  - **Review commits, pushes and opens the pull request.** Until now it stopped at staging (review 34: "makes no commits"), so one checked every piece here and then went to a terminal to
    finish. The core does the steps with git and `gh`, no model needed; the words are typed, or written by a model when asked. What goes in is what was on screen: if a file moved since,
    nothing is written and the box says so. Nothing is pushed unless the sentence on the button's side says so, and the last choice is kept per folder.
  - **Closing asks while something runs, and ⌘W closes what is on top.** The red button, ⌘W, ⌘Q and the Dock's Quit ended every reply and terminal without a word, and in the apps people come
    from ⌘W closes a tab. The question names what would stop and can wait for it. Nothing asks when nothing runs.
  - **The dark theme is ink, not brown.** The grounds of 2026-11-21 (#211f1b under the text) read as olive beside every other window's dark. Now #171613, near black with a trace of warmth,
    each text level still at 4.5:1 or more on every ground it stands on, and the same ink in the terminal. Light is unchanged.
  - **Less is said twice.** No stripe on your messages, no row for a thought of a few words, no time under a second, no chip that repeats the pill beside it. In return a step says what it did:
    the lines an edit changed, how many tests passed. The title comes into the header once your first message has scrolled away.
  - **The start page says what will happen in one sentence** ("In api-gateway on main, with Opus 5.6, high. It asks before risky commands."), as an automation does. Four pills left it to
    the reader how project, model and rights belong together, and the rights are what one has to know before Enter.
  - **The terminal stands under the conversation.** In the work panel's 300 px it was 33 characters wide and every line of a test run broke. The panel is still one click away.
  - **A receipt can be shared as a picture.** An honest receipt per answer is what no other harness here has, and until now nobody else could see one. Made in the window, sent nowhere: it is
    copied or saved, and your own words stay off it until you pick them.
  - **A free model that keeps being refused offers another free one**, from its second try on: one tried 13 times in 75 seconds and never offered any. One press, never by itself, never a paid
    one, since a provider is never changed for the user (review 27's rule).
  - **"How the runs went" is off the usage page.** It was there to tune tazuna, and its user can do nothing with it. `bench/realuse.py` prints the same numbers.
  - **A conversation keeps its permission mode**, as it keeps its model: one left in Plan was in Auto, which writes files, after a look at another one. Full access does not come back by
    itself on another day, only while the window still shows it: that right is given where it is used.
  - **A tick is a claim.** It stands only where the exit code or the program's own last words say so. Where a pipe hides both, the tick is grey: "unknown" is said, not guessed.
- 2026-12-25, the final check of the own loop reaches further in Go again, narrower than what was ruled out on 2026-11-30 (up to eight packages: +73% time, no gain). Reason: in 6 of 83 saved own-loop
  runs a test was broken in a package the check had not run, and it had said "verified"; runs on Claude: 0 of 99, so theirs stays as it was. Now the two packages that use the most changed ones, two
  minutes for everything, a failure only if it repeats and is new. It is a net, not a gain in quality on every task: numbers and limits in CHANGELOG 0.16.7. Not built: the same for Rust, Python and
  TypeScript (cargo and pytest run the whole project's tests already, a JavaScript workspace's are the model's to run).
- 2026-12-25, sign-in and usage from all computers, built (`accounts/`, `src/sync/`, `desktop/site/you/`; [docs/SYNC.md](docs/SYNC.md); not online). The user wants the Mac's and the PC's numbers together, so "Sign in" stays in
  the website's first release, on tazuna.fyi. First version: usage alone. Settings, automations and chats would each need rules for two computers that change the same thing; they come when wanted, and are not shown before.
  The server holds what it cannot read: the account's key is made in the browser and locked by the passkey itself (WebAuthn's PRF) and by six words. Not taken: email or a code by mail (a mail service, and something to leak); a
  password (to be guessed, and it would have to open the numbers too); signing in with GitHub (who you are, for numbers that need no name). Where a passkey has no such secret (Windows 10, some password managers), the six words come
  first. Two buttons at the door, not one, so that nobody makes a second account by accident. Linking takes the phone's exchange as it is, the browser in the phone's part: no new cryptography.
  One record per computer and UTC day, sent again when it changed: a send is one request, a busy computer makes about a hundred a day, and the free plan carries a hundred thousand. Accounts are kept in the EU, which has to be
  chosen before there is one. `ACCOUNTS` is 1 at first: only the user, until it was tried between the two computers.
  A security review of its own found what the first build missed, all of it fixed the same day. The heaviest: the computer took the account's key from whoever knew the code, and a server that turned bad can work a code out. So the
  number is confirmed on both sides now, one more key press for the user, and a code answers six first words at most. Sign-up needs an invitation until it is open, and what one account or address can use up of the free plan is bounded.
- 2026-12-24, the website, a preview (`desktop/site/`, `npm run site`; nothing online). Two parts in one build: a public page that needs no script to be read, and what is behind the sign-in. It is made for everyone, but the
  sign-in is switched on only for the user at first (the user's yes). Signing in is a passkey: no email and no password means nothing to leak and nobody to write to; a computer is linked with `/sync` and a number both sides show, as
  with the phone. What a computer sends is one row per hour, model and way of paying, sealed before it leaves; API keys never leave, chats and automations are off until switched on. Costs a plan covered and costs paid are two
  numbers everywhere, never one sum. The page says what it weighs, measured at the build, and loads nothing from anybody else.
  Second draft the same evening (the user: the first "didn't wow me", the blue "quite ugly as the main page color", towards Vercel, dark first). Looked at sixteen sites in dark (Vercel, Linear, Amp, Conductor, OMP, OpenCode,
  Rare UI and others): what carries them is one thing of their own that is alive, not a component library. Taken: black, Geist, no colour but amber for money paid, and the reins themselves, some 700 threads in WebGL2 without a
  library (`silk.ts`), which can be pulled, tie the three places together and become the memory chart, one thread for one MiB. shadcn/ui and Rare UI not taken: React and Tailwind for a look that is plain CSS here; to be
  looked at again when the signed-in part needs real dialogs and menus. Measured on the Mac: 60 frames a second at 2 to 3% of a core for script, about 2 ms of drawing a frame, nothing drawn where no thread is in view, one still
  picture with reduced motion, a picture and plain bars without WebGL. The site leaves the app's paper and ink on purpose; DESIGN.md stays the app's.
  Third draft the same night (the user: "waay better", "really like the design"; threads as the chart were too much; try tazuna's own dark; the icon white on black; say more about why tazuna). The ground is the window's own
  dark (`--canvas` and its neighbours), with black kept behind a switch in the preview only, to compare. The threads stay behind the first screen, the device and the end. Memory is now counted in tazuna's icon: the
  mark, built from small ones, comes apart into a pile for each tool, one tile for each tazuna that would fit (painted area checked against the numbers, both systems). What tazuna does better comes before what it is: the
  first screen carries three numbers, then cost against Claude Code, then the own loops (each of the 816 hidden tests of 0.4.24's round a dot, and the round of 2026-12-24 against OMP and pi), then memory, then
  "Coming from ...?", one table for each of six tools, which says "is ahead" where another one is. Two limits the page states: the Go tasks, where OMP was first, and that the newest round came out level in quality;
  only its cost against OMP counts as different by its rules (36% in total, 28% with each task the same). That round's rows (1c584e8d) have to be on main before the site goes online, or its link shows nothing.
  The public page is 158 KB (151 before); 60 frames a second, 1 to 2% of a core, nothing drawn at rest over the numbers.
  Fourth draft the same night (the user: "already quite nicely animated", but the first screen does not show a coding harness, what tazuna is for comes after all the benchmarks, the three numbers are "plain white" and mean
  nothing, and the install tabs should be a dropdown that knows the system). The first screen is now a terminal: a recording of the real tazuna (`film.mjs`, `film.py`, 5 KB packed; the model's words are scripted, the tools,
  tests and git are real) that stops at its own question before `git push --force-with-lease` and waits for the visitor, who allows or declines (y and n work too) and sees what really happened then. Scrolling keeps that device and
  turns it into the window and the phone, so the opening and "Three places" are one scene. Order: opening, places, features, then cost, tests, memory, "Coming from ...?". Green means tazuna is better, amber that somebody else is
  ahead, grey level; each of the three numbers has a small picture of what it means. One dropdown for the system, found out from the browser, sets the command and the app's own button together; a phone offers to send the page
  to the computer instead. The mark in place of the threads was not taken: the memory section already is built from it. The black ground and its switch are gone. Looked at for this: Claude Code, T3 Code, Empryo, Freehand, Zed,
  Kilo, Emdash, Goose, Cline, Charm, Codex's docs, beside the earlier pi, OMP, OpenCode, Conductor, Warp, Factory, Amp and Cursor (the second draft's list had no usable picture of Claude Code or Codex; Codex's product page
  never opened, it stops automated browsers). The strong ones show the product running on the first screen; none seen lets the visitor answer the agent. The page is 160 KB, 60 frames a second, up to 5.5% of a core.
  Fifth draft, 2026-12-25 (the user, in twenty points: sell more and say it shorter, "up to" instead of a range, the own loop beside Claude Code everywhere, Windows too, both terminal views, and a part of its own for the desktop
  app: "its too pretty to not contain it"). The headline's last word starts as the mark, drawn square by square, and opens to "reins" by itself; a click plays it again and says what the name means. The terminal has a part of its own:
  one piece of work recorded in Zen and in Cockpit (`views.mjs`, 12 KB packed), lying on each other with a seam to pull. The desktop app has one too, with five of its views (`window.mjs`). "Three places" is one picture of three
  devices now, not the first screen again. Costs show the own loop as well (up to 36% less than OMP, the lowest bill of five over 84 runs), memory and "Coming from ...?" show each system, and any difference in tests says who is
  ahead, also when it is the other tool. Two things the fourth draft said were wrong: Codex and tazuna did run the same model (October, two models, one won by each), and OpenCode's token counts were right, our parser was not
  (CHANGELOG, 0.4.24). Not taken: "It reverts" for the checks, since a broken test goes back to the model and nothing is undone. The page is 386 KB with the window's five pictures, 60 frames a second, up to 5.8% of a core.
- 2026-12-24, the phone (the user: "SSH … I can use the tazuna session on my PC via my phone", from any network). Not SSH: a phone's terminal shows the whole screen in 40 columns, an iPhone drops the connection
  as soon as the app is left, and nothing could notify. Taken: a web page made for a phone, since it needs no store and no yearly fee, works on both systems and can notify; an app can still wrap it later. It meets the computer at a relay
  of ours, as neither can be reached from outside, and everything is sealed between the two; the user's own Tailscale is the second way. The sealing uses only what each phone's browser and `ring` have already,
  no library added. The relay stores no conversation, account or key, so the website's sign-in stays a decision of its own.
  An independent security review found eleven things before anything went out. The one that changed the design: whoever runs the relay's site could change the page. So with Tailscale the page comes out of the
  installed tazuna (269 kB more binary), and Settings says where the page comes from in each way. No tokens are spent on any of it.
- 2026-12-24, the phone's page begins below an iPhone's clock, no longer behind it (the user's screenshots: the computer's name blurred, 62 points left empty at the bottom). iOS 27 cuts a page behind the clock short and lets nothing be drawn
  in what is left (WebKit bug 313800); the page has one color there anyway, so nothing is lost. Whoever added it before adds it again once.
- 2026-12-24, pictures, diagrams and tables in answers (the user asked whether tazuna should show what chatgpt.com does). Taken: what helps with code. Pictures where the answer names
  them, Mermaid's six kinds that fit code, tables that sort, copy and turn into bars. Left out: shopping carts, badges as decoration, and pictures from the web that load by themselves,
  since a picture's address can carry out what the agent has read, and tells its server that you read the answer. They wait for a click, with the whole address shown. The size was
  picked from how others do it: as wide as the column, at most 400 px high, never enlarged. Only the desktop window does this; the terminal keeps its text.
  Mermaid is the slim package with those six kinds, read with the first diagram: the window's own code grows by 20 kB (909.7 to 930.3), Mermaid's 292 kB wait. Ready in 136 ms against 134 and 6.20 MB of memory
  against 6.06 (medians of 12), the download 0.4 MB larger. A drawing is a picture, so nothing in it runs or loads. The agent is told in one sentence of about 95 tokens (cached), in the window alone: never in the terminal, `--run` or a benchmark.
  Measured the same day (bench/drawings: 8 questions on a small shop service, 72 runs, all answers right): with the sentence every answer a diagram helps had one (15 of 15, without it 0 of 12), every chart asked for was
  shown in place (5 of 5; without it 0 of 4, and Opus opened the browser instead), and none of the 20 on a yes or no, a place, a fix or a list drew anything. Opus 5.6 low, mean of 24 each: $0.128 with it, $0.139 without,
  nearly all of it the chart question ($0.112 against $0.114 without that one); answers as long. What models draw is larger than the samples the layout was made with: a sequence between seven parts was 1,706 px wide, half of it out of the column, so a wide one is drawn closer with its messages in lines
  (885 px, in sight whole), and a schema's cells are closer (1,308 to 1,004 px high). Released as 0.16.0 at the user's word. Later, if wanted: status cards from real data (a pull request, checks) and an explicit `/image`.
- 2026-12-24, 0.14.0 goes out at the user's word, after they had clicked through the page on example data. A minor: it starts work without being asked.
- 2026-12-24, automations: what a run may do with nobody there goes by a list of what is known to only read, no longer by a list of what is known to change something. A
  deny-list lets through whatever it does not know: of 23,956 commands agents had run on one machine, 2,234 edited files with a script typed on the command line, and all of them
  passed. An unknown command is now left out and listed on the run, which costs a run at worst; the other way round it cost files. Every call of such a run goes to the same
  judge on both engines, since a project's own Claude settings could allow a write before tazuna was asked. No sandbox yet: only macOS has one here (review mode), and tests need to write.
- 2026-12-24, automations: a run drives a core of its own exactly as the window does (`tazuna app-server` with the ops of a typed message), not `--run`, which works with other
  prompts and rules. So quality, cost and record are those of a typed message, and a run is a conversation one can go on with. Decided for the unattended case: no question
  waits, what may not be done is left out and listed; reading alone is the default; the check whether a run is worth it asks no model; a used-up plan waits for its reset.
  With tazuna closed the system starts it for the one run, no background process of ours; that is a switch and starts off, since it adds an entry to the user's system.
  Others looked at: Claude Desktop, Codex and Cline schedule prompts too; in their docs none checks for free first whether there is anything to do.
- 2026-12-24, 0.13.0 goes out at the user's word: finding earlier conversations, packed recordings and the Windows git change. A minor, as older versions cannot read a packed recording.
- 2026-12-24, four features the user asked for, in this order: finding earlier conversations, automations (prompts on a schedule), the phone with a way to this computer
  from any network, the website with sign-in and synced stats and settings. The first needs no server and serves the token goal; the phone and the website each need a
  relay or a server, so they come after what works on one machine. Pulled forward from the website: each run's log row names its machine (a random number kept in the data
  folder, sent nowhere), so that runs logged from now on can be added up across machines later. For all of them: the user wants the design led as a designer would, output
  quality first and lossless, and the cost and tokens as low as that allows.
- 2026-12-24: the agent can look up a project's earlier conversations by itself, reversing 2026-12-07's "no search tool over past conversations yet: only if picking one
  turns out not to be enough". It is not enough where the user only says "do you remember yesterday": the agent then dug through claude's transcripts, which hold the
  Claude path alone and go after 30 days. What stays from 2026-12-07: nothing of an earlier conversation is in a prompt until the agent asks, no memory file, no database.
  bench/earlier, 15 runs an arm on Opus 5.6 at low: both arms right every time, 21 s against 59 with the digging, $0.117 against $0.125; unused it costs 11 to 21 tokens
  of 21,200. Two things the bench caught: Opus 5.6 called `mcp__lane__earlier` in 3 of 5 runs, so the server in repo sessions is `tazuna_history` now (0 of 15), and
  claude loads the tool's description only on use, so its name has to say what it is for. Open: a paid model on the own loop (checked offline only).
- 2026-12-24: the final check tells old failures from new ones in Rust and Python too, no longer in Go alone. All four runs on `just` and `black` (a trial of the loop study) had been sent back,
  five fix rounds, none with anything to repair: 11% of their cost, 26% of their time, and two rewrote a test that had nothing to do with the task. Now a failing test also runs on the last commit, in a
  folder of its own; it is excused only if it fails there for the same reason, and then the whole suite runs, since cargo and `pytest -x` stop early. The project's own `.venv` comes before the machine's
  Python and `uv run`, and a download that fails is "can't run here", not a failure. JavaScript stays as it is: every package has another runner. Go does not compare the reasons yet.
- 2026-12-24: `--run` starts as sessions do, on Opus 5.6 at low, and without the Haiku workers that Opus 5.5 leads there by default. Nine Go tasks at low and at medium
  (the loop study): with them the bill is 2% smaller with each task counted the same and 11% larger in total, the judge 0.32 higher (within noise), and a
  run takes twice as long. On lazygit and Traefik they are 13 to 77% dearer: a worker's prompt grows past 100,000 tokens, where Haiku 5.5 costs five times as much. On Opus 5.5
  they stay (-32 to -37%). Medium was tried for runs, which nobody watches (the user): without workers +0.31 on Go, then 48 runs on eight tasks in Rust, Python and TypeScript, three a
  cell: low 8.15, medium 8.02, every run passes everything, medium 18% dearer. Over all 17 tasks medium is 0.10 ahead [-0.26, +0.48]. So low (the user), as in sessions. Out as 0.15.0 at the user's word, a minor: scripts
  that call `--run` get another model.
- 2026-12-24: recordings older than a week are kept as gzip, lossless. gzip and not zstd (6.9x at best against 5.3x on a sample): the code for it is in the binary already,
  and any machine can open the files without tazuna.
- 2026-12-23, 0.12.0: sessions start on Opus 5.6 at low (the user), no longer on Opus 5.5 at medium. Low stayed inside the judge's noise of medium on three kinds of
  task for 6 to 25% less; it is behind on small Go fixes (-0.62). A picked level still wins, one nobody picked no longer follows to another model. `--run` stays
  on Opus 5.5 at medium: its Haiku workers were never measured with 5.6. That pair, and whether Opus 5.5 at low holds (it lost in 0.1.47, not in 0.4.24), are open.
- 2026-12-23, 0.11.0 goes out at the user's word, with everything since 0.10.0's roadmap groups. A minor: Esc, `/exit`, `--run` and the lists' mouse mean something else than before. Kept as decided:
  after Esc "go on" knows the steps, which costs their input again; full access is not carried into the desktop app by `/desktop`; edited files are replaced whole, so a crash leaves
  no half a file, at the price of their Finder tags. In the same release: Auto-compact on Claude sets Claude's default window of 400K beside its percentage, as the percentage alone counts from 1M; and
  a reply that spends its output limit on thinking ends the run, as the same request again would do the same.
- 2026-12-23, review 49 (the user's answers to Sign-off): SubRouter's figure was tried on the real account, two short runs, $0.0002 together. The account books
  a call up to 5.3 s after it ended, so the figure read at "Done" missed the last call and had held "Done" up by 1.3 s. A run now ends at once as "at least", and
  the engine reads on beside whatever comes next until two readings two seconds apart agree, six seconds or more after the last call (15 s at most). A run that begins before that
  takes over what was not booked yet: every dollar is counted once, and only the split between the two stays open. An engine that is replaced meanwhile (a
  model switch, a new conversation) lives on for the seconds it needs. The run log's line is corrected in place, at
  its length, so a run stays one line and no other window takes it for a new turn. Ruled out: a longer wait before "Done", and holding the line back. Not solved: two tazuna processes
  on one account at the same moment count each other's calls, as any program there does; the receipt says that the figure is the account's.
  `--run` hands a task to a stronger model only when told to (`--escalate`): it spent plan or money on a model nobody had picked, and every bench that
  wants it already says so. The desktop app's oldest macOS is 13.3, what its page needs.
- 2026-12-23, review 48 (Sign-off): what can no longer change in a conversation is worked out once. The terminal keeps the rows of finished blocks and draws the
  live end; the window's core sends from the first block that changed. The list of blocks notes every change itself, so nobody has to remember to. Debug
  builds compare what was kept with a fresh render at every frame, so every test and every rig checks it. Ruled out: a shorter history on screen, and a slower
  frame rate for long conversations; both would have hidden the cost, not removed it. A cache in the window's page was tried twice and brought nothing.
- 2026-12-23, review 47 (S5): a failed turn carries what would set it right (a key, a sign-in, Claude's sign-in, a balance) from the core, so the window
  and the terminal offer the same way out and neither reads it out of the words. The provider's own message always stays beside tazuna's: ours can be wrong
  about the cause, theirs is what support asks for. No status page is asked and nothing is switched by itself.
- 2026-12-23, review 46 (S4): what a run has done is on disk after each step. Only the step's own messages are added, to a file beside the history that the
  next full save clears: writing all of it each time, the first try, cost 64 ms a step at 1.4 MB of history on a busy disk. An unanswered message goes back into the
  terminal's box and is never sent again by itself (it may cost money, and hours may have passed); the desktop app has Retry in its
  place. Files are written beside and renamed, except where that would change what they are: hard links, another owner, a folder that takes no new file.
- 2026-12-23, review 45 (S3): one conversation has one history, whichever windows it is open in. No server and no lock: the run log and the names in
  `open/` already say who ran what, so an idle conversation looks at the log's length and that folder once a second (too little to
  measure) and reads itself again when another process's turn has ended there. A message is refused, and kept in the box, while the other window works;
  running both would fork the history. The hand-off carries folder, mode, model and effort, but never full access: that is chosen where it is used. The
  model picked is kept with the conversation, not only with the run that used it.
- 2026-12-23, review 44 (S1): one report per message: its files (from git and the times its tools ran, so a command's too), tazuna's
  checks, and the sum of its fix rounds under the last one. An unfixed failure is the status, not "done". What a run on
  SubRouter cost is what its account was charged between the run's start and end, taken only when the run's own tokens can explain it
  between the cheapest and the dearest provider's price; else the figure is a floor and says so ("≥"). SubRouter names no provider and
  no price in a reply or a header (its documentation, 2026-12-23); its request log would, and nothing there says how to read that with a key. Not tried
  against a real account: only against a stand-in of its shape. No estimate from an average price: it would be wrong both ways.
- 2026-12-23, review 43 (C6): a stop is a stop: no later step of the reply starts, on either loop. What a stopped run had done stays in
  the own loop's history, closed with a line that says the user stopped there. This narrows the rule of 2026-12-01 (#76, a small
  model answered the stopped message): only a message stopped before any step is dropped now, since "go on" needs the rest. It is a
  commit of its own, to be undone alone if a small model trips over it again. Claude's own retries are shown as the own
  loop's are. A reply that ends without its API's end is asked for once more, then believed. A message typed during a turn is
  drawn where the agent took it, not where it was typed. No estimate of how long a wait will be, and no automatic change of model.
- 2026-12-23, review 42 (C5): a key is what the keyboard meant, whatever the terminal makes of it (`as_meant`): by words with Option or
  Ctrl, and a shortcut that isn't ours types nothing. What the box doesn't show, it counts, beside the key that opens an editor; the
  box doesn't grow for a paste. A long message keeps its end in the conversation, where the question is. An image is one name, one
  step and one ⌫. An image that can't go is said, never silently a path. `/vim` has the common commands of normal mode and no
  others: no visual mode, no registers, no search. A key it doesn't know changes nothing.
- 2026-12-23, review 41 (C4): in the terminal's lists a click marks a row and a click on the marked one takes it, as Enter would,
  so a slip onto another row only marks that; `/rewind` is left to Enter. One model's providers stand together under its name, the
  one in use first, then those that can run, then the list's own order: no "cheapest" or "best" mark, the prices are there. Under
  70 columns one pane at a time, not two that are both too narrow. What a step costs and who sees the code are never what a small
  window leaves out. A key is asked about before it is kept, by the same code as the window's.
- 2026-12-22: the PC benchmarks move to the newest versions on all three machines, Windows first, then the Mac and Linux
  again (the user). Replaces 2026-12-15's v0.4.9 reference for the machines still to come: a first Windows baseline on an
  old release would be out of date from the start. One version list for the three, tazuna 0.9.0 and the other CLIs as of
  this date, fixed until the last machine is done; the 0.4.24 tables stay as history and are not set beside Windows.
- 2026-12-22, review 40 (C3): Cockpit's figures are one column, not six boxes. A part shows once it has something to say, below those
  that are there, so nothing moves; that is why the cost stands second, and why spare rows stay empty. When rows are short, a fixed
  order says what gives way: the lists, then the chart, never the figures; a list that is cut says by how much. No other
  dashboard for wide windows: the column grows to 56 and the text keeps its reading width. A cache miss is a cache that was lost:
  no call in flight, no stopped one, no compaction. A tool's time starts when its call is complete.
- 2026-12-22, review 39 (C2): nothing is asked about that can't be read whole first; a question's box stays small, and says that the rest
  is above. The transcript keeps the line you read, and follows only its end. A table whose words would be cut is no table any more but a
  block for each row, not a table to scroll sideways. A run of steps opens as a run. `/diff` asks git the way the window's Review does
  (`changes.rs`), so there is one answer to what changed. A plain mode for screen readers, one that only adds lines, is a
  feature of its own and not built; what a redrawn screen can do is done: the terminal's cursor stands where one types, and a
  screen that stands still is silent.
- 2026-12-22, review 38 (C1): the terminal names a model only where one can run. What is missing is said once, in the
  welcome, in the window's words, with the ways to get it; no carousel, no wizard, no new command. A message is held only
  where tazuna knows that nothing can take it (`claude auth status` answers yes for API keys, key helpers, Bedrock and
  Vertex as well), and goes by itself only on the Enter that asked. What becomes ready is looked for when the terminal comes
  to the front and on that Enter, not by polling. A provider that is ready is named, never started: a paid model stays the
  user's choice. tazuna does not run `claude auth login` itself. The mark stands on the edge that the header, the rule and
  the prompt share; one column in was near it and on nothing, centred was away from where one types.
- 2026-12-22, review 37 (D9): motion says what moved and where it went, nothing else. A slide starts where the row is on
  screen, not where the last one would have ended. What closes fades by one mechanism (`data-fades`, lib/chrome.ts), what
  opens under an answer takes the time its steps take to fold. Sweeps are drawn 20 times a second, not 60, and all of it
  stands still under a dialog. The working mark keeps its own motion (drawing it in steps saved nothing), and so do the
  looks the user chose. No motion library, no new animation for its own sake. Movement is measured in the frame, after
  the page's own corrections: read a moment later, a busy machine shows places that were never painted.
- 2026-12-22, review 36 (D8): a setting reads as saved only when the core's own answer carries it, by one mechanism for all
  of them; a file of the user's that does not parse is named and never written over. A key is sent once to its provider's
  free list before it is saved, and only a clear no refuses it: no answer, or an answer that says nothing of the key, saves
  it. No paid request to test a key, and none on opening Settings. Taking off a server or a plugin has Undo and no
  question; a key has a question, since tazuna keeps no copy to bring back. "Any provider" stays one conversation's: it is
  said, not widened. Routing off is remembered like the other settings; `/route` in the terminal stays that session's.
- 2026-12-22, review 35 (D7): a key answers a question of tazuna's only where it can be seen, checked at the key press on
  the page itself, not by a list of what may cover it: "y" over Review allowed a push behind it. A shell's end is said only
  when a signal ended it or nothing was typed: its exit code alone is often the last command's. Force stop is offered after
  Stop had no effect, never first, and kills the job, not the shell. The terminal's colours come to 4.5:1 through xterm's
  own setting, no palette of ours for 256 colours. A pull request is asked for again only while its checks run and it is in
  sight: no polling in the background.
- 2026-12-22, review 34 (D6): the core answers the review with facts beside git's diff (what is staged, a binary file's
  sizes, what was left out), and stages and reverts by checking each file against what the window shows, at exact lines,
  not by handing git a patch it may place elsewhere. A revert can be undone, so it still takes two clicks and no dialog.
  Git runs with the user's diff settings put aside: an external diff tool or colours emptied the pane. The review does not
  settle merge conflicts or commit: it says where they stand. No diff library: long files are drawn in parts, by hand.
- 2026-12-22, review 33 (D5): one model on several providers is shown side by side, with levels and prices, and nothing
  says which is best or cheapest: the same ID can be another version of the model at another provider, and nothing here
  measures it. A price behind a gateway of many providers is the lowest, said as "from", never free; a router's is
  "varies". The level last chosen is kept by the core per model and provider, not by the window, so the terminal has it
  too. The paid question comes again at over 1.5 times the price agreed to: at any rise it would nag, as list prices
  move by a few per cent. Lists that arrive while the picker is in use wait behind a click instead of moving its rows.
- 2026-12-22, review 32 (D4): the sidebar's folders are in order of name, no longer of last use: they changed places at
  each opening, and the days above already say what was used last. A pin is kept by the core with the conversation's
  name, not by the window, so it outlives the window's storage and any client can show it. Changes to conversations and
  projects go through one file lock, as each open conversation has a process of its own. A project never takes a name
  that is taken; merging two is not offered. The list itself is not virtualized: 341 rows cost a running answer nothing.
- 2026-12-22, review 31 (D3): formulas stay on the system's MathML with tazuna's own reader, now of some 270 TeX
  commands (3.7 KB more), instead of a library: temml, or KaTeX with its fonts, would weigh many times that. A formula
  with a command it doesn't know shows its TeX. The transcript holds its own place (what is in view, by
  position) instead of the browser's scroll anchoring, which WebKit doesn't have. Copying from an answer is tazuna's own
  too: the browser's leaves out all that is drawn and not written, a list's numbers first.
- 2026-12-22, review 30 (D2): the message box keeps its own undo, instead of repairing the browser's one case at a time:
  the browser's forgets everything at the first change that is not typing, and WebKit's redo then wrote old words into
  the message. Copied files that are no images go by their path, asked of the system at the paste (three system calls,
  no new library); prompts over 20,000 characters are not kept for ↑, as a few of them filled the window's storage.
- 2026-12-22, review 29 (D1): a list's chosen row has the accent on its left edge everywhere, reversing design review 13's
  ring: the ring squared the rows of the picker and the / menu, and the sidebar, Settings and the palette had left it
  already. What cannot be used is flat with faint words instead of see-through: five strengths of fading took words down
  to 1.6:1. A press shows on all that lights up under the pointer, by a fill that goes in (a token, no script).
- 2026-12-22, review 28 (P0): messages queued behind a reply go on by themselves only after a reply that came. After one
  that failed or was cut off they wait (window: on hold, with Send now; terminal, own loop: back in the box; claude
  keeps its own queue). They went one after another into a provider that was down, each a failed call and maybe a billed
  one. A turn or budget limit still lets the queue go on. And a session's agent now ends with its tazuna: it went on
  running commands and writing files after its terminal was closed. A router's chat answer still closes its engine's
  input itself, so only `--attached` engines stop.
- 2026-12-21: the window's UI is set in Geist on Windows, reversing design review 14's system face there; macOS keeps San
  Francisco and Linux its own. The user disliked it, and Segoe UI has no medium weight, so every label, heading and total
  at 500 looked like plain text; where a tweak replaces the system font (the user's PC) its semibold is drawn as Segoe UI
  Black. Chosen from the real window in Segoe UI, Geist and Inter: Geist goes with Geist Mono and its package was already
  there; Inter is wider, a new dependency, and on DESKTOP.md's list of what makes an app look AI-built.
- 2026-12-21, 0.9.0: a picked conversation comes with the `earlier` tool, which reads any of its messages in full,
  reversing 2026-12-07's "the summary carries every message and final answer already". It doesn't in a long
  conversation (middle messages and the middle of long answers are cut to keep about 4,000 tokens) and never carried
  command output. bench/earlier: with the summary alone 0 of 23 such facts were found on three models, and 0 of 16 on four
  real conversations unless the model dug through the raw recordings on disk (11 times, 6.5 min a run); with the tool,
  all of them, at the summary's own cost where the summary answers (Opus $0.0584 against $0.0593, 30 runs each). The
  pointer (a few lines and the tool, no summary) looked better at 2 runs a case and was the first recommendation; at 6
  runs it cost more on SWE 2.1, and on real conversations it missed 3 of 8 facts the summary holds. It stays opt-in.
- 2026-12-21: Claude's rows in /model come from the installed claude's own list (its `initialize` answer over the SDK's
  stream: no model call, ~0.2 s), not a built-in four. Opus and Sonnet 5.6 came out today in Claude Code 2.1.354, and
  the picker still offered 5.5 (the user). All of claude's models, the older ones it lists apart ("overflow": Opus 5.5
  to 4.6, Haiku 4.5, ...) after the current ones, with the effort levels claude names for each (the user asked for all
  of them rather than only what claude's picker shows first). claude is started for it only when its file changed or the
  list is a day old (when /model opens), never on every launch, which keeps the launch peak `claude auth status` was
  taken out for. A newer
  Claude Code is said as tazuna's own releases are (npm's dist-tags once a day, as MonoCode asks); the desktop offers
  `claude update` and a restart, since open conversations keep the claude they started with. The router's and presets'
  Opus/Sonnet 5.5 defaults stay until a bench says 5.6 earns them.
- 2026-12-22: a model and effort picked by hand stay (the user: Opus 5.6 at xhigh kept going back to 5.5, and 5.5 at xhigh
  became 5.6 at medium). Three causes: an earlier Claude conversation opened on whatever its new process started on (Opus
  5.5 medium), not on what it ran on; a Claude pick was not kept for new conversations (design review 12 left Claude's to
  the router per task); a switch between Claude's models went to medium. The window also went on showing the old effort. In
  the user's run log, of 187 Claude conversations opened again 45 fell back to Opus 5.5 medium, 37 of them from xhigh, and
  one opened on another model writes its cache anew (323k tokens, $2.61 at API prices, for a one-call answer). Now the
  conversation's own model and effort, the pick for new ones, and the same effort across Claude's models. Medium stays the
  default where nothing was picked, and so do the router's models. The terminal's new sessions still start on the router's.

- 2026-12-21, 0.7.0: [UI/UX roadmap and remaining checks](docs/UI-UX-ROADMAP.md). Reverse a closing disclosure on
  another click rather than dropping it: a second click 55 ms into closing left the receipt shut. Filter models by
  observed route properties, not inferred quality or privacy.

- 2026-12-21: reduced motion stops spinners too. Slowing them still left two continuous animations during a reply;
  elapsed time and status text keep showing progress. File Peek searches the loaded text without lifting its 1,000-row draw limit.

- 2026-12-18: Antseed's gateway may run elsewhere than this machine (the user's request: one gateway on a server of theirs,
  so each device pays from one wallet and Antseed's web console keeps one history). Set per user with the key it goes
  with: `ANTSEED_BASE_URL`, or its address on Antseed's page in /login and a gateway field on its row in the window's
  Settings; unset, this machine's as before. Not as a model server: that is counted as the user's own machine (free, so
  past the $1 cap), without sellers, trusted as the server's host. Antseed is known by `is_antseed` (the gateway set, or
  this machine's: a session or pick saved before goes on at the one set), so billing, seller affinity, trust and Chat
  Completions hold wherever it runs. A gateway off the user's machines sees the code too (and so may its host's proxy:
  boxd's ends the HTTPS connection), so its host is trusted as well as antseed.com; plain http only to the user's own
  machines, as the key goes with each call. Its 2.8 MB list gets 30 s from afar, read off the screen's thread. Its keys
  are its own (Antseed Desktop's was refused): a refused model list now says so (HTTP 401) instead of "does not list".
- 2026-12-18: Antseed joins the providers (the user's request): a peer-to-peer market whose gateway runs on the user's
  machine, one row a model, the gateway picking each call's seller. Three things a gateway on localhost meant until now do
  not hold for it: the sellers see the code (trusted as antseed.com through a provider's new `sees`, so trusting OmniRoute
  or a local server does not trust them), each call pays its seller (billed at Antseed's own `usage.estimated_cost`), and
  the windows are the models'. Without a session key Antseed draws a seller by weight each call, each seller with its own
  cache, so tazuna sends the run's id as `x-session-affinity` (the conversation's last seller first, by its source); two
  free calls on one seller cached 99% on the second. Chat Completions for every model: its gateway refuses the x-api-key
  header tazuna's Messages calls carry. A row names a paid seller far under Antseed's reference price (Opus 5.5's cheapest
  asked 2.5% of it). A seller can be pinned, as Antseed Desktop's "Pin a seller": its id `<peerId>@model` on the same key
  (the gateway takes the model's id or an alias after the peer, and then routes nothing), priced at that seller's price;
  Tab in the terminal picker, a seller pill beside the model in the window, each seller with Antseed's price, success
  rate, first token, tok/s and trust. Probed free (bench/antseedprobe.py): Open Forge's DeepSeek V4.1 Flash counts text
  as OpenRouter's providers do (26 template tokens fewer on every text: the same tokenizer), keeps the whole earlier
  prompt cached each turn (87% on a conversation growing 4.7K tokens a turn), calls tools, streams usage with Antseed's
  cost; low and high think alike, xhigh and max about three times more (one sample). Antseed reserves $0.30 a request
  (payments.maxPerRequestUsdc) until it is charged, minutes later even for a free seller, so a key capped at $1 refuses
  the fourth quick call: a key for agent work needs a cap well above $0.30 x the calls of a few minutes. A paid seller
  locks the buyer's whole reserve cap (maxReserveAmountUsdc) on its channel, so a $1 deposit with a $1 cap refused every
  paid seller after the first $0.000006; at a $0.05 cap "Best" (the cheapest DeepSeek seller with a record) served the
  same probe: Antseed's estimated_cost was its price x tokens on each of 14 calls (cache reads at its cached price), the
  channel signed the same ($0.000282 with one more call), the same cache rate and tokenizer.
- 2026-12-15: the live loop waits up to 100 ms for input at rest (0.4.11), after 250 ms everywhere was not kept on 0.4.8.
  The 250 ms test delayed messages and animations; this one keeps 16 ms whenever anything moves or is owed to the screen,
  and input wakes it at once. Wakeups at rest 56.4 → 9.8 a second (Claude Code 13.8), CPU 0.120 → 0.086%.
- 2026-12-15: start Phase 6 on the Mac before the Windows and Linux rounds (the user: only the Mac is at hand for now). The
  v0.4.9 release binaries stay the reference for those machines, so their baselines can still be measured later and compared
  with each change. First the Escape bug (a correctness fix, 0.4.10), then one tuning change at a time.
- 2026-12-14: build the [PC report](docs/PC-BENCHMARKS.md) before porting the benchmarks, so the Mac measurements
  and exclusions can be checked from raw rows now. Keep v0.4.9 as the reference for the other machines; reserve
  deliberate memory pressure for a disposable VM rather than risking open work on the Mac.
- 2026-12-14: the Claude path stops telling claude to run only the tests that cover its change (0.4.7; opt back in with
  TAZUNA_TEST_SCOPE_RULE). The 2026-12-12/13 grid against Claude Code at nine model x effort setups left tazuna level
  on the exercises and behind on the Go PRs (510 against 539 of 648 hidden tests), every loss a partial fix the model
  never tested for. Without the rule, over Haiku low and medium, Sonnet low and Opus medium: 227.5 against 218 (Claude
  Code 231.5) of 288, Sonnet low +22% time. These rounds (CHANGELOG, 2026-12-12 to 14) are the baseline for the next:
  the Claude path at nine setups, the own loop against pi, OMP, OpenCode and Freehand on DeepSeek V4.1 Flash 1017 at
  high and off. Context Mode, the own loop's cover-all rule off, a stuck nudge at off and a faster final check were
  tried or weighed and not kept (table above).
- 2026-12-11: two modes for picking how a task runs (the user). **Manual**: the user picks model and effort, and tazuna
  runs one fixed, visible harness for it; today the profile still switches silently by repo (lean on a repo without
  CLAUDE.md, AGENTS.md or .claude config, repo profile otherwise), and on the new tasks-shapes set that alone gave 47%
  more calls at the same model and effort (Haiku 5.5 low, 8 tasks, 106 calls against Claude Code's 72, one run each).
  **Auto** (opt-in, an entry in the model picker): tazuna picks model, effort and loop at the start of a task (not per
  message: a switch mid-chat drops the prompt cache), from a measured table of task kind x model x effort, escalates
  when verification fails, and says on the receipt what it picked and why. It ships only if it beats the user's own
  default on quality per dollar over a mixed task set; the 2026-11-03 per-task decider found no headroom within one
  engine on Go fixes, so the table has to come from more kinds of work. Order: the three-way check (tazuna lean, tazuna
  repo profile, Claude Code; 3 runs a task) settles Manual's one harness; the model x effort grid over task kinds (the
  work-shape pilot, bench/realwork/tasks-shapes) feeds Auto's table.
- 2026-12-09: a design rule (TAZUNA_DESIGN_RULE: "build on how the code already handles the nearest similar case; no
  fabricated inputs, reaching into internals or widening public types") is not kept. A/B on 0.3.6, 6 tasks x 2, DeepSeek
  V4.1 Flash high on the Qwen plan: judge 5.92 vs 5.96, code quality 3.29 vs 3.21, hidden 36/48 vs 38/48, 34% slower and
  23% more input. Better on k6 (6.75 vs 5.50) and prometheus, worse on caddy, terraform and hugo. A prompt line does not
  move the design choices round fh found; both experiments' switches stay, off.
- 2026-12-09: an existing-tests rule (TAZUNA_KEEP_TESTS: "do not change what an existing test checks to make it pass")
  is not kept. Round fh had tazuna edit existing tests to fit its change in 4 of 6 DeepSeek runs on k6 and
  hugo-template-return. A/B, 6 tasks x 2 on the Qwen plan: judge 5.96 vs 5.62 (noise), its tests score 3.29 vs 3.75,
  hidden 35/48 vs 38/48; the edits fell from 5 runs to 3 but one run still rewrote a regression test, another left the
  failing test instead of its cause. The cause is the design (a CLI-only flag in public options, a change that breaks
  existing syntax), the test edit its symptom. The switch stays, off.
- 2026-12-08: tazuna vs Microsoft Freehand (freehand-ai 0.1.3, one bash tool, ~200-word prompt), both on DeepSeek V4.1
  Flash (Qwen plan, 6 tasks x 3): hidden 61/72 vs 57/72, judge 6.31 vs 5.83 (noise), tazuna ~1.7x faster with ~40% less
  input. Freehand led on hugo (6.00 vs 5.08) by cleaner designs and on k6; tazuna on prometheus and terraform. On GPT-6
  Luna (ChatGPT Go, 4 tasks x 1, stopped at the plan's limit) level: 16/20 each, judge 5.00 vs 5.25. The Mac jail was
  found open (other tasks' module caches, Freehand's shared sessions, TMPDIR spill folders, bench-homes logs): 4 runs
  were rerun after run.py closed all of bench-homes but the run's own HOME.
- 2026-12-08: design review 20 (out/review-20) applied at the user's go-ahead in 0.3.1, with its before/after page. No
  middle dot as a separator in any text tazuna shows, the window's or the terminal's (the user: "AI slop"): words, a
  comma, or the window's thin rule. The window and the model picker are done; the terminal's (about 200 lines in src/ui
  and the core's notices) get a pass of their own.
- 2026-12-07: memory across conversations is opt-in and visible, never automatic. A message can carry an earlier
  conversation of the same project (`@` or "Continue in a new conversation" in the window, `c` in the terminal's
  /resume): a summary tazuna builds from the recording with no model call (messages, final answers, files, commands, how
  each ended; about 4,000 tokens at most), sent once in front of that message and shown under it. No always-loaded memory
  file: notes loaded on every call are what cost 1.2 judge points in the ruled-out table, they go stale, and CLAUDE.md
  already loads every time. No search tool over past conversations yet: only if picking one turns out not to be enough.
  A read-only lookup into the picked conversation was planned and left out of 0.3.0: it needs a tool on both claude's
  and the own loop's side, and the summary carries every message and final answer already.

- 2026-12-07: keep automatic discovery to known loopback ports. An explicit **Add model server…** in the desktop picker
  covers the rest: the same URL-based setup on this machine or across a private network, with `/models` or a manual ID.
  Saving trusts that exact destination, not its entire host, and never switches the active model or adds a fallback.
  Effort comes from each model's advertised levels when present; otherwise the server decides, with a manual fallback
  under Advanced. The standard app includes the opt-in picker in 0.2.1.
- 2026-12-07: versions say what changed for you (the user, after 266 core and 175 desktop patch releases, several of which
  changed what asks, what is spent or what is sent). Until 1.0: the **minor** goes up when an update changes what runs
  without asking, what can be spent, what goes to a provider by default, a file format an older version cannot read, or
  what a command, setting or gesture means; the **patch** for everything else. Core and desktop share the minor (both
  0.2.x), their patches apart; a minor's notes lead with "What changes for you". 0.2.0 is the first: the sidebar's ×,
  Retry after a stop, and the thinking sent back to Qwen Cloud all change. Review 19's fixes and review 18's rest, from
  this session alone (the other session's unfinished receipt work is stashed, not shipped: refs/backup/pre-0.2.0).
- 2026-12-07: the Stroke Order mark is back as drawn on 2026-11-25 (the user: the crossed 手 of 0.1.174 is not tazuna's
  mark). Only the Windows and Linux icon changes: the same glyph, filling its canvas. The mark is the user's, not a review's.
- 2026-12-06: design review 16 (out/review-16), applied at the user's go-ahead. Two reversals of earlier picks, each
  easy to take back (a third, crossing the mark's strokes, was taken back on 12-07): the work panel leads with Changes and Checks, the
  numbers under them (they led since 2026-11-25, v11.html: the panel is opened to see the work); your message's field block
  gets a 2 px accent edge (DESIGN.md had it plain; the terminal's ▎ marked the turn better). Provider logos wait for assets.
- 2026-12-03: four more models against the rivals (Opus judge, 12 tasks): Mistral Small level with pi (2.79 vs 2.83, above
  OpenCode and OMP); Caffeine's router first (7.46 vs OpenCode 6.33, OMP 6.12, at ~1.4x their time before reasoning went
  back); SWE-2.1 on Devin first vs OMP (6.65 vs 5.92, 7 tasks better, 4 worse); GLM first by mean (12-01). No speed /
  quality slider: effort below the default is a real trade only where the model still thinks (low), and the thorough
  lane helped on one model of two; the effort picker says what each level costs and buys instead (desktop 0.1.169).
- 2026-12-01: work across repositories from one conversation (the user: the agent, on Claude, told them to open a session
  in the infrastructure repo and paste a prompt there; claude itself had isolated the session in a worktree). Three
  pieces, approved: a prompt line on the Claude path (live repo profile, ~42 tokens) to offer ExitWorktree (keep) instead;
  the isolation shown, with Leave isolation as a message to the agent; folders added per conversation (`/add-dir`, Add
  folder…: claude's --add-dir, inside the project for the own loop's checks and the review sandbox, kept on resume).
  Claude Code's host worktree variables are left alone.
- 2026-12-01: the CLI sign-in reuses the Devin CLI's key at the user's request (they accepted the risk), reversing the
  entry below: Windsurf's browser sign-in refused the user's Devin account ("Invalid redirect URI" on app.devin.ai), being
  meant for Windsurf (Enterprise) accounts, so it stays as a Windsurf row. Devin's row reads `windsurf_api_key` from the
  Devin CLI's credentials.toml at each use (never copied; only Codeium's two servers get it), runs `devin auth login`
  when there is none, and sends the installed CLI's version, as omp's devin-cli login does.
- 2026-12-01: Devin joins the identity logins (the user), opt-in behind a warning like Copilot, Gemini CLI, Antigravity
  and SuperGrok; 2026-11-22 had skipped it for its own wire protocol, now built (devin.rs: Connect and protobuf on
  Codeium's server as the Devin CLI, layouts from omp, MIT). The sign-in is Windsurf's own in the browser for a key tazuna
  keeps; reading the Devin CLI's stored key is left out (another app's token, and the sign-in reaches the same accounts).
  Cognition's terms forbid using Devin to build competing products: the warning says so and the user decides. Claude
  stays on its CLI only.
- 2026-12-01: the README's comparison with other harnesses comes out until the own loop holds up on every model we can
  test (the user). Clean rounds after the bench leak: level with OpenCode and cheapest on DeepSeek V4.1 Flash 1017
  (judge 6.83 against 6.83), last on GLM-5.3 Flash (4.89 against OpenCode's 6.57, 136 calls a run against 87-104, six
  one-hour timeouts). Model-independence comes first now; a claim needs a consistent sign across models.
  GLM again after 0.1.250 (reasoning sent back on Mistral) and 0.1.252, round gl3 (12 tasks x 3, Vibe credit): tazuna
  first by mean on both judges (Sol 5.81 vs OpenCode 5.36, pi 5.32, OMP 5.29; Opus 5.71 vs 5.12, 5.07, 5.00), all-pass
  18/36 (OMP 19/35, OpenCode 18/36, pi 15/34), cost $3.12 (OMP $2.99, pi $3.21, OpenCode $4.61), median 804 s (OMP 755,
  pi 1060, OpenCode 1143), 83 calls a run (fewest). Per task not consistent: against pi 6 better, 6 worse (Sol); against
  OpenCode 7-5; against OMP 9-2 (p 0.07). Last to first on GLM, but no claim yet.
- 2026-11-30: provider rows include Claude's models on the own loop, at the user's request: Mortera, OpenRouter, Cheaper
  Inference, SubRouter, the models.dev gateways and Anthropic's API on a key, each on that provider's API with its key and
  price, under its provider's name. The subscription stays on the claude CLI. This reverses 2026-11-08's drop of
  SubRouter's Claude copies; each row's place keeps it apart from the plan's.
- 2026-11-30: subagents get their own view (desktop/mockups/v15.html, the user took my picks: S1 a pill centred above the
  composer, S2 a the paper 手 hand writing its strokes while working, S3 b the trail grouped by tool, S4 a a popover; the
  pill counts the latest batch and stays until the next message, the Subagents tab keeps the conversation's history, the
  detail opens in the tab, cost shows muted as an estimate). Today's row vanished when a subagent ended and showed no
  trail, though claude's task_progress events carry each step.
- 2026-11-29: the desktop gets the chat's folder in the header (name + branch chip, one menu that also takes the old
  "Open in"), an integrated terminal (xterm.js on a Rust PTY, tabs Work / Terminal in the work panel, paper background in
  the light theme) and later a browser tab for local servers with an element picker (panel width, a 50/50 split on
  demand; the agent does not drive it). Picked from desktop/mockups/v14.html (S1 a, S2 a, S3 a). Footprint measured
  before and after; the terminal loads nothing until first opened.
- 2026-11-29: the own loop sends DeepSeek its reasoning back on Mistral too (0.1.236, as Mistral's thinking blocks; it
  refuses `reasoning_content`): on the study's tasks judge 6.50 to 7.94 at half the cost and time, but on three held-out
  tasks (same day, all five harnesses) only the saving held (-22% cost, -26% time, level with OMP) and quality stayed
  level with all (6.56-7.28, noise). Lesson: check a fix on tasks it was not found on before quoting its gain. Thinking off sends no pass note (it acted as a stop): level with pi at off, at about
  twice off's small cost. Open from the same study: the Claude path's Opus medium cost since 0.0.28 (+41% against Claude
  Code's +16%) points at 0.1.121's explorer rule (0.0.28's runs had 12-30 Haiku explorer messages a task, 0.1.235's
  none: Opus reads for itself); measuring it costs Claude usage, so it waits for the user.
- 2026-11-27: the compaction A/B (Mistral Vibe's DeepSeek V4.1 Flash 1017, 3 tasks-hard x 3 runs, forced at 80k vs none;
  CHANGELOG 0.1.235): a compacted run keeps the thread (judge 6.50 vs 6.25 on the pairs that compacted, hidden tests 4/4
  each; each compaction followed by `git diff` and re-reading the code, never a restart), but it pays for the re-reading:
  +27% calls and +46% cost per run, and the longest task (peaks 140-160k plain) went past the 90-minute limit in 4 of 5
  compacted attempts against 2 of 5 plain ones (both of those under heavy load). Compaction stays a net at 90% of the
  window, never a lever to set lower (2026-10-09 stands); the summary prompt and the continue line need no change for it.
- 2026-11-27: own-loop compaction built as a safety net, not a saving (the user approved it): a session that reached its
  model's window failed, since only claude compacts by itself. Three triggers: `/compact` typed (never sent to the model),
  auto before a call once the last input reaches the Auto-compact setting's share of the window (90% by default; none
  where the window is unknown), and compact-and-retry once on a provider's too-long error. One summary call to the same
  model (the request as it went plus the instruction, so it reads the cache; the conversation as text when that does not
  fit); the new history keeps system prompt and tools and starts with the summary, the old one stays in the history file
  for a rewind. No early compaction (2026-10-09: at most ~9% of reads). Measured by the run log's `compactions` and an A/B
  of long tasks forced to compact against none (plan: out/review-14/compaction-design.md); until then it is a net, not a
  default to lower.

- 2026-11-25: replace the desktop's Pixel Hand with Stroke Order. Four separate strokes keep 手 and give the working row
  a clear order to write; the sidebar pulses the complete mark, and the terminal keeps its glyph and colour pulse.

- 2026-11-24: permission modes. "auto" (the default) runs everything but a short list of destructive commands, which ask
  (risky.rs: rm, chmod or chown outside the project, force push, reset --hard, git clean -f, sudo, disk tools); "full" is
  the old auto and never asks. A turn a chat hands to the agent follows the session's mode in full and auto, reversing
  part of 2026-11-21's rule that it asked before everything but the web whatever the mode: a chat got 17 questions and
  the user chose auto's rule there (a fetched page could still steer it, as it can any turn in auto). The other modes keep
  the hand-off's once-only questions. A plain chat starts in the chosen mode even outside git (it works on no project);
  a project outside git still starts in ask.
- 2026-11-22: Gemini CLI and Antigravity sign-ins built behind the strongest warning (Google's terms forbid both outside
  their apps; Google suspended Antigravity accounts and omp paused that login); the user chose to ship them as the user's
  own risk. Claude models a plan serves are offered (Copilot's, Antigravity's): they are GitHub's and Google's services on
  the user's plan, not Claude Code's login or Anthropic's API, so "Claude only through its CLI" still holds for Claude's
  own login. Google sign-out keeps Google's grant (revoking it signs the real app out too). Mistral split into Mistral
  (per token) and Mistral Vibe (plan) so the picker says which pays; a key that could be either is used by neither until
  the user says.
- 2026-11-22: sign-ins built for ChatGPT (OpenAI's own flow), GitHub Copilot and SuperGrok (0.1.197); Gemini CLI and
  Antigravity wait for a Cloud Code Assist wire in the engine. Skipped: Codex CLI's login (Sign in with ChatGPT covers its
  models), Mistral Vibe (WORKING.md: never impersonate it), the sign-ins that only mint an API key (Kimi, Z.ai, Xiaomi,
  Kilo, Muse Code), and Cursor, Kiro, Devin/Windsurf, Factory Droid, GitLab Duo, Perplexity (their own wire protocols or
  a borrowed browser session).
- 2026-11-22: providers: everything omp reaches with a key, from one catalog (models.dev, trimmed, in the binary), so a
  provider is one table row, not a parser. A provider whose terms limit tazuna says so on its row; the user decides.
  Logins that use another app's identity (Copilot, Gemini CLI, Antigravity, SuperGrok): the user chose to add them
  opt-in behind a warning, after being told they impersonate that app and providers have suspended accounts for it;
  "Sign in with ChatGPT" is OpenAI's own flow for open-source apps and needs none. Claude stays on its CLI only.
- 2026-11-22: web search for the own loop through Exa's hosted endpoint, which needs no key: tazuna's defaults must
  work for anyone who installs it, with no signup; a user's own keys only raise limits. Search only in hand-off turns
  (chat and coding requests unchanged); measured at the same quality with 58% fewer input tokens than fetch alone
  (CHANGELOG 0.1.195). Other providers (You.com, Linkup, Tavily, Serper) only if Exa's free limit is seen to fall short.
- 2026-11-22: a chat decides itself when it needs the agent. The chat profile stays the model alone (it answers ordinary
  questions better than with tools), with one line that lets the model hand a question it cannot answer from training
  (live data, a web page, this computer) to the agent; a word list or a router rule cannot know every such question. The
  hand-off turn fetches and searches without asking and asks before every command, read, write and edit: a fetched page
  must not be able to read a file and send it out. Measured on Opus, DeepSeek, Sol and ERNIE (CHANGELOG 0.1.194). A
  search engine for the own loop (Brave, Tavily, a self-hosted one) waits until fetch alone is seen to fall short.
- 2026-11-21: the receipt is tazuna's signature, and the terminal has two designs (design review 11, both the window and
  the terminal beside Claude, T3 Code, ZCode, DeepSeek Harness, Claude Code, Codex, opencode and pi). No rival shows
  what an answer cost honestly, and "cost is shown, never hidden" was a line in a status bar: every answer now carries
  its receipt (calls, tokens, who was paid, what the cache saved), fed by what the core records per turn, and the start
  page shows the user's own day. In the terminal aurora and timeline went: four designs were four sets of marks, hints
  and frames to keep alike, and the review's inconsistencies sat in the two nobody chose. The user picked all of it from
  desktop/mockups/v8.html. Open after it: a plain chat has no tools, so no web (the user asked why it cannot look up
  the weather); adding web search and fetch to chat moves tokens per turn and waits for a measurement.
- 2026-11-21: tazuna gets a look of its own (design review 10, beside Claude, T3 Code, MonoCode, ZCode, DeepSeek Harness
  and the terminals of Claude Code, Codex, opencode and pi): warm paper and a serif alone read as Claude's app with an
  indigo accent, and every rival opens on a mark while tazuna had three (a ≡ icon, a font's 手, a ◆). One drawn mark (手
  with a rein's loop) everywhere, the conversation as a sheet of paper on the desk, motion where rows and folds cut, and
  the terminal's fades on lightness only (they passed through magenta). The user chose it from mockups/v7.html.
- 2026-11-20: the terminal opens in zen for anyone who never picked a design (it was aurora on a fresh install and cockpit
  with a run log); a choice made with ctrl-t stays. Design review 9 set tazuna beside Claude Code, Codex, pi and OpenCode:
  each opens on a transcript and one status row, and cockpit's seven boxes of mostly zeros was the heaviest of all.
  The user chose it with the prototype (desktop/mockups/v6.html). In the window, the review became a pane, saved
  conversations got short titles (by rules, no model call: token cost stays zero) under date groups, and the usage
  page folds what needs no look.
- 2026-11-19: one palette for the terminal and the window. The four terminal designs each had their own colours
  (navy and cyan, teal and violet, grey and pink, neon magenta), none the window's paper and indigo; a review against
  the other harnesses' terminals (opencode, Claude Code, Codex) found that the least finished part. All four now draw
  from desktop/DESIGN.md's tokens (dark by default, `--theme light`, 256 colours where the terminal does not say it has
  more) and differ in arrangement only; DESIGN.md's colour rules hold in the terminal too (one accent, ok and bad for
  results, warn for limits). Terminal 0.1.185, with the review's other fixes; the window's are desktop 0.1.87.
- 2026-11-17: OmniRoute (a gateway the user runs on their machine) joins the providers with every route it offers,
  its Claude Code subscription route included: the user chooses between Claude through it and Claude through the CLI.
  tazuna's own rule stands for tazuna's own code (Claude only through the official `claude` CLI, no copied headers, no
  reuse of its token); OmniRoute's route runs the subscription through OmniRoute's client, and its rows say that it is
  outside Anthropic's terms for the subscription. They were hidden in 0.1.170-0.1.171.
- 2026-11-16: a desktop app beside the CLI (`desktop/`, docs/DESKTOP.md): Tauri and React in design A, over `tazuna
  app-server` (0.1.128), so the CLI and the app share one core and one data folder. 0.1.0 has chats and projects, the
  router, models, saved conversations, approvals, per-turn diff and undo, Cmd-K; 0.1.1 carries its own tazuna and CI
  builds it for macOS, Linux and Windows. Not signed: the app is for the user's own use (Apple's $99 a year and a Windows
  certificate wait until others use it). The app keeps its own semantic version.
- 2026-11-15: tazuna picks chat or agent by itself. Outside coding every harness scored under the model alone and the
  own loop wrote answers into files; the chat profile (0.1.123, the model alone) closed that, so it became the start mode
  outside a project (0.1.126) and the answer to general questions inside one (0.1.127: rules, then a quick model check;
  0 of 45 coding messages misrouted). Settings switch inside tazuna, not only at launch (`/chat`, `/profile`, `/explorer`,
  `/verify`, `/review`, `/data`, `/preset`; 0.1.124). Comparisons use a price-to-performance rule (acceptable rate and
  effective cost with the user's time, docs/WORKING.md), not cost over score. More thinking on DeepSeek (max effort, an
  answer-review turn) cost 3.7-4.5x on plans without paying: off.
- 2026-11-13: the Claude path's explorer takes broad searches only (0.1.121); the main model reads what it can find
  itself. "Send every question to the explorer" made each short ask wait on Haiku, and the suite showed tazuna at about
  1.4x Claude Code's time; the lighter rule is level with it at 23% less cost. Also: benchmarks compare tazuna as the
  user runs it (`--no-boss`): `--run` on Opus defaults to boss mode, which the interactive app never uses, and a first
  batch measured that instead (1.8x Claude Code's time).
- 2026-11-12: every bench run gets a Go build cache of its own. The hidden tests compiled into the shared one after each
  run, and DeepSeek agents (tazuna, pi, OMP) read their names out of it with `strings`; that round's flagged pairs are
  left out and the round runs again.
- 2026-11-11: the own loop sends DeepSeek its earlier reasoning back on SubRouter (0.1.106), reversing 0.0.96's "no
  provider passes it on": some now do, and it ran faster on hugo, caddy and k6 at a judge within noise. The known
  failures told up front (`TAZUNA_BASELINE`) saved no time and stay off.
- 2026-11-11: the bench judge is Fable 5.2 at high (the user's choice), after Opus 5.5 xhigh judged every round before.
  Re-judging the six hugo candidates of that day: equal on four, one point lower on two, same order. Rounds are compared
  within themselves (each has its baseline arm), not across the change. Fable's own weekly cap is not in the plan meter
  the guard reads: a judge call that hits it fails rather than spilling into extra usage.
- 2026-11-11: bench agents get no web at all (the proxy allows model APIs and logins only), and leakscan flags any
  transcript holding two of a task's new hidden test names. Reason: OMP read hugo's and k6's merged fixes, hidden tests
  included, from cdn.jsdelivr.net and a Gitea mirror (4 of its 6 runs there; 4 runs of OMP and pi on 2026-11-09), past
  a denylist of GitHub and the Go proxies. With them out, the own loop is level with OMP, OpenCode and pi; its gap is
  time (2-4x on hugo and k6). The own loop gets the cover-all rule by default (0.1.103).
- 2026-11-11: on Claude, tazuna's gap to Claude Code was in coverage, not in the fix: fewer of the task's commands and
  error cases changed and tested (0.1.96 asks for all of them; level with Claude Code at -25% cost over six tasks).
  Kept as is after measuring: the Haiku explorer (mixed by task), the test rule (without it -0.17 at +36% cost),
  Opus as the model (Fable 5.2 medium the same judge at +40% cost), medium as the default effort (low is 1.8x cheaper
  at -0.2, a candidate once more task kinds are measured). The bench's sandbox proxy had tilted k6 against tazuna since
  the VM came in (0.1.93: verify no longer sends back failures that predate the change).
- 2026-11-09: MCP servers belong to tazuna, not to one model (0.1.80). The user's own list (`/mcp add`, Claude Code's
  format) goes to claude and, through a new MCP client, to the own loop; remote servers get tazuna's own OAuth login.
  Reason: claude.ai connectors only reach the `claude` CLI, so a DeepSeek session had no Jira at all, and an all-in-one
  harness should not need Claude to set up a tool. The own loop gets one `mcp` tool (names in its description, parameters
  on first use) so its tool list and prompt cache never change. Off by default: no measured metric moves.
- 2026-11-09: headless boss mode writes a 1-hour prompt cache (0.1.78). The 5-minute cache lost the lead's cache while it
  waited on its workers and missed Claude Code's cross-session prefix; 313 recorded runs re-priced: −3.2% on the boss
  baseline (CHANGELOG). Found while comparing t3code.
- 2026-11-08: CI builds every platform, macOS too, and a release needs no Mac (`./release.sh` checks, tags and pushes).
  Reason: the Mac built macOS because macOS runners counted 10x against a private repo's Actions minutes; the repo is
  public now, where standard runners cost nothing. Installs the usual way too: one-line installers and `tazuna update`.
  Next: a Homebrew tap (a tap repo and a token for CI to update it); npm, scoop and winget when users ask.
- 2026-11-08: a user without our bench sees what the bench's machines see. The built-in list ships SubRouter's picker
  list and Mistral's checked routes (on `MISTRAL_API_KEY`), never a route on a private host or the bench's scores;
  `/model` greys out what the user's SubRouter key may not use and drops SubRouter's copies of subscription models.
  Reason: a new install on the Windows PC listed 4 SubRouter models and no Mistral (the Mac 34 rows), and a pick of
  SubRouter's "claude-opus-5.5" ran Opus off the plan and failed with a 403 on a key without it.
- 2026-10-31: the Claude path ties stock Claude Code 2.1.314 on Opus medium (6.88 against 6.94, hidden 20/26 each) at
  −44% cost but 1.8x the time (boss mode). Bug (fixed in 0.1.8): a headless run that passed its final check hung while a
  shell a finished subagent had left running was still counted as work claude would wake up for. Weekly canary script
  ready (DeepSeek 1017 and Sol at xhigh; the user installs the launchd schedule).
- 2026-10-31: without the boss (the interactive default) the Claude path is level with stock Claude Code too (6.81 against
  6.88, hidden 20/26 each) at −24% cost and 1.3x the time (1.15x against Claude Code run at the same hour: the API is
  slower in the afternoon; the Haiku explorer is the largest part tazuna adds); with the boss −44% and 1.8x. Defaults stay (boss headless, none
  interactive). Real-use quality comes from stored sessions, git outcomes and a later judge: the user does not label runs.
- 2026-11-06: other users bring one SubRouter key, not one per model and provider. One key can hold a provider list per
  model (`subrouter_model_providers`): a test key allowing DeepSeek 1017 only on lingai and Sol only on bangai sent 6/6
  calls of each to its own provider (Sol is cheaper on lingai, so a union of the lists would have drifted;
  bench/onekey.py, under $0.01). On a key open to every model the lists hold too, as long as the flat
  `subrouter_providers` field stays empty (filled, it limits every other model to those providers: 503s). Plan: the vetted lists ship with tazuna and go on the user's one key, by hand from
  printed steps or, opt-in, by tazuna with the account's access token; per-provider pinned keys stay for the bench.
- 2026-11-05: GPT-6.1 Sol judges like Opus for comparisons (114 runs rejudged: 92% of decided pairs in the same order,
  every arm decision the same, scores ~0.6 higher, $0.095): bench rounds may use Sol as the judge while the weekly limit
  is tight, one judge per comparison. Best DeepSeek provider of the screen: o2oai (5.0 min, 29 calls, $0.003 billed,
  Sol 9), then znu (6.7 min, $0.0025, Sol 8, now in the route); o2oai is left out of the route until its Nov 1 failure
  ages out (Nov 8).
- 2026-11-05: SubRouter provider screen for DeepSeek 1017 (17 probed, 13 ran caddy once, $0.15): all ~2x DeepSeek's
  own per-call time; the spread comes from calls (providers that drop reasoning take 2-3x the calls) and caching. o2oai
  and znu look best. The route key still names bob-team, which left SubRouter: refresh it (`routes.py refresh`) before
  the next SubRouter runs. Review test built (bench/company/review.py, ten company PRs, Sol grades against the peer
  reviewers' findings; smoke: 2 caught, 2 partly of 6): runs after the Nov 7 reset.
- 2026-11-04 (night): judged on five tasks, DeepSeek's official API and SubRouter's route give the own loop the same
  quality (7.25 vs 7.00 on four tasks, 6.60 each on five); the official API is 2.5x faster with half the calls and costs
  twice as much. Provider choice is the user's trade (time vs price), not a tazuna default. Reasoning sent back: less
  uncached input on every task and nothing worse, so default on DeepSeek's own API (0.1.55), opt-in elsewhere. DeepSeek credit used up (¥0.33 left).
- 2026-11-04 (evening): the DeepSeek Harness's two-times speed was the provider, not the harness. tazuna's own loop on
  DeepSeek's official API (same model, effort xhigh, caddy-quoted-braces, four runs): 2.5-4.1 minutes and 22-41 calls
  against the Harness's 3.2-4.4 and 43-59, half its tokens and 35-55% of its cost less, 5/5 hidden tests every run; on SubRouter's route the same
  loop took 5.5-8.8 minutes and 56-73 calls with 2-6x the uncached input. SubRouter's route stays 4x cheaper per run, so
  it is a trade (time for price), not a harness fix. Sending reasoning back (TAZUNA_SEND_REASONING) halved the uncached
  input on two runs; too few runs to change the default (¥3.58 of the credits left).
- 2026-11-04: own loop on the company tickets (DeepSeek alone): 5.25 against Opus's 6.08, same share of review findings,
  2% of the cost, 4x the time, one run with regressions (the hand-over to Opus would have caught it). For the user's work
  on the subscription, Opus stays the default; DeepSeek with the hand-over is the cheap path for unattended or
  plan-limited work. DeepSeek Harness on one Go task: as good as the own loop, twice as fast, a quarter of the uncached
  input: study its call and cache pattern before more runs (¥4.16 of the user's credits left).
- 2026-11-03: built for the Nov 7 test (after the weekly reset): `tazuna lessons` (a repo's recurring review findings,
  any GitHub repo, stored in tazuna's data folder), `--lessons`, `--history`, the reviewer reading the lessons. Plan: the
  ten company tickets x one run x four arms (default, lessons, history, five-lens review), on history copies of the
  templates, scored by reviewer findings (`fcheck.py`) and the judge; all three together only if two or more help.
  Then the own loop.
- 2026-11-03: company tickets, batch 2 (five PRs by other authors): judge 5.70 against the merged PRs; against the
  authors' own first versions 5.19 vs 6.62 (partly design anchoring); tazuna's versions repeat 76% of the reviewers'
  applicable findings (Critical 2 of 4, Major 19 of 28). Next Claude-engine candidate with a measurable target: a review
  step (the five-lens prompt caught the most findings in the October recall test), scored by findings caught on both
  batches, not by the judge alone; cost bar: below the no-review run's +65%.
- 2026-11-03: company tickets, batch 1 (five of the user's PRs, two runs): today's default scores 6.00 against the
  user's own Claude Code first round 6.20 and October's boss runs 5.80 (all noise), no new type errors or failing tests,
  15.8 minutes and $2.77 a ticket (October's boss: 36 minutes, $1.78). Batch 2 (five PRs by other authors, #1198, #1190,
  #1375, #1167, #1309, later-round findings as a second ground truth) prepared in bench/company/tasks2.
- 2026-11-03: test scope confirmed on the hard tasks (same judge and hidden tests, -19% cost, 2x faster, arms
  interleaved). Cheaper leads ruled out: Sonnet 5.5 medium and Opus 5.5 low both lose 1.8-2.4 judge points and 8 hidden
  tests on tasks/. The Claude engine's levers are now measured except the boss-only items and company tickets; Opus
  medium with a Haiku explorer at medium and test scope is the default.
- 2026-11-03: worker count settled for the Claude engine: default = Opus + Haiku explorer (live), boss = Opus + three
  Haiku workers (headless); boss pays by moving reading, editing and test output to a cheaper model (its lead reads 248k
  tokens a run against 786k), not by splitting, and trades time for cost. Boss-only items left, none measured: escalation
  through the boss hook; keeping the lead's cache warm with wake-ups; two workers instead of three (the implementer runs
  the checks itself; the tester hand-off costs ~2 minutes a run). Efforts: lead medium (low queued), Haiku workers medium
  (measured), the default's explorer now medium too (0.1.47).
- 2026-11-03: offline check of a per-task decider (stored, judged runs; config chosen on one half of the runs, scored on
  the other): within the Claude engine no headroom. tasks/ (12 configs): picking per task 7.21 against the best fixed
  config 7.27 (default 6.92); tasks-hard (3 configs): 7.22 against 7.12. Per-task winners flip between halves: the
  configs differ by noise per task. The one choice with a payoff is the engine (own-loop DeepSeek at ~$0.02 a run, in
  October's shared pools ~1 judge point above Opus, ~3x slower; company code stays on Claude), and that is a rule that
  exists (`--data`, cascade with escalation on failing tests). The decision model stays parked until a task set shows
  config differences above noise.
- 2026-11-03: `--boss-escalate` (Sonnet only redoes what Haiku got wrong) deferred: asked by rule, the lead never escalated
  (12 runs); it needs the boss hook to route second attempts, and with ~30% of runs needing a redo, 8 runs per arm cannot
  show the expected ~+0.3. It improves boss mode only. Output of the default (tasks/, 11.7k tokens a run, ~41% of its
  cost): thinking 3.7k, file edits 2.1k+ (Python heredoc scripts: the explorer rule keeps the lead from Read, so Edit
  cannot be used), text 0.9k (final message 0.5k), the rest tokenization. No cheap lever: effort is already medium (low
  ruled out), the edit scripts are compact.
- 2026-11-03: test scope reaches the boss's workers (0.1.42): same judge (6.62 vs 6.92, noise), same cost, 29% faster
  (their whole-package test minutes 5.2 to 0.6). Per-role analysis (CHANGELOG): the expensive model is the cost and the
  cheap one the time in every config; worker reports are 2-5% of the lead's reads; the boss's lead loses its cache on
  waits over five minutes. Next candidates: Haiku first and Sonnet on the redo; a cheaper or conditional own-loop reviewer.
- 2026-11-03: test scope becomes the default (0.1.40): Claude runs only the tests covering its change, verify runs the
  changed packages' tests at the end. tasks/ six x two: judge 6.92 vs 6.58, cost -17%, time -58% (test commands 7.0 to
  1.7 minutes a run; the baseline ran a day earlier in the afternoon, so 40-58%). Go tasks only; the workers in boss mode
  do not get the rule yet.
- 2026-11-03: `--boss-pick` measured (tasks/ six x two, tasks-hard four x two): the lead varies effort as asked (testers
  low, explorers medium) but hands the main change to the Sonnet worker in 17 of 21 runs. Same score at +53% cost on
  ordinary tasks, +0.93 at 2.1x cost on hard ones (mostly one task): a trade, opt-in. If revisited: Sonnet only after a
  Haiku attempt failed its check, so ordinary tasks keep Haiku's price.
- 2026-11-02: boss mode's Haiku workers default to medium effort (they ran at the session's; at xhigh $1.02 a run
  against $0.45, no better judge). Boss with medium workers: same judge as no boss, 36% cheaper, 12% slower: a trade,
  so it stays opt-in for live sessions (`/boss`), on by default headless as before. Lean on Opus: same judge, dearer.
- 2026-11-02: `--batch-calls` (a prompt rule to batch independent tool calls) measured against the same day's default:
  no fewer calls (22.4 vs 21.9), 13% more tokens, judge level. Claude Code already batches what it can; with this and
  the tool and output levers ruled out, what is left is per-session (a fresh conversation for unrelated work, the /new
  hint) and per-role (boss mode's cheaper workers).
- 2026-11-02: two token levers measured on tasks/ (six tasks x two runs each, Opus 5.5 medium, repo profile without the
  boss, one Opus xhigh judge pool per task, two passes): `--repo-tools core` sent 13% fewer tokens but scored 0.50 lower
  and was not cheaper; `--rtk` cut command output by half yet sent 15% more tokens (more calls). Both inside noise on
  judge and cost: neither becomes the default, both stay opt-in.
- 2026-11-01: eight models x high/xhigh/max on two unused tasks, then Luna xhigh against DeepSeek on four more: DeepSeek
  xhigh stays the own loop's default (Luna's telegraf lead was one lucky run; DeepSeek xhigh 6.25 vs Luna 4.88 over four
  tasks). Sol max and Sonnet max reached the top judge on the hard task at higher time; Terra was strong but the dearest;
  Grok 4.7 cannot edit files in the own loop. SubRouter routes match Artificial Analysis on long-context reasoning (LCR)
  and roughly on HLE: no sign of degraded providers. Canaries now compare against AA's LCR and HLE.
- 2026-11-01: the own loop's cheap model stays DeepSeek 1017 high on LingAI (`--preset reviewed`): against GPT-6.1 Sol xhigh
  over four tasks it had the better judge (7.00 vs 6.50), hidden tests (24 vs 22 of 26) and time (8 vs 12 min) at a third
  of the cost. Routes are now re-checked weekly with a quality gate (long-context test against AA) and billed-cost check;
  DeepSeek on znu is the cheapest checked route (level judge, slower).
- 2026-10-31: own-loop time is 86% the model. DeepSeek 1017 at xhigh: same score as max (7.06 against 7.19), 41% faster,
  32% cheaper; candidate for `--preset reviewed` (waits on the user: their rule was max for cheap models). jevgrep: 10%
  faster at the same score, not adopted. Benchmark history: daily public snapshots, scoreboard.py, and a canary (130 fixed
  items) per model and route; first: DeepSeek 1017 on LingAI, AIME 2025 28/30 (2 cut by HTTP 524, fixed), MMLU-Pro 91/100.
- 2026-10-30: decision models in the own loop, replayed offline: run state does not predict failure (113 of 114
  failures are silent), and Jev cannot tell from the task and the diff which diffs miss something (no better than random,
  213 diffs, $0.06). Review-or-not stays a rule (`--preset reviewed` reviews every diff). The Jev router stays parked for
  routing tasks by their text, after real-use labels.
- 2026-10-30: the "thorough" workflow prompt (omp's ideas in tazuna's words) moved nothing on DeepSeek (7.06 against
  7.62, tests 4.44 against 4.62): dropped, not kept as a preset. Prompt wording is exhausted as a lever for the tests gap;
  where tazuna stands: ~93% of omp's score at ~1/3 its cost and faster, ahead of OpenCode, Command Code, pi and Claude Code.
  Next candidates are structural (what omp's runs do: more reading, more test runs, LSP diagnostics), each judged by score,
  cost and time per run together.
- 2026-10-30: omp's lead confirmed only in part: two runs a task, 7.81 against 7.25 (inside noise), but tests 4.81
  against 3.94 again. Next lever: a workflow prompt for tests and completeness ("thorough"), judged by score, cost and
  time per run together; kept as a preset if it buys score with cost, made the default if it dominates.
- 2026-10-30: on DeepSeek 1017, oh-my-pi (omp) beat tazuna by 1.1 (8.62 against 7.50, one run a task, tests 5.00 against
  4.38), at ~4x tazuna's cost; Command Code 6.88, OpenCode 5.12. First rival that clearly leads tazuna on its main model:
  confirm with more runs, then study what omp does differently. A prompt lever and a tests nudge, tried the same day for
  tazuna's tests gap, moved nothing.
- 2026-10-30: tazuna trails other harnesses by 0.32 on the same model (106 pairs), mostly in tests (−0.26, ~18% fewer
  test lines) and code quality; it leads on scope and on cost. A prompt lever aimed at both (focused change, remove what
  a change leaves unused, edge-case tests, API rule limited to code outside the repo) moved nothing (6.50 against 6.57,
  +18% time): dropped. The gap is inside run-to-run spread; closing it needs a better lever than wording.
- 2026-10-30: Kimi K3.1 Pro: tazuna level with Moonshot's Kimi Code on quality (6.88 against 7.25, same hidden tests) at
  2.5x less and 30% faster; step 3 of the main item done for Kimi. Grok 4.7 loops on today's SubRouter routes (reasons
  little inside agent runs; October's pool gone): not usable, but it found two tazuna bugs (0.1.5 read ranges, 0.1.6 repeat
  note). `--preset reviewed` as shipped: 6.88 against 6.50 without review, inside noise; the hand-over never fires when the
  repo's own tests pass.
- 2026-10-29: `--preset cascade` retired into `--preset reviewed` (0.1.4): same hand-over to Opus on failing tests,
  DeepSeek 1017 on SubRouter instead of V4.1 Flash on CheaperInference, the Opus medium reviewer, and the trusted-provider
  check instead of `--data any`. Review and hand-over together are not measured yet (the reviewer arms ran without it).
- 2026-10-29: hand-off to a fresh session instead of compaction: not built. 680 own-loop sessions: peak context per
  call p50 96K, p90 193K, 60 over 200K; two hit a context limit, MiMo (dropped) and MiniMax before 0.1.0 (its resent
  reasoning, 910K). DeepSeek tops out near 540K with 96% of its input cached, so a cut saves cents and risks the thread
  of the work. Revisit if a kept model hits its limit or long runs score worse than short ones on the same task.
- 2026-10-29: housekeeping. The caddy port-collision guess (2026-10-28) ruled out: caddy-retry's and caddy-unix's
  hidden tests passed four parallel runs each on the reference fix. roles.json gains the reviewer (Opus medium) and a
  second judge from another family (Sol xhigh). Own-loop results record the key variables they billed to.
- 2026-10-29: Sonnet 5.5 as reviewer (medium/xhigh/max) on the recall set: causes named 2, 4 and 2 of 7 against Opus
  medium's 5, at 1-2x the cost (xhigh, max) and, at max, half the reviews past 15 minutes. A higher public score did not
  carry over to diff review; Opus medium stays the reviewer.
- 2026-10-29: reviewer recall on 13 earlier DeepSeek diffs (graded by Sol against the reference): Opus medium named
  the cause of 6 of 7 test failures in 31-157 s, Astra xhigh 3 of 7 with 6 of 13 reviews past the 15-minute cap; both
  together 7 of 7. `--preset reviewed` (DeepSeek implements, Opus medium reviews) is the setup to use; Astra as a second
  reviewer only once it answers reliably (smaller input or a faster effort).
- 2026-10-29: reviews replayed on the same diffs (0.1.2 `--review-only`): Opus 5.5 max flags nothing on good diffs
  and finds the real gap; Astra xhigh finds the gap too, answers inside 15 minutes, costs ~$0.014 a review, but also
  flags points beyond the task. Holding findings to the task (prompt lever) dropped: no change on Opus, mixed on Astra.
  Reviewer default when one is wanted: Opus through the subscription at medium (the default effort: same findings as
  max on these diffs at ~1/15 the cost, under a minute); Astra xhigh as the paid fallback.
- 2026-10-29: a max-effort reviewer behind DeepSeek (0.1.1): GPT-6 Astra 7.17 and Opus 5.5 7.67 against 7.00 alone
  (3 tasks, one run each; hidden 10/10 against 9/10). Both catch the implementer's blind spot (terraform +3.5/+4.5) and
  both cost quality when their finding goes beyond the task (−2.0 each once). Astra costs ~$0.016 a review against
  ~$2.30 for Opus but stalls at max (one of five reviews under 15 minutes). Stays opt-in; next Astra at xhigh and
  findings held to the task's acceptance criteria.
- 2026-10-29: Codex's own usage report covers about a fifteenth of its real traffic (one key per harness, account
  log): on GPT-6 Astra it costs ~4x tazuna and ~5x pi per run; its judge lead (7.50 against 6.75) stands. Harness costs
  come from the account log from now on, one key per harness. SubRouter balance ran out ($0.03).
- 2026-10-29: 0.1.0 stops sending the model's reasoning back by default (MiniMax thought ever longer on its own
  thinking: 70 to 9 min on caddy-quoted; DeepSeek unchanged). Step 3 so far: tazuna ahead of or level with each model's
  own harness on quality everywhere, faster and cheaper on DeepSeek, Sol and GLM; on GPT-6 Astra Codex is leaner (half
  the input, faster). MiniMax dropped as a target (cost and time for its result). Next lever: tazuna's input per run on
  the Responses route (whole-file reads, its test check's extra rounds) against Codex.
- 2026-10-28: 0.0.99 narrows the exported-API rule to breaking changes: Sol read the old line as "add nothing exported"
  and lost caddy-retry by it (judge 5.30 to 7.75 with the new line, level with pi); DeepSeek unchanged on prometheus and
  the panel. Lesson: a prompt rule tuned on one model is checked on the next one before it is trusted.
- 2026-10-28: step 3, GPT leg (gpt-6.1-sol at max on SubRouter's shared OpenAI Pro pools): tazuna level with stock Codex
  on quality (judge 5.69 vs 6.31, inside the line; hidden 9/13 vs 10/13) at ~0.7x the cost; pi leads (6.62, 10/13, half
  Codex's cost). tazuna's gap is caddy-retry, where its Sol runs duplicated code and edited existing tests while on
  DeepSeek it was best there: the next lever is what in tazuna's prompt or loop pushes Sol that way.
- 2026-10-28: pi joins the DeepSeek panel (stock, pi's own DeepSeek settings, retry patience raised): quality level across
  all three (hidden 79% tazuna, 77% Claude Code, 73% pi; judge 6.83/6.75/6.25, inside the 0.75 line); tazuna 9 min and
  ~$0.008 a run against 28 min/$0.018 (Claude Code) and 20 min/$0.023 (pi). Step 1 for DeepSeek: tazuna matches both on
  quality at a third to a half of the time and cost; it does not beat them on quality. Next: a second model (GLM or
  MiniMax), where the gap to find is quality, not cost.
- 2026-10-28: main item step 1 met for DeepSeek: tazuna 0.0.97 beats stock Claude Code with the same model on the same
  provider (4 tasks, 2 runs a side: judge 7.44 vs 6.62, hidden 19/22 vs 17/22, 2.8x cheaper, 2.3x faster). The key was
  0.0.97: providers drop the model's earlier reasoning, so tazuna keeps the end of long reasoning steps as a note. Next:
  pi in the same panel, then GLM or MiniMax. Corrected the same day: tazuna's caddy-tls pass (v504) had read Claude
  Code's work tree; without it hidden 18/21 vs 17/22, judge 7.14 vs 6.62 (under the 0.75 line), 3.1x cheaper and faster
  per run, Claude Code ahead on caddy-tls. Step 1 holds on hidden tests, cost and time, not on a judge margin. The bench
  jail now blocks other runs' trees, transcripts and any network but the proxy.

- 2026-10-27: SubRouter unstreamed (0.0.91) kept: LingAI caches the same either way and costs a little less a call;
  a6aa is cheap only at low load (87% cached with three runs, 22% and ~100 s calls with seven). LingAI stays the route
  key's provider; route switching now judges the cache from call 20 (0.0.92). Next: per-provider capacity in the cache
  probe (several conversations at once), then a cheap route for single sessions.

- 2026-10-26: 0.0.88 cleared by a replay of the design turn (both versions plan the gc signature change 7-9 times in
  10; a rule against it does not stop it, it only halves the riskier exported-interface change). 0.0.89 kept: a test
  check past its limit ends unverified instead of a false failure (both runs 3/3, no fix loop). Next: the API rule as
  its own A/B on all seven tasks.

- 2026-10-26: bash timeout up to 1800 s (0.0.88) kept: polling gone, prometheus -32% turns and -37% cost, judge within
  noise pooled (6.0 vs 6.35 over ten runs) but -2 on prometheus, where 3 of 4 runs changed a signature the tests call.
  Next: a measured prompt line against changing existing signatures; tazuna's verify treats its own timeout as no result.

- 2026-10-26: all of DeepSeek's reasoning goes back (0.0.85, again as 0.0.87): on seven tasks same judge as without it
  outside caddy-unix's coin flip, -31% turns, -55% cost; the window (0.0.86) was worse on both. Next: the background
  test poll loop (one turn per `sleep; tail`).

- 2026-10-24: best of two retested on one route (Luna on OpenAI Pro, both attempts scored): +0.16, not a default. OpenCode's
  free DeepSeek judged 9 or 1 in a fifth of tazuna's turns; next: compare its transcripts with tazuna's on caddy-unix and
  rclone for where tazuna's own loop spends its extra turns, then measure route switching (0.0.79).
- 2026-10-22: offline check of best-of-two with an Opus picker (30 picks from judged runs, ~4% of the 5-hour window):
  +0.17 on a pool judged 7-9, +0.77 on Luna's 2-8.5 pool; the run judged 2 never picked; one run with an extra guard won
  every pair. Next for the cheap route: build it with each attempt's test results shown to the picker, then measure.
- 2026-10-22: the cheap route's quality gate (Opus five-lens review, the cheap model fixes the findings) measured on
  rclone and both caddy tasks, 3 runs each: 6.6 against 8.2 for DeepSeek 1017 alone. Not adopted; a reviewer that asks
  a cheap model for fixes widens its patches. Next candidate for the floor: two cheap attempts, Opus picks one (no fix).
  2026-10-25: redone clean (leak guards, 0.0.83): 6.5 against 7.3 alone; the verdict stands.
- 2026-10-03: start lean (cc-mid profile) and measure everything; Opus 5.5 medium as default (best price to quality).
- 2026-10-06: the repo's own config (hooks, skills, CLAUDE.md/AGENTS.md) is respected by default, because "those configs
  exist for a reason". This gave up the lean cost advantage in repos with config; repo-lean is the attempt to get it back.
- 2026-10-07: the repo profile loaded the user's claude.ai connectors (~42k tokens per turn); fixed with
  `--strict-mcp-config` in v0.0.11.
- 2026-10-07: after ten versions, back to the two goals above; this file is the reference against drift.
- 2026-10-07: repo-lean benchmarked on five tickets: −12% cost but −0.90 judge vs same-day stock (beyond noise). Not the
  default. Open question: why the same short prompt does well in lean (6.00) and badly with Claude's tools and repo config.
- 2026-10-07: cross-harness re-run (tazuna + stock, Go tasks, Sonnet high, one judge pool per task): quality near the top.
  (The "stock got 29% cheaper" reading here was the result-event bug below, not drift.)
- 2026-10-07: full cross-harness re-run at current versions: tazuna leads on quality (within noise of OMP and stock) and is
  cheaper than all Claude Code-based rivals. An apparent +37% cost vs stock was a benchmark bug: `claude -p` emits one
  result event per background-command wake-up and the runner kept only the last; it now sums them all.
- 2026-10-08: `--diagnostics` A/B on the company tickets: identical judge, −11% cost; made the default in v0.0.13.
- 2026-10-08: `--self-review` A/B (2 tickets): +0.38 judge, +31% cost; stays opt-in.
- 2026-10-08: working rule: big benchmarks run in night windows; daytime checks cap new runs at 40% of the 5-hour window.
- 2026-10-08: Haiku 5.5 high + Opus reviewer gauge (1 ticket + 1 Go task): worse than Opus medium alone; full run skipped.
- 2026-10-08: repo-lean's gap traced to reading less (short prompt + Claude's tools); two check lines brought it to stock
  quality at stock cost (0.0.17). The default repo profile with diagnostics stays best in its pool (7.12 at stock cost).
- 2026-10-08: 5-minute prompt cache for headless runs (−10%, same judge); Bash output cap ruled out (+30%).
- 2026-10-08: repo map A/B: no gain (reads unchanged); stays opt-in.
- 2026-10-08: Sonnet explorer A/B: fewer turns, +12% cost; stays opt-in. Next cheap try: a Haiku explorer.
- 2026-10-08: Haiku explorer on all 5 tickets: −28% cost, judge within noise but lower on 3 of 5; opt-in until a third run.
- 2026-10-08: the measure is price to performance, not quality alone (user): a small judge drop for a clear saving is
  worth it, a strong reviewer can buy quality back. Haiku explorer made the default (0.0.25).
- 2026-10-08: Haiku tester A/B: −14% cost, judge −0.40, not lower on every ticket: inconclusive (user), opt-in for now,
  retest later with a second judge model. Fixed headless runs ending
  while claude was about to wake for a finished background explorer.
  Headless runs now deny permission questions (one run hung 25 min on AskUserQuestion).
- 2026-10-09: own loop (0.0.28) with DeepSeek V4.1 Flash on CheaperInference vs tazuna's default on Opus 5.5, six Go tasks
  × 1: judge 8.33 vs 7.17, hidden tests 94% vs 87%, cost $0.53 vs $4.26 (−88%), 4.5× the wall time (provider wait). Needs a
  second run before any default changes; the result mixes model and loop.
- 2026-10-09: second run each: Opus 7.17 / 7.08, DeepSeek V4.1 Flash (own loop) 8.33 / 8.20 on finished runs, max effort 8.00,
  GPT-6 Luna max 5.75. DeepSeek ≈ Opus or better on routine Go fixes at ~1/10 the cost; medium confidence (6 tasks, gap mostly
  one task). Next: engine call timeout and retry (2 of 18 runs hung), then harder tasks.
- 2026-10-11: plugins (ECC, superpowers, caveman, graphify, GStack, alone and all together): none beats stock Claude Code on
  quality or cost; plugin comparison (Next 6) answered for these five, headroom left. Sonnet 5.5 + Opus advisor: Opus-level
  judge at −45% cost (1 run) — a candidate claude-path default next to `--boss`, after a second run.
- 2026-10-11: advisor second run: Go 7.08 mean (−0.4 vs Opus default, within noise) at −44% cost, but company tickets 5.10
  vs 5.70 (Opus default) and 6.15 (stock) at $0.61 vs $2.18 per run. Stays opt-in, not the default: the drop shows on the
  work that matters most. Boss stays the cheaper Opus-quality option.
- 2026-10-11: own-loop ideas from arXiv 2609.20804 (eliding old tool outputs, a plan tool): no gain on DeepSeek, dropped.
  Calls are bound by the provider's wait, not prompt size; plan 4/7 vs 4/7 solved. Fixed on the way: the own loop's budget
  now counts per task (follow-ups had reset it) and network outages get ~4 minutes of retries.
- 2026-10-12: own loop without a time limit by default, $1 per task (0.0.39): cheap models are slow but cost cents;
  `--max-minutes` for speed. Cascade on October tasks: 13/14 solved, judge 7.79 / 8.32, $8.36 for 14 runs vs $38.90 for
  tazuna on Opus (9/14, 6.79 / 6.93). Time per task varies more by run than by setting (lazygit: 10 min or 2.7 h).
- 2026-10-12: Qwen3.8 Flash, GLM-5.3 Flash (CheaperInference, Experiential Labs) and free Qwen3.8 Flash Next: none beats
  DeepSeek on CheaperInference on price or speed. A "few turns" prompt cut DeepSeek's turns 21% and tokens 38% but not cost
  (more output). DeepSeek on CheaperInference stays the cheap step. Judge rounds now skip empty tasks and need the guard
  after a chained judge round spent extra usage.
- 2026-10-12: judge rounds cost less: one pass by default (two only for results a default rests on), with reference only,
  and `--dry-run` prints the number of Opus calls first. A cheap judge (GPT-6 Luna max, 51 patches Opus had graded): r 0.89,
  88% within one point, but the same order as Opus for two patches of one task only 64% of the time (high 66%, xhigh 62%).
  Luna max screens out clear losers (2+ points behind); Opus stays the judge for decisions.
- 2026-10-12: cascade by default with `--provider` (0.0.41). Open: the hand-over runs Opus 5.5 at medium, a default never
  measured; it only sees the tasks the cheap model failed, where effort matters most (terraform: medium 1/3 in every
  harness, max 3/3). Next with weekly headroom: the October hand-over tasks (prometheus, lazygit, telegraf) at high vs medium.
- 2026-10-12: hand-over effort measured (DeepSeek hands over after 30 min; 1 run each): prometheus medium 2/3 hidden tests,
  suite intact, $0.63; high 0/3, suite broken, $6.12. Telegraf: judge 6 both (medium broke the suite, high added an
  unrelated change), $0.44 vs $1.42. Lazygit: DeepSeek solved it alone in the high run. Medium stays: high costs 3-10x for
  no gain here.
- 2026-10-12: footprint of a whole agent run measured for the first time (`bench/agent_footprint.py`): own loop 27 MB peak
  RAM and 0.1 s CPU vs the claude path 262-282 MB and 0.6-0.7 s, on the same small fix. Goal 1's "real footprint wins come
  with the own loop" holds: ~10x less memory. Wall time goes the other way (provider wait), so speed is the own loop's gap.
- 2026-10-14: providers for the own loop: apinex bills every re-sent token in full (no cache discount) and allows 5
  requests per minute: rclone unfinished after 115 turns and $0.47 (CheaperInference: done in 39-89 turns for ~$0.02).
  Ruled out. BeatAPI caches, but only 39% of a run's input hit the cache and rclone came out 1/3 at $0.10 (5x
  CheaperInference): ruled out. OpenGateway (an "ultrafast" DeepSeek route) is unknown until funded.
- 2026-10-14: tazuna's default against the user's own Claude Code (Opus high, interactive, with the user's guidance) on 5
  of the user's company PRs: same base commit, the ticket text as it was before work started, no review step. A peer's
  round-1 Critical/Major findings on the user's PRs (19): tazuna's versions carry 9 of the 16 that apply (3 concern parts
  tazuna did not build), the user's all 19. Judge against the merged PRs (1 pass, full diffs): tazuna 6.6, user 5.6
  (better on 3 of 5; the 2 losses are where the merged PR kept a design the ticket did not ask for). No new type errors
  or failing tests in any tazuna run; $1.78 per ticket, 13-50 minutes. Defects left in both: retries and idempotency,
  other writers of the same data, erasure of new keys: what the five-lens review catches.
- 2026-10-14: own-loop speed by provider (DeepSeek V4.1 Flash max, no hand-over, 3 October tasks, both at once).
  Experiential Labs: rclone 593 s 3/3 $0.086, caddy-unix 2446 s 7/7 $0.204, caddy-retry stopped at the 90-minute bench
  limit. CheaperInference: caddy-retry 2665 s 2/2 $0.103; rclone and caddy-unix hit an empty balance (earlier runs:
  rclone 694-1575 s, caddy-unix 578-2644 s, ~$0.02 each). Experiential Labs is not reliably faster (one quick run, one
  timeout) at 4-10x the cost: CheaperInference stays the cascade's provider. Its balance needs a top-up first.
- 2026-10-16: Claude models on the own loop speak Anthropic's Messages API (thinking kept, effort set). Stripping older
  thinking to keep the context small was ruled out: Anthropic requires every thinking block of a tool-use turn, and an
  edit before a block invalidates it. Server-side context editing is the sanctioned trim (0.0.60), but clearing tool
  results made Haiku re-read and loop, so it was removed in 0.0.62.
- 2026-10-16: gateways pool upstream accounts (BeatAPI full cache misses seconds after a hit; UnoRouter names its
  account groups). Prompt caches and Haiku/Sonnet 5.5 thinking are bound to one account, so a gateway's cache rate and
  thinking continuity are the gateway's property: probe a few calls before a paid run. UnoRouter is used only through a
  group that caches, and only for open-source tasks. Its groups change price by the hour: `bench/uno_route.py` picks.
- 2026-10-16: UnoRouter caches only calls that are not streamed, so tazuna does not stream there (0.0.63).
- 2026-10-13: Gemini 4 Argon (free for a while on Experiential Labs, 832,500 input tokens per hour; paid $2/$10 per M).
  As own-loop implementer: unusable on the free tier (4 parallel tasks used the hourly allowance in 5 minutes; one task
  needs 1.6-10M tokens; free answers carry an appended ad). As judge, 63 October patches vs Opus: r 0.90, same order
  within a task 66% (Luna 64%), ~1 point more lenient. No better than Luna at 20x Luna's price: not adopted.
- 2026-10-13: reviewer recall test. Ground truth: a peer's round-1 Critical/Major findings on 5 of the user's company PRs
  (19 findings), each reviewer in a fresh repo copy at the reviewed commit, the ticket verbatim, read-only. Caught: the
  user's own reviewer prompt (precision-first, "few high-confidence findings") 4 on Sonnet high ($1.61 for 5 PRs) and 6 on
  Opus high ($5.78); a five-lens prompt (`bench/review-lens.txt`: each criterion with a counterexample, every other
  reader/writer of the touched data, partial failure and retries, lifecycle of new state, actors and variants; report
  everything with a scenario) 7 on Sonnet ($2.58) and 13 on Opus ($11.69). Held-out PRs (prompt not written from
  them, 8 findings): 1 / 3 / 3 / 5. It also caught several issues the peer only raised in later rounds. Next: the lens
  prompt as tazuna's `--review-model` prompt, measured on tickets and Go tasks (the earlier generic reviewer added scope,
  not quality).
- 2026-10-13: boss + Opus high reviewer on tickets: 5.20, same as boss, at $2.15 (the old default's price). Not adopted.
  The boss gap on tickets held in a second pool (−0.70 vs 5.90): consistent, just inside noise. Boss stays the `--run`
  default; `--no-boss` for tickets where quality matters more than cost.
- 2026-10-13: the system's TLS (0.0.28) cost every tazuna process ~4.4 MB at start, unnoticed because the roadmap quoted
  Tier 0 from 0.0.20. rustls plus a size-tuned release build (0.0.50): UI 11.6 → 7.3 MB, tool server 6.3 → 2.1 MB, binary
  4.04 → 3.35 MB. Lesson: compare Tier 0 against the last recorded line on every release, not against the roadmap.
- 2026-10-13: boss mode becomes the default for `--run` on Opus (0.0.49). Company tickets, 10 runs: judge 5.25 vs 5.90
  (−0.65, within the ±0.75 threshold) at $1.38 vs $2.18 (−37%); Go −0.13 at −32%. Quality per dollar decides. Watch:
  the ticket drop is near the threshold and sits in edge cases; a reviewer pass on the boss's diff is the next lever if
  it holds. Live sessions keep the old default (boss there is unmeasured; `--preset boss` turns it on).
- 2026-10-13: cheap explorer for Claude measured (DeepSeek V4.1 Flash via `--explorer MODEL@URL`, 6 Go tasks): judge 7.33 vs
  7.13, cost +9%, runs up to 3x longer. Opus asked 2-3 questions per task and read on its own otherwise; a slow explorer is
  not worth waiting for. Boss mode remains the claude-path lever ($2.70 vs $3.97 for the same quality).
- 2026-10-12: the benchmark kit moved into the repo (`bench/`: run, judge, guard, calibration, task definitions, results and
  diffs). Company tickets and cloned plugins stay out.
- 2026-10-11: clean benchmark (7 tasks merged after DeepSeek's release, 2 runs, judged without reference): cascade +0.7
  judge at ~1/8 the cost of tazuna on Opus. The earlier ~2.4-point lead on older tasks was mostly the judge's reference
  anchoring; the real lead is smaller but holds. Cascade stays the plan for code that may leave the machine (`--data any`).
- 2026-10-10: cascade (0.0.33, DeepSeek max first, Opus on failure): 8 of 8 tasks fully solved for $0.17, no escalation
  needed; best quality per dollar measured so far for code that may leave the machine. Next: a time budget for the cheap
  model (prometheus), a second run, then the cascade as the own-loop default.
- 2026-10-10: `--boss` on two tickets, two runs: boss + Haiku about the default's quality at 0-24% less (Go: −32%);
  boss + Sonnet no gain at higher cost (dropped). Boss + Haiku stays opt-in; quality holds, the saving on tickets is modest.
- 2026-10-10: `--boss haiku` (0.0.32, Opus only delegates, a hook blocks its file tools): Go −32% cost at the same judge,
  tickets −45% for −0.30 judge (1 run). Best quality per dollar on the Claude path so far; opt-in until a second ticket run,
  then a default candidate. Planner → executor dropped (1.6× the default's cost, lower judge). Explorer stays (off: +0.5
  judge at 2.4× cost). tazuna default vs stock Claude Code: Go −27% same judge; tickets −18%, judge −0.25.
- 2026-10-09: model picker per role added as Next 5 (user idea): public benchmarks shortlist, our gauge decides, labels
  refine. Public scores alone would have chosen wrong on three of our levers.
- 2026-10-09: Haiku tester rejudged by Fable 5.1 high (same diffs): tester lower on both judges (dimension mean −0.21 vs
  Opus −0.32 of 5), driven by T-946 (one tester run made no change); even on the other four. −14% cost is at the noise
  line, so it stays opt-in. Fable as judge leaves out "overall" on large prompts; compare dimension means.
- 2026-10-09: earlier compaction ruled out from the run log (313 runs): peak context p50 58k, p90 155k; 8.8% of read
  tokens above 80k, so ~3-5% net after the summary's cost, inside noise. Cheap `claude` levers (Next 2) done.
- 2026-10-09: Fable 5.1 xhigh reviewer gauge (T-872, 0.0.27): same judge at 3.4× cost; full run skipped, stays opt-in.
- 2026-12-17: projects inside places. The sidebar's "Projects" (folders) is now "Folders"; a user-made project lives in
  one place (Chats or a folder), and a chat belongs to at most one. Dragging a chat to another place moves where it runs
  (`claude --resume` from another folder keeps the session, checked on 2.1.346). Projects aren't global, so one name
  never means two folders. The CLI gets /project, and /resume grouped by project with m to move.
- 2026-12-31, a sound plays in the answer that names it (the user, asked whether to add it: "sure"). Models that chat put out text alone, but they write scripts that make a chime or a loop, and the player was a click away. As with pictures: `![…](x.wav)` stands there, a link that is all of its line too, a file only named in code marks has its player under the answer; a link within a sentence stays a link. Read when it comes near, never played by itself, nothing from the web. A sound may lie where a picture may (outside the project by its whole path), and in a chat of another computer it comes over as pictures do, up to 16 MB: until now only what lay in tazuna's own folder did. Not taken: MIDI (it names notes, not their sound, and would need an instrument bank), and the phone, which names the sound; that comes with the rest of what was made.
- 2026-12-31, every model that makes something is listed, none held back (the user: "you should include ALL models. dont try to hide any"). 0.35.0 dropped by name what was uncensored, for changing pictures alone, or a batch: a choice of ours that nobody was told of, and wrong besides (Mortera's list says Muse Image 2 takes pictures alone; it draws from words). What one cannot do is now said on it instead. Counted against the lists of the day by a test (`TAZUNA_LISTS`): OpenRouter 78 of 78, SubRouter 80 of 80, Mortera 16 of 16, Antseed 205 of 205. Not listed under voices: models that hold a spoken conversation (GPT Audio, Gemini's native audio), which answer a text and do not read it
- 2026-12-31, Antseed for pictures and voices: the seller is named in each request, the cheapest first, so that the price shown is the price paid; its gateway alone would weigh trust against price. For a seller with a price from … to …, the higher end. The next seller is asked only where one is gone or busy, never where one refused, and never at over 1.5 times the price; one that gives it away is never replaced by one that charges. It states no cost for a picture, so the card has the list's price. Neither Antseed nor Mortera has music (1,222 and 122 models)
- 2027-01-01, one page for every model that isn't the one you talk to (the user, after a clickable preview: "lets do that"). Subagents, listening and making each had a place of their own; now it is Settings, Models by job, with one row and one list for all. Listening moved there, its own row is gone.
- 2027-01-01, a model that looks at pictures for one that takes none (`see`, src/see.rs), built as `hear` is: off until picked, and only after it read five digits in a test picture, since some providers lose the picture and the model describes one all the same. Small value today: of the models we use only GLM 5.3, DeepSeek V4 Pro and V4.1 Flash at Mortera take none. Whether one sees is read from the providers' lists; where they differ, a side needs four times the other. Who describes best is not tested.
- 2027-01-01, a role of a build has a time: when it helps (the default), at the end of every build, or only when asked. The lead reads it with its roles; no model is asked whether it is time, which would cost a call each turn.
- 2027-01-01, Homebrew tap (`suwandre/homebrew-tap`) and WinGet (`suwandre.tazuna`) packaging: updated `packaging/render.py` to Homebrew `on_arm`/`on_intel` + `license :cannot_represent` and WinGet v1.28.0 schemas, added `.github/workflows/packages.yml` (isolated from `sign.yml`) to automate tap pushes and `microsoft/winget-pkgs` PRs on CLI releases, and taught `tazuna upgrade` to steer Homebrew/WinGet-managed installs to `brew upgrade` / `winget upgrade` unless `--force`.
- 2027-01-01: added `tazuna acp` (ACP v1 JSON-RPC 2.0 stdio agent server) so ACP-compatible editors/IDEs (Zed, JetBrains, Neovim) can drive tazuna directly without a custom plugin. Supports `initialize`, `authenticate`, `session/new` (with absolute `cwd`, `additionalDirectories`, and stdio/HTTP `mcpServers` written to a private `0600` temp file removed on `Live::drop`), `session/set_mode`, `session/prompt` (text, embedded text resources, resource links, streaming text/thinking/tool calls/plan/usage updates, and interactive `session/request_permission`), `session/cancel`, and `session/close`. Honors per-repo trust gates and `--data trusted|any`.
- 2027-01-02, one ground for the whole window, the default from 0.41.0 (the user sent a picture of a very calm window and asked for a decision; looks to choose from on a clickable page, then four rounds with their word on each: "#3", the dots). The sidebar is slim with every part of the full one, what stands at the right is a card as large as what is in it, the figures stay under the message box and go only while Work shows them. The look of before stays as "Sheet", the sidebar of before as "Full". Rules in desktop/DESIGN.md, checks in desktop/review/quiet.cjs.
- 2027-01-02, all conversations are a window in the middle (the user, a few hours after 0.41.0: a slim sidebar that opens to the full one and is shut only by the button that opened it "is a bit not great UX wise"; "a modal in the middle of the app, like when opening settings"). The slim sidebar never opens wide any more; the full one stays a setting. Places at the left and one line a conversation at the right, not the old list in a wider box: there the folders stood under the twenty newest. ⌘K stays the search of everything, the messages too; the window is for looking through the places, and hands over to ⌘K for what was said.
- 2027-01-02, a conversation goes on as what it was: an agent's stays an agent's when the window opens it, also outside a project, where every process starts as a plain chat (the user asked a chat begun on another computer for tazuna's browser; opened on the Mac it had no tools at all and said so, six times in two days). The run log says it (`handed`, and an older log by its first run), the core decides it on opening, and a new chat there is a plain one as before. Two nets beside it: a plain chat that says it has no browser or shell hands the message over, and an agent reached from the phone or another computer knows that the browser is in the desktop app (about 70 tokens, there alone). The page on the other computer, driven by the agent there, is a job of its own and not begun.
