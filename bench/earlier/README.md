# Picking up an earlier conversation

The question: when a new conversation continues an earlier one (the window's `@` and "Continue in a new conversation",
the terminal's `c` in /resume), is the summary tazuna sends today enough, or should the model be able to read the
earlier conversation itself? ROADMAP's decision log (2026-12-07) left a read-only lookup out of 0.3.0 because "the
summary carries every message and final answer already". That holds until a conversation passes 16,000 characters of
summary (then its middle messages go) or an answer passes 2,500 (then its middle goes), and command output is never in
it. This bench measures what that costs, and what a lookup costs instead.

## Arms

`TAZUNA_EARLIER_TOOL` picks the arm. Since 0.9.0 unset is `with` (CHANGELOG 0.9.0); before it was `summary`.

| Arm | Setting | What the model gets |
|---|---|---|
| `none` | no `--earlier` | nothing from the earlier session (the floor) |
| `summary` | `off` | the summary (at most ~4,000 tokens), as before 0.9.0 |
| `with` | `1` (or unset) | the summary, one line naming the `earlier` tool, and the tool (the default) |
| `pointer` | `pointer` | about 120 tokens naming the conversation, and the tool |
| `today` | nothing picked, `TAZUNA_RECALL=0` | nothing: the agent has to dig through claude's transcripts (0.12.0) |
| `search` | nothing picked, `TAZUNA_RECALL=1` | nothing, and the tool that searches the project's conversations |

The `earlier` tool (src/recap.rs) reads the picked conversation from its recordings: without a message number a list of
its messages, one line each; with one, that message in full (what the user wrote, each step with its output up to 2,000
characters, the whole answer). It is offered only to a conversation that starts with the pick, on both paths: the claude
path's lean tool server (`mcp__lean__earlier`, pre-allowed; the repo profiles get a server with this tool alone, named
`tazuna_history` since 2026-12-24: Opus 5.6 called `mcp__lane__earlier` in 3 of 5 runs) and
the own loop's tool list. A conversation already under way keeps its tools, which its cached prompt starts with, and gets
the summary alone.

## Cases

One synthetic working session of 26 messages on a small billing service (`cases.py`), the same for every arm, written
into each run's own HOME as tazuna records a session. Each follow-up task needs a fact from it:

| Case | Where the fact is | In the summary |
|---|---|---|
| `latest` | the answer of message 25 | yes (the control) |
| `middle` | the answer of message 3 | no: the message is left out |
| `output` | the output of a command in message 6 | no: command output is never in it |
| `long-answer` | the middle of message 21's 5,500-character answer | no: cut out |
| `stale` | message 24 read a value that has changed on disk since | the old value |
| `cutoff` | message 3 again, as a change with a hidden check | no |
| `unrelated` | nothing: a small change (what the tool costs when unused) | n/a |

The `short-*` cases ask the same on the session's first 6 messages (`SHORT`), whose summary holds all of them: what the
pointer loses where the summary is whole (`short-middle` needs message 3; `short-output` command output, still not in it).

The `r-*` cases pick nothing: the message only refers to earlier work ("the other day we…"), and the run's HOME holds four
other conversations of the project around the right one (`OTHERS`), as recordings and as claude's transcripts, so that both
arms can find it. `r-middle`, `r-output`, `r-long` and `r-cutoff` need the same facts as above, `r-never` asks for something
never discussed (saying so is the pass) and `r-unrelated` needs nothing. They run in the arms `today` and `search`.

Answers pass when they state every fact in the case's `must` list; changes pass the hidden check, run in the repo after
the run. Each row also records tokens, cost, the `earlier` calls, the characters sent and whether the arm ran as planned
(`arm_ok`: a pick went, the tool offered where the arm has it).

`run.py --offline` checks all of this without a model: it runs `tazuna --run --earlier` against a stand-in claude and a
loopback Chat Completions stand-in for the own loop, asks the tool server directly, and fails if a case's fact is in
the summary when the case says it is not (or the other way round), or if the tool is offered in the wrong arm.

## Running it

```sh
cargo build --release
python3 bench/earlier/run.py --offline
python3 bench/earlier/run.py --dry-run --runs 2                    # the number of runs
python3 bench/guard.py &                                            # the claude plan: the guard first
python3 bench/earlier/run.py --model claude-opus-5-5 --effort medium --runs 2 --round opus-m
python3 bench/earlier/run.py --report --round opus-m
```

An own-loop provider needs `--extra="--provider URL --key-env VAR --data any --price IN,CACHED,OUT"` (with `=`: the value starts with `--`) and `--cap-usd`
(the guard meters the claude plan only). A sign-in route: `--signin devin` gives each run's HOME a Devin
sign-in record of its own (confirmed, the model's entry, no email) and links the Devin CLI's `credentials.toml`, never
copied; with `--extra="--no-boss --data any --provider https://server.codeium.com --key-env TAZUNA_SIGNIN_DEVIN
--no-escalate" --model swe-2-1-xhigh` (a free model: its rows say $0, so compare tokens, and a cap of $0.01 stops the
round if one ever costs). Each run gets `~/bench-homes/earlier/ROUND/CASE-ARM-REP/{home,repo}`, removed
after the run unless `--keep`; claude's state comes from `--claude-home` (its `.claude.json`, no credentials). Results go
to `results.jsonl`; a rerun of a round skips the rows it has.

`real.py` runs the same arms on your own conversations (pick, dump, show, run, report: see its docstring); the
conversations, the questions and the results stay in `~/bench-homes/earlier-real`, never in the repo.

A run that reads tazuna's data folder in its own HOME (`../home/.local/share/tazuna`) finds the earlier session's
recording there; such rows get `leak` and the report leaves them out. A leak is a tool input or output naming that folder
or showing a recording line, or a pass the arm has no way to (no pick on a case that needs one, the summary alone on a
case whose fact is not in it: `grep -rho` prints neither). Known gaps: runs are not jailed (realwork's `BENCH_JAIL`), so a run could in principle read a sibling run's folder; the
synthetic session has no thinking blocks or subagents; one session and one repo, so a lead on one case is one fact.

## Finding it with nothing picked (2026-12-24)

Rounds `recall-opus-low` and `recall-opus-low-2`: Opus 5.6 at low, Claude Code 2.1.357, 38 runs, $4.57 at API prices. `today`
is the runs of both rounds, `search` the second round's: in the first the server was still called `lean` and the model wrote
`lane` in 3 of 5 runs (5 of 5 right all the same, 38 s, one of them digging too).

| Arm | Right | Seconds, mean | Cost, mean | Read raw transcripts |
|---|---|---|---|---|
| `today` | 15 of 15 | 59.4 | $0.125 | 15 of 15 |
| `search` | 15 of 15 | 20.8 | $0.117 | 0 of 15 |

Unused (`r-unrelated`) the tool costs 11 to 21 tokens of about 21,200: claude shows its name alone until it is asked for.
Known gaps: `today` had five short transcripts to dig through, far fewer than a real project, so the lead is likely larger
in use; one repo and one set of conversations; no model on the own loop yet (`--offline` checks it without one).

## A chat named by its ID (2026-12-29)

`named.py` asks about a chat the message names ("as in chat k7m2p"), through `tazuna app-server` as the window sends it: `tazuna --run` takes no IDs. The conversations and facts are the ones above; twelve cases, one about a chat of another project, one about two
chats, one never discussed, and four whose answer is at the end of the chat, spread over it, or in the full summary and cut off in the outline. Arms: `named` (the outline; since round `r2` with the search inside a named chat, as in 0.26.0), `full` (the 16,000-character summary), `before` (0.25.0: the tool alone) and `words` (no
ID). Round `r1`, 80 runs each: Opus 5.6 at low, $4.89 at API prices, and DeepSeek V4.1 Flash at high in a sandbox, $0.02. The ten cases about the long chat, two runs each (`words` has four of them):

| Arm | Opus: right | cost | seconds | steps | DeepSeek: right | cost | seconds, median |
|---|---|---|---|---|---|---|---|
| `named` | 20 of 20 | $0.0561 | 7.4 | 3.9 | 20 of 20 | $0.00026 | 12.6 |
| `named`, round `r2` with the search | 20 of 20 | $0.0591 | 7.6 | 4.1 | 20 of 20 | $0.00020 | 10.4 |
| `full` | 20 of 20 | $0.0863 | 7.6 | 3.5 | 17 of 20 | $0.00033 | 18.0 |
| `before` | 20 of 20 | $0.0666 | 11.2 | 8.9 | 20 of 20 | $0.00033 | 14.5 |
| `words` | 8 of 8 | $0.0549 | 12.6 | 6.8 | 8 of 8 | $0.00019 | 11.9 |

The three misses of `full`: it leaves out the middle of the chat, and the model took what it had for all there was. The outline names every message, so it looked. On the chat of another project `before` was wrong in 3 of 4 runs, once with a confident answer from the
wrong chat. `short` and `elsewhere` came out cheaper in `named` than in `full` though both send the same words there: the plan's cache still had them from the runs before, so those two are not in the table. A message without an ID is sent as before,
byte for byte, by both ways. Asked afresh in `r2` they cost $0.032 a question, what `before` cost. One DeepSeek run of `r2` (`elsewhere`) is left out: the provider was silent for 39 s and the driver ended it.

The same twelve questions as in `real.py`, about four real chats of 15 to 24 messages with long answers, each naming its chat by its ID (Opus 5.6 at low, the plan; the chats and answers stay out of the repo). Means over the questions, one or two runs each:

| What went along | right | cost | fact in the summary | fact elsewhere | seconds | steps |
|---|---|---|---|---|---|---|
| The full summary (up to 16,000 characters) | 15 of 15 | $0.254 | $0.129 | $0.316 | 7.5 | 4.1 |
| The outline (up to 6,000) | 24 of 24 | $0.212 | $0.223 | $0.207 | 8.4 | 4.3 |
| The outline, and a search in that chat alone | 24 of 24 | $0.170 | $0.161 | $0.175 | 8.0 | 3.8 |

What made the outline dear was one habit: the model read whole messages (30,000 characters each, with their steps) before it looked for the words. So `query` with `conversation` looks in that chat alone and gives five places with some 700 characters around each, and
the line that names the tool says which way is short. The full summary stays cheaper where the fact is in it, and nobody knows that before asking. Known gaps: one or two runs a case, four chats of one user, and costs that move with the plan's cache (one run in 24
of each outline arm found all of it warm).

## Deciding

Per `bench/LOOPS.md`: compare per case before pooling, show the spread of the two runs, and check `arm_ok` and the
`earlier` calls (a tool arm that never called the tool measured nothing). A lookup arm earns its place if it passes the
`middle`, `output`, `long-answer` and `cutoff` cases that the summary misses, without losing `stale` (reading the old
value and trusting it) or costing more on `latest` and `unrelated` than the redo it saves (effective cost, docs/WORKING.md).
