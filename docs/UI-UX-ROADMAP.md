# UI/UX roadmap · desktop and CLI

Resume here after review 55 (2026-12-25): the round after Sign-off, both clients beside seven harnesses, everything on its list built and released in 0.17.0. Before it, all 21 groups below
were done, approved and released: P0 to D3 in 0.10.0, D4 to D9, C1 to C6, S1, S3 to S5 and Sign-off in 0.11.0. What needs a person is left (end of reviews 49 and 55). Record each result with the version,
platform and evidence. A check is not a request to add a feature. Keep the comparison IDs stable; the original captures
are local, not a dependency of this roadmap.

Keep the small footprint and the paper-like desktop in [DESIGN.md](../desktop/DESIGN.md). Prioritize preserving
work, readable answers and honest cost receipts over decoration. Compare first-run guidance, keyboard navigation and
recovery against other harnesses on the same tasks, not screenshots alone. See [project goals](../ROADMAP.md).

## Accepted comparisons

Each row lists the comparisons in ID order. These are 73 decisions, not 73 individual test cases.

| Release | IDs | Changes |
|---|---|---|
| 0.6.0 | A01–A05 | Start page, many attachments, command menu, draft preservation, Shift+Enter |
| | A06–A10 | Missing file, queued message, queued text recovery, model selection, search reset |
| | A11–A16 | Reading and code, receipt, switching review lines, resuming drafts, split diff, progress |
| | A17–A22 | Whole-file search, nested Escape, work panel, terminal search, subagent hierarchy, reduced motion |
| | A23–A30 | Appearance, typography, spending details, General, Privacy & spend, Providers, Tools & plugins, About |
| | A31–A36 | Zen welcome, provider setup, empty login search, 80-column model list, empty model search, spaced paths |
| | A37–A40 | Local Markdown links, recovery after errors, working and editing states in Cockpit |
| 0.7.0 | N41–N45 | Start page, command selection, search scope handoff, stale hits, failed searches |
| | N46–N52 | Cap validation, cap removal, picker layout, Plan, Loopback, Servers, endpoint validation |
| | N53–N58 | Markdown tables in both clients, code wrapping, copy failure, sidebar actions, plan receipts, reversible folding |
| | N59–N64 | Side draft docking and close protection, narrow diff layout, next unreviewed, progress recall, diff retry |
| | N65–N69 | Approval scope, Zen paths, CLI Markdown, compact receipts, grapheme editing |
| | N70–N73 | Resume guidance, empty search hints, Cockpit status, short split panes |

## Remaining checks

Review 27 counted 118 outstanding items, grouped below. The starting point is 0.7.0, not the older review checkout.

- [x] **P0 · Interruption.** Exit mid-send; check queue ordering across crashes, simultaneous provider failures and
  pasted images still in flight when switching threads. Done in review 28: results below.
- [x] **D1 · Art direction.** Assess every screen in grayscale, disabled and pressed combinations, radii and shadows,
  and each accent against each background. Done in review 29: results below.
- [x] **D2 · Composer.** Native drag overlay and picture selection, partial multi-file paste order, arbitrary undo,
  long drafts and overlapping menus at every size. From review 29: a menu with no room below its button covers the button
  (Usage's range), and the menu of where a conversation runs opens 9 px right of its pill. Done in review 30: results
  below.
- [x] **D3 · Reading.** Long answers, high-rate streaming stability, cross-platform MathML, selection across folded
  turns and opening code in a real editor. Done in review 31: results below.
- [x] **D4 · Navigation.** Hundreds of chats, duplicate and nested folders, simultaneous group updates, native context
  menu order and persistent pinned chats. Done in review 32: results below.
- [x] **D5 · Models.** Effort levels per route, offline refresh, changing prices, pinned-route comparison and identical
  IDs across resellers. Done in review 33: results below.
- [x] **D6 · Review.** Large diffs, renames and binary transitions, generated-only diffs, external edits during
  confirmation, stage/revert outcomes, comments across revisions, collapsed-file search and word-level colours. Done in
  review 34: results below.
- [x] **D7 · Work.** Stop a native terminal, exit or lose its folder, platform clipboard shortcuts, ANSI palettes,
  flooded output, agent details and back, agent failure and cancellation, concurrent attention, PR check failures
  and minimum width across tabs. Done in review 35: results below.
- [x] **D8 · Settings.** Zoom and fonts, auto-compact thresholds, failed routing saves, data policy, key validation,
  usage configuration, MCP and hook edits, plugin import and enable, date ranges, extreme amounts and empty accounts. Done in review 36:
  results below.
- [x] **D9 · Motion.** Hover and press timing, dialog and menu exits, rapid sidebar reorders, streaming frames,
  copy feedback, error reveal, completion transitions, competing motion and idle CPU/animation budget. Done in review 37:
  results below.
- [x] **C1 · Welcome.** No configured provider, fresh onboarding and alternative mark alignments. Done in review 38:
  results below.
- [x] **C2 · Transcript.** Long tables, nested lists, long commands, all tools expanded and screen-reader use. From review
  34: `/diff` under the user's git settings, and renames. Done in review 39: results below.
- [x] **C3 · Cockpit.** Switch designs mid-scroll (what is read stays in place since review 39), wide empty dashboard
  alternatives and long-run metric accuracy. Done in review 40: results below.
- [x] **C4 · Pickers.** Mixed mouse and keyboard navigation, minimum-width forms, long provider filters and model
  disambiguation in very short panes. From review 32: `/resume` doesn't show which conversations are pinned. From review
  33: `/model` doesn't put one ID's providers together, and doesn't show each one's effort levels. From review 36:
  `/login` saves a key without asking its provider first, and has no way to remove one. Done in review 41: results below.
- [x] **C5 · Writing.** Image visibility, paste expansion, word-wise Vim movement across combined characters,
  cursor styles and keyboard protocols. Done in review 42: results below.
- [x] **C6 · Working.** Prolonged waits, retry types, resuming stopped tools, queue permutations and parallel approvals. Done
  in review 43: results below.
- [x] **S1 · Receipts.** Combined change and verification report; exact paid totals with mixed price sources. From review
  33: a run on SubRouter is counted at the lowest price of the providers behind it, so its receipt and the spend cap can
  be too low. Done in
  review 44: results below.
- [x] **S3 · Continuity.** Handoffs both ways with directory and effort intact, last task, concurrent edits and an
  explicit CLI-to-desktop shortcut. Done in review 45: results below.
- [x] **S4 · Recovery.** Exit during provider wait, crash while editing, scroll position after closing a core and
  failed sends with partial attachments. Done in
  review 46: results below.
- [x] **S5 · Empty and error states.** First launch; no projects, provider, terminal, conversations or usage;
  expired login, rate limit, offline, unavailable model, update failure, failed verification and interrupted work. From
  review 41: a message sent in the first half second, before tazuna knows that Claude is signed out, fails with the reason but
  doesn't go back into the box. Done in
  review 47: results below.
- [ ] **Sign-off.** Native packaging, cross-harness measurements, CPU and memory profiles, manual screen-reader pass,
  independent frame review and native desktop competitor sessions. Record release smoke tests separately. Done in review 48 as far as it goes
  without the user; what is left is at the end of its results below.

## P0 results (review 28, 2026-12-22)

0.9.0 against the changed build, on macOS (arm64): the real core with a scripted model on 127.0.0.1, the desktop's built
window over a bridge in Chromium and WebKit, the terminal in a pty. $0. "Crash" is SIGKILL.

| Check | 0.9.0 | Now |
|---|---|---|
| Quit or crash 60 or 400 ms after a new conversation's first message | Words in no box, conversation in no list | In the box, or listed with its reply cut off |
| Crash in a first reply, two queued and one half typed | Conversation not listed, its queue out of reach | Listed as "Unsent"; all three in its box, in order |
| Terminal: ctrl-d, closed window, kill in a reply | First reply: nothing to resume. Later: queue and typed text lost | Resumable; queue back in the box |
| Closed terminal or crash while the own loop works | It went on alone, running commands and writing files | It stops |
| The core dies with the window open | "Working" for good; new messages queued behind it | Says it stopped; Reopen, or just send |
| Three conversations' providers fail at once, two queued each | All six sent into the outage | One try each; the rest on hold until a reply comes or Send now |
| Images still being saved when another conversation opens | Lost | In the box they were pasted in |
| Three images saved out of order | Attached in the order the saves ended | In the order pasted |
| Typing on while a new conversation's first reply begins | The rest went in front of the beginning; a key could be lost | Every key, in order |
| Another conversation opened at the paid-model question | Send sent the message to the one on screen | The question closes, its words go back in their box |

Known limits: in the terminal on Claude, claude's own queue still goes on after a failed reply. Text typed in the
terminal's box and not sent is lost on SIGKILL or a power cut. On the Claude path, a killed core leaves `claude` to
finish the turn it is in (read from the code, not run: it needs paid calls). Windows and Linux were not run. After a
crash in the first moments, a message can be both in the box and in the listed conversation.

## D1 results (review 29, 2026-12-22)

55 screens in light and in dark, each in colour, in grayscale and under all six accents, and every kind of control on
them at rest, under the pointer, pressed, focused and switched off. The desktop's built window over the fixture bridge,
in WebKit and Chromium on macOS. "Before" is 0.9.1 with P0. $0.

| Check | Before | Now |
|---|---|---|
| Accents against each background, both themes | All six pass | The same |
| Grayscale | Holds, but for a failed lane in the lanes menu, told by its dot's colour alone | It says "error" |
| Kinds of control that answer a press | 51 of 224 | 196 of 223; the rest are choices that move by themselves, and links in text |
| Words on what cannot be used | Five strengths of fading, down to 1.6:1 | One flat look, 4.9:1 or more |
| Switches | Off 1.5:1; on in dark, a white knob at 1.7-2.6:1 | 3:1 or more, and told apart by shape |
| The chosen row of a list | A ring in some, an edge in others; lost its fill under the pointer | The accent's edge in all, the fill stays |
| Rows in menus, the picker, the / and @ menu | Square, edge to edge in a round box | Inset and rounded, as in the sidebar |
| Segmented in dark | The chosen key darker than its track | Lighter, as in light |
| Radii and shadows | One shadow of Tailwind's own, on the switch | Only what DESIGN.md lists |

Found on the way: "Chat" cut to "C…" on the start page, the picker's prices 8 px off their heading, a failed reply's two
actions run together, a dead Diff button on an undone turn, and the bars for plan use at 1.8:1 (now 2.3:1 light, 2.7:1
dark; they have no words on them, and a legend). All fixed. The rules are in DESIGN.md under States.

Known limits: under a dark popover's pointer the row's fill is faint (1.12:1), because faint text has to read on it. The
native Windows and Linux windows were not looked at.

Workflows (80) and journeys (66) pass in both engines. The sweep fails the same 130 known steps before and after.

## D2 results (review 30, 2026-12-22)

The desktop's built window over the fixture bridge, in WebKit and Chromium on macOS; menus at five window sizes, from
768 × 480 (the smallest window at the largest text) to 1440 × 900, on the start page and in a conversation, with an
empty box and with 60 lines. Reading copied files was tested natively on a clipboard of its own. "Before" is D1's
build. $0.

| Check | Before | Now |
|---|---|---|
| Undo after completing a file name (WebKit) | Stopped there; redo wrote old words into the message | A step at a time, both ways |
| Undo of an attachment, a recalled prompt or a sent message | Not possible; after sending, old text came back | Undone; a sent message leaves nothing |
| An image, a PDF and a text file pasted together | Only the image, without a word | All three, in order |
| Some of several files fail | "Could not attach the image" | Each one that failed is named |
| HEIC, TIFF or SVG pasted | Saved as they were under another name | PNG where the engine reads it, else by its path |
| Files picked while another conversation opens | Lost | In the box they were picked for |
| Selected text or a link dragged over the window | "Drop files or images to attach", then nothing | No offer; a drop says that only files work |
| Files dropped while Settings is open | Went into the hidden box | Ignored, and no offer to drop |
| Typing after a pick, a drop or removing an attachment | Went nowhere until a click in the box | Goes into the box |
| A paste larger than the storage left | Vanished | Stays, and says it isn't kept |
| 60 lines recalled, completed or reopened | The caret at the end, the first lines in view | The caret in view |
| `/` on the start page, windows up to 1100 × 700 | The menu lay on the line being typed | Beside it, three rows or more |
| `/` menu up, then a button's menu opened | Both at once | One |
| A second click on a button | Its menu closed and opened again | Closes |
| Model picker at 768 × 480 | One row and a half | The window's height |
| Usage's range | Covered its button | Beside it, scrolling where it must |

Typing holds up in long drafts: 14 ms of work a key at 200,000 characters, 62 ms at a million (13 and 57 before).

Known limits: dragging and pasting were driven through the bridge, not by hand in the packaged app. The Windows
clipboard code was only type-checked, Linux's only read against its library. In the Mac's Edit menu, Undo takes the
same steps but stops where the browser's own list of edits ends; ⌘Z goes all the way. At 768 × 480 the model picker and
the permission menu lie over their buttons on the start page, because no side has room.

`review/composer.cjs` checks all of this (226 checks in each engine; the build before fails them for these faults). Workflows
(80), journeys (66), P0's 64 checks and D1's 1,650 pass in both engines. The sweep fails the same known steps before and
after; its Usage range steps depend on the hour, so run both builds at the same time.

## D3 results (review 31, 2026-12-22)

The desktop's built window over the fixture bridge, in WebKit and Chromium on macOS: answers of up to 120,000 characters
written 20 times a second, 40 formulas, 16 kinds of long or wide content, selections across turns with folded steps.
"Before" is D2's build. $0.

| Check | Before | Now |
|---|---|---|
| Raw marks while an answer is written | In half the updates of bold text or a link, 8 of 11 of a quote | None |
| The reply ends while you read its middle | The page moves 210 px | Stays, at every frame of the fold |
| A new turn while you read up in a long conversation | Moves about 2,000 px | Stays |
| Show 40 earlier messages | What you read moves about 12,000 px | Stays |
| A scroll of a few pixels up while it writes | Pulled back at the next update | Enough to stay |
| A message sent from up the page | Added out of sight | The page goes to the end |
| Dragging a selection while it writes | The page runs from under it; Chromium loses the selection | Both stay |
| A copy over several answers | No list numbers or ticks, formulas in pieces, "Wrap" in it | As on the page |
| 40 common formulas | 21 wrong | All drawn; unknown commands show their TeX |
| Matrices and tall brackets | Rows on top of each other; in Chromium, small brackets | As tall as what they hold |
| A formula wider than the column | The whole conversation scrolls sideways | It scrolls by itself |
| Lists and code in quotes, paragraphs in a list item | Shown raw, or run together | Read as such |
| Open in an editor on a Mac without its command on the PATH | The file, not the line | The line |
| `a.ts:12-20`, `a.ts#L12`, `app/[id]/page.tsx:12` | Plain text | Open the preview |

Work per update, WebKit and Chromium: 40,000 characters after 20 turns, 13 → 10 and 9.1 → 6.0 ms; a short answer costs
the same as before. What is left is mostly the bridge handing over the whole text.

Known limits: no editor was opened; how each is started is tested on a made-up apps folder, and the Windows code was
only type-checked. The formulas' fonts on Windows (Cambria Math) and Linux were not seen. An answer that really has a lone
`**` shows it once its paragraph is done. A table's columns still widen as its rows come.

`review/reading.cjs` checks all of this (67 checks in each engine; the build before passes 29 in Chromium and 27 in
WebKit). Workflows (80), journeys (66), P0's 64 checks, D1's 1,650 and D2's 226 pass in both engines. The
sweep fails the same 168 known steps before and after.

## D4 results (review 32, 2026-12-22)

The desktop's built window in WebKit and Chromium on macOS, over a stand-in for the core's lists: 394 conversations in
five folders (two called "app", one inside another), 30 folders, 90 removed conversations. Then the same actions on the
real core with a stand-in model, over restarts. "Before" is 0.10.0; the change sits on 0.10.1. $0.

| Check | Before | Now |
|---|---|---|
| An old conversation, searched by its title | Not found past the newest 30 of a folder | Found |
| A word said in an old one, or late in a long one | Not found | Found |
| Two folders called "app" | Alike in rows, header, palette and Move to | "client-a/app", "client-b/app" |
| Opening a conversation | Its folder jumps to the top | No folder moves |
| Opening a 13th folder | The oldest leaves the list | Up to 100 stay |
| One folder by two paths | Listed twice, with its conversations | Once |
| Delete a project of 35, then Undo | 15 come back | 35 |
| Rename or move a project onto a taken name | The two become one | Refused, and says so |
| Two changes in the same moment | The last one stays | Both |
| A project made in the terminal or another window | Shows after a restart | Shows when you come back |
| Right click on a working conversation | The web page's menu, or none | Pin, Rename, Close |
| Order of the menus | Remove in the middle; another order under the folder | One order, what takes away last |
| Pinned conversations | None | On top, over restarts, moves and replies |
| Unfolded folders after a restart | All folded | As you left them |
| Leaving a rename by a click elsewhere | The name is lost | Kept |
| Tab through the list | Two stops or more for every row | One, and the arrows inside |
| Dragging to a folder out of sight | Not possible | The list scrolls, the folder opens |
| Put back one of 90 removed | The newest 30 | All |

Hundreds of rows cost nothing while an answer is written: 1 to 4 ms per update beside 341 rows, before and after.

Known limits: the drag was driven through the browser, not by hand in the packaged app. The lock on two changes at once
was tested on macOS; a disk that knows no locks behaves as before. An older tazuna doesn't show pins, but keeps
them.

`review/navigation.cjs` checks all of this (69 checks in each engine; 0.10.0 passes 24 in Chromium and 25 in
WebKit). Workflows (80), journeys (66), P0's 64 checks, D1's 1,650, D2's 226 and D3's 67 pass in both engines.
The sweep fails 166 of the 168 known steps; the two others depend on the hour.

## D5 results (review 33, 2026-12-22)

The desktop's built window in WebKit and Chromium on macOS, over a stand-in for the core's lists, and the real core with
the providers' public lists (4,320 rows, stand-in keys), offline and online. "Before" is D4's build. $0.

| Check | Before | Now |
|---|---|---|
| Models listed as free that cost money | 9 | 0 |
| GLM-5.4, searched | Its providers apart, among other models | Together, with levels and prices |
| Where else the current model runs | Search by hand | "Compare 4 providers" |
| The effort of a model you come back to | The provider's default | The one you chose there, over a restart too |
| A provider without the level in use | Some started with thinking off | The nearest level that thinks |
| Eight pins | Six, by name alone; one without a key disappears | All, with provider, levels and price; it says why |
| One task on your pins | Pick them again in a list | Chosen already |
| A pin's price moved | Nothing said | "was 1.4 / 4.4", once |
| An open conversation's price moved | Counted at the old one | At the new one, and said |
| The question before a paid model | Once, at any later price | Again at over 1.5 times the price agreed to |
| Lists that arrive while you choose | The rows move under the pointer | They hold still |
| A provider that is down | "ready", nothing said | The age of its list, why, and Try again |
| Two public lists on a slow line | Time out at 15 s | Read (980 → 90 KB, 2 MB → 210 KB) |

On the full list, opening the picker takes 48 ms in Chromium and 75 ms in WebKit (48 and 70 before), a letter typed 16 to
24 ms (16 to 20).

Known limits: a provider may run its own version of a model under the same ID, and the picker can't tell. SubRouter's
price is the lowest behind it, not the one you will pay (S1). The terminal has the prices and the remembered levels,
and the groups since C4. A real provider's outage was not tried, only a machine without a network.

`review/models.cjs` checks all of this (74 checks in each engine; D4's build passes 26). Workflows (80), journeys (66),
navigation (69), P0's 64 checks, D1's 1,650, D2's 226 and D3's 67 pass in both engines; navigation's drag over a folded
folder failed once on a busy machine and passed twice after. The sweep fails the same 166 known steps before and after.

## D6 results (review 34, 2026-12-22)

The desktop's built window in WebKit and Chromium on macOS over the real core, offline, in made-up git repositories: renames,
binary files, 11 git settings, odd names and encodings, a subfolder, a merge conflict, a submodule, a linked file, a folder
without git. "Before" is D5's build. $0.

| Check | Before | Now |
|---|---|---|
| A renamed file | One deleted, one new | One file, "old → new", only what differs |
| A binary, empty or newly executable file | A blank card, or "A binary file" | A sentence: what changed, sizes |
| What is staged | Not shown | Per file and piece, with Unstage |
| Stage a piece, then revert it | It stays in the next commit | Gone from both |
| Revert | For good | Undo |
| The file changed before the second click | Refused, noted behind the pane | Nothing written; a message, and the file as it is |
| Git refuses (locked, conflict, submodule) | Noted behind the pane | Said in words |
| The agent edits while Review is open | Old lines until it is opened again | Read again, the place holds still |
| Viewed after a change | Taken back for every file | For the files that changed |
| A comment, then lines added above | Gone from the page, sent with the old number | On its line |
| A comment whose line changed | The same | On top, sent, and says so |
| Find a word in a folded file | "No matches" | Found, and opened |
| Two words changed in a line | No mark, or one from first to last | One each |
| Only generated files changed | Listed as any others | Listed, and says that no one edits them |
| 20,000 changed lines | 340,000 elements, 550 to 2,067 ms | 11,000 at most, 27 to 120 ms |
| Files after the first 2 MB | Left out, nothing said | Listed; a big one opens alone |
| 2,000 new files | 6,981 ms | 218 ms |
| A project in a subfolder | Stage and Revert outside it do nothing | They work |
| `diff.external`, `color.ui=always` | "No changes" | The changes |

Known limits: Review settles no merge conflicts and makes no commits (it does since review 55). A file past 8 MB of diff, or the files past 3,000, are
counted, not shown. A line edited beyond recognition loses its comment's place (it is sent as it was). The terminal's
`/diff` was not touched (C2). A Windows or Linux window was not looked at.

`review/review.cjs` checks all of this (98 checks in each engine; D5's build passes 9 and does not get through the one with 20,000 lines). Workflows (80), journeys (66),
navigation (69), models (74), P0's 64 checks, D1's 1,650, D2's 226 and D3's 67 pass in both engines.
P0's are sensitive to a busy machine: some failed while other checks ran, on D5's build as often as on this one when both
ran side by side; no words were lost. The sweep fails the same 166 known steps before and after.

## D7 results (review 35, 2026-12-22)

A real zsh behind the built window (the app's own pty.rs, a home folder of its own), and the fixture bridge for the rest,
both engines. The table is what was found and what it is now.

| Case | D6's build | Now |
|---|---|---|
| "y" typed in Review while a question waits behind it | Allows it, unseen | Nothing; the question is under the diff |
| The same over Settings, Usage, the palette, the shortcuts, nothing focused | Allows it | Nothing; a message with Show |
| A reply that failed in another conversation | "tazuna is done", no mark | "tazuna could not finish" and why; Failed |
| Three conversations finish at once | No difference to idle ones | New on each until opened |
| Another conversation asks, window at 820 px | Nothing in the window | A dot on Conversations |
| A startup file that fails, a shell that is killed | The tab vanishes with its output | Kept, with the reason |
| "+" after the folder was deleted, one terminal open | Nothing happens | Said, with Try again |
| A program that ignores Ctrl+C | Only closing the terminal | Force stop after 3 s |
| A new terminal's first line | A stray "%" and blank lines | The prompt |
| Two lines pasted from the menu | The first runs at once | Waits for Enter |
| Windows: Ctrl+C on selected text | Interrupts the program | Copies |
| A program's own colours on paper, in dark | Down to 1.0:1 | 4.5:1 |
| A link over the end of a row | Opens another page | Opens whole |
| Find over the end of a row | "No matches" | Found |
| Five terminals at 260 px | 16 px slivers, one name | Numbers, and a fade |
| 41 checks, one failed | Its Fix 1,339 px down a dialog of 820 | The first row |
| A cancelled check | "failed" | "cancelled" |
| Checks that run | As they were until the next reply | Asked again each 30 s, in sight |
| No network when it asks GitHub | The section vanishes | The last answer, said |
| Back from a subagent | The keyboard on the page, the list at its top | On its row, where it was |

Left as they are: a flood (a frame each 33 ms, the prompt back in 0.16 s), a folder deleted under a running shell (it goes on),
`exit`, a refused stop of a subagent (said in the conversation), the panel's tabs at 260 px.

Known limits: text a program dims itself is 3.2:1 on paper. A click on a notification brings the window, not the conversation.
Windows' and Linux' keys were checked with their name in the browser, not on those systems; Force stop is not on Windows. A
program that breaks a long link over lines by itself still cuts it.

`review/work.cjs` checks all of this (112 checks in each engine; D6's build passes 34 and stops in most parts), pty.rs's
tests the shells. On the same build, each in both engines: P0 64, reading 67, composer 226, looks 1,650, navigation 69,
models 74, review 98, workflows 80, journeys 66, none failed. The sweep fails the same 166 known steps before and after.

## D8 results (review 36, 2026-12-22)

The built window over the real core in a home folder of its own, its settings folder made read-only or its files broken
where the case needs it, and the fixture bridge for the rest, both engines. No real key was used.

| Case | D7's build | Now |
|---|---|---|
| A cap that can't be written | "Saved", and the old cap stays | "Not saved", the file and why |
| A hook that can't be written | "Saved" beside "Permission denied"; the text is gone | "Not saved" and why; the text stays |
| A comma too many in `hooks.json`, then one hook set | Every other project's hook is lost | Said; the file is left alone |
| `hooks.json` holds a list | The conversation's process ends | Said |
| The same slip in `mcp.json` | "No servers yet." | Said, with line and column |
| The same slip in `keys.json` | Every provider without a key | Said over the list |
| "Answer general questions as a chat" off | Forgotten by the next conversation | Kept |
| "my deepseek key", an address, another provider's key | "Key saved" | Refused, with why |
| A key the provider doesn't take | "Key saved" | "Groq refused this key: not saved" |
| No network when a key is saved | "Key saved" | Saved, "Not checked" |
| Remove a saved key | Not in the window | Change key, Remove…, a question |
| A server's path with a space, in quotes | Cut in two | One argument |
| A server added under a name that is taken | Replaced; what was written by hand is lost | Said first; the button is Replace |
| × on a server or a plugin | Gone | Gone, with Undo |
| A plugin whose code changed since it was read | Nothing happens | Said |
| Safe mode while a conversation works | Reloads; the conversation goes on without a window | Asks; it is ended |
| Settings before the conversation is ready | "Loading…" for good | Fills in; after 4 s says why |
| Auto-compact at 65, by hand | Nothing chosen | 65% chosen |
| A global shortcut that isn't one | The old one is off until a restart | How to write it; the old one works |
| Closed with a cap typed | Lost without a word | A message with Back to Settings |
| The usage range's start typed past its end | The end moves along for good | Said; the end stands |
| 89 trillion tokens | "89001.0 B" | "89.0 T" |
| A message on the start page | On the "Today" line, a button | At the window's foot |

D4's pins were refused by the app's shell, whose list of allowed requests lacked them: only the fixture bridge took them. Not
released in between. The shell's test now reads every request the window can send.

Left as they are: money and long names at extremes, empty accounts, and every part of Settings at each text size and at
960 × 600 (they fit); allowances out of range (refused in words); a server that never answers (said after 30 s).

Known limits: the check of a key asks for the provider's list of models, so a key without credit or rights passes; xAI and
OpenRouter's public list need their own ways, which are built in. Undo of a server is in the window, not in `/mcp`. WebKit's
date field moves on by the arrow keys, not by itself, as in any page. Settings with a run log of 97 MB answers in 0.8 s on
a debug build. The global shortcut and the shell's side were checked by its tests, not in a running app.

`review/settings.cjs` checks all of this (109 checks in each engine; D7's build passes 21 and stops in most parts), the
core's and the shell's tests the files. On the same build, each in both engines: P0 64, reading 67, composer
226, looks 1,650, navigation 69, models 74, review 98, work 112, workflows 80, journeys 66, none failed. One of reading's failed
once on a busy machine and passed four times after; D7's build does the same. The sweep fails the same 166 known steps before
and after; its two steps for a range's end before its start were brought to the new behaviour.

## D9 results (review 37, 2026-12-22)

The built window over the fixture bridge, both engines, read frame by frame.

| Case | D8's build | Now |
|---|---|---|
| Six changes in the sidebar within 420 ms | Each throws a row to its end, up to 34 px in a frame | Goes on from where it is |
| A change while the list is scrolled | 14 rows slide 38 px for nothing | Only what changed place moves |
| A heading whose rows move | Jumps at once | Slides with them |
| A conversation passes others on its way | Their words run through each other | It goes over them |
| A reply ends, read at its end | The last words jump 34 px | They glide, 180 ms |
| The steps' fold at the end of a short conversation | The last 4 px at once | Even |
| A reply ends, read in its middle | Stays | Stays |
| An error, a question | There from one frame to the next | Fade in |
| A message, the side chat, the arrow back to the end go | Cut off | Fade out, 110 ms |
| The work panel closes | Empty at once, the empty column slides 150 ms | Fades as it slides |
| Copy, pressed | The button grows from 57 to 68 px | Keeps its width |
| Copy, pressed again after a second | "Copied" gone after half a second | The full second and a half |
| Copy, refused by the clipboard | Five of eight say nothing | All say what to do |
| A step that waits for your answer | A turning ring | A still dot |
| Hover | .12 s on buttons, .15 s on rows | .12 s |
| A tool runs: share of a core | 33.5% WebKit, 35.3% Chromium | 24.4%, 25.8% |
| The same behind Settings | 33.5%, 100.4% | 2.8%, 6.9% |
| Nothing goes on | No frame, no timer | The same |
| Claude's cache known, nothing goes on | A timer each second, also once cold | One every 15 s, none once cold |

Left as they are: the working mark's strokes (drawn in steps they cost the same), the looks of the working line that can
be chosen in Settings, how dialogs and menus open and close, streaming
(20 updates a second at most, no word moved: D3). With reduced motion none of the above moves.

Known limits: the numbers are of the two engines on one Mac, not of the packaged app; Linux and Windows webviews were not
measured. A row that leaves the list goes at once, only the others close the gap.

`review/motion.cjs` checks all of this (104 checks in each engine; D8's build passes 50 of the 74 it reaches, 49 in WebKit). On the same build, each in both
engines: P0 64, reading 67, composer 226, looks 1,650, navigation 69, models 74, review 98, work 112, settings 109, workflows
80, journeys 66, none failed. Reading's one check that failed now and then on a busy machine read the page after the
frame, where Chromium had moved the animation on: it reads in the frame now, and allows 1.5 px in place of 5. The sweep
fails the same 166 known steps before and after. After 8 in the evening four of its steps on usage dates fail as well, on
D8's build too: the fixture's runs are placed by the hour.

## C1 results (review 38, 2026-12-22)

The real program in a terminal of its own, with a scratch home, stand-in keys and a stand-in `claude`; 30 by 12 to 200 by
50, Zen and Cockpit, light and dark.

| Case | D9's build | Now |
|---|---|---|
| Nothing set up | "Sonnet 5.5 medium ≈$0"; only the corner says to pick a model | "no model yet", and three ways to one |
| A message sent then | An error, the message gone; the second time no word | Kept in the box, the list that helps opens |
| A `!` command sent then | Run, its output refused | Kept, not run |
| A message typed while tazuna starts | Refused and gone | Kept |
| Claude installed or signed in meanwhile | Not noticed, though a message would run | Noticed on coming back, or on Enter |
| A local server started meanwhile | Not noticed | Its model is taken, as at a start |
| `/model` | Opens on the first provider that lists the same model | On what can run, else on Claude, with the reason |
| Enter on a model without a key | Asks for an effort, then refuses | Its provider's page; Esc goes back to the list |
| A key saved | "pick a model", `/model` opens elsewhere | Its models are open |
| A key in the shell, its provider not allowed yet | Not named | Named; `/login` opens on it, Enter allows it |
| Enter on Claude in `/login` | "pick another model", with none to pick | How to get it, or how to sign in |
| Claude signed out | A note, then "Failed", "claude exited (code 1)" | Said once, in the welcome |
| `--model claude-…` without Claude | An error, the message gone | Kept; `/model` or `/login` opens |
| A chat outside git | "edits ask first", though they don't | No note; a project outside git has it |
| 40 by 12 | The status covers the prompt | The command alone, the prompt stays |
| The mark | One column in from the edge | On the edge, with the header, the rule and the prompt |

The mark was compared on the edge, one column in, and centred. Centred reads calm by itself, but the eye goes back to the edge
for the prompt.

Left as they are: the order of `/login`'s list, and `/loop`, which still says what failed when no model runs. A terminal
that doesn't report its focus notices a new model on Enter only. A `claude` put in a folder that is not on this terminal's
PATH needs a new terminal, as for any program. With `--theme` given, a terminal that answers no question about itself loses
what is typed in the first 0.15 s; it did before.

`review/welcome.py` checks all of this (96 checks; D9's build passes 36). On the same build: P0 64 in both engines, P0 in
the terminal without a failure, 663 Rust tests. Played on a Mac; not on Linux or Windows.

## C2 results (review 39, 2026-12-22)

The real program in a terminal of its own with a scripted model, 40 to 200 columns, Zen and Cockpit, light and dark; the
window's question in both engines.

| Case | C1's build | Now |
|---|---|---|
| A question about a script of 31 lines | Six rows of it; the rest never shown | All of it above the question |
| The same in the window | 400 characters, on one line | Every line, and how many there are |
| `n` right after PgDn | Typed into the box | Answers |
| Scrolled up while a reply goes on | Paragraph 10, three seconds later 38 | Paragraph 10 |
| A click on "ran 8 tools" | Opens the first | Opens all eight; the line stays where it was |
| A command of several lines, open | Its first line | All of them |
| An output of 60 rows, clicked | 20 rows | All 60 (up to 400) |
| Seven columns in 60 | "Servic / e", six letters each | A block for each row |
| `\|` in code, `<br>`, `:---:`, no outer pipes | As written | Read as meant |
| Code, or more words, in a list item | At the edge | Under the item |
| Code in a code block | Falls apart at the inner fence | One block |
| `***x***`, `_x_`, `<https://…>`, `…_(b)` | Signs left, the address cut | None left, the address whole |
| `/diff` with an external tool, forced colours | The tool's words, raw headers | The changes |
| `/diff` after a rename | A new file with 30 lines | One file, one line |
| `/diff` from a folder in the project | "binary file or no text diff" | The changes |
| `über name.txt` | `\303\274ber name.txt`, no lines | As it is |
| The terminal's cursor | Where the last character was drawn | Where one types |
| A screen that stands still | 6 bytes a second | Nothing |

Screen readers: `NO_COLOR` holds, and the cursor stands where one types. A terminal program that redraws its screen is still hard to
follow by ear; a plain mode that only adds lines is a feature for the user to ask for. VoiceOver itself was not run
(it takes over the machine); it is part of Sign-off.

Left as they are: `__bold__` and headings underlined with `===` stay as written. A cell that spans, a footnote and `<details>` have
no terminal form. A type check after an edit still looks for a Go package from the folder tazuna runs in, not from the
repository's top.

`review/transcript.py` checks all of this (94 checks; C1's build passes 15), `work.cjs` the window's question. On the same build: P0
64 in both engines, P0 in the terminal 25 without a failure, `welcome.py` 96, 674 Rust tests. Played on a Mac; not on Linux or Windows.

## C3 results (review 40, 2026-12-22)

The real program in a terminal of its own, 110 to 220 columns and 26 to 64 rows, light and dark, over a made-up conversation of 406
model calls and 587 tool calls whose totals the check adds up itself; a scripted model for the first steps and for calls that run.

| Case | C2's build | Now |
|---|---|---|
| Four caches lost, three compactions | "7 misses" | "4 misses" |
| While any call runs | "1 miss", the last call's share gone | Neither |
| After a stopped call | "1 miss" for good | None |
| 15 commands that ran 33 s in all | 60 s | 33 s |
| A tool's average while one of its calls runs | Counts it as 0 s | Leaves it out |
| "last 100%", "avg 1.8m" | "last 1", "avg 1.8" | Whole |
| 26 rows | Calls, cache read, sent and out missing | All there |
| Ten tools in 34 rows | Four, without a word | Four, and "+6 more", a click away |
| Resumed after three hours | "elapsed 00:01", "no file changed yet" | The whole time, 17 files |
| `-c`, `--resume` on two sittings | The last one's calls and cost | Both |
| Before the first message | Six boxes, zeros, "none yet" | Session and cost, and what will come |
| A part appears | (all there from the start) | Those above it stay where they are |
| The mouse over a bar | "72 t", cut at the edge | "72 t/s" |
| Designs switched while scrolled up, resized and back | The line stays | The line stays |

Under 110 columns or 22 rows Cockpit has no figures beside the text, as before. `review/cockpit.py` checks all of this (99
checks; C2's build passes 29). On the same build: `transcript.py` 94, `welcome.py` 96, P0 in the terminal 25 without a failure, 682
Rust tests. Played on a Mac; not on Linux or Windows.

## C4 results (review 41, 2026-12-23)

The real program in a terminal of its own, 40x12 to 200x50, light and dark, by keys, by mouse and by both; made-up conversations, and
stand-in providers on 127.0.0.1 that accept, refuse, answer late or not at all. No key was shown to a real provider.

| Case | C3's build | Now |
|---|---|---|
| A click on a row, in any list | Nothing | Marks it; again: takes it (`/rewind`: Enter only) |
| The wheel over the other pane of `/model` | Moves the pane with the keys | Moves the one under it |
| The wheel while a name is typed in `/resume` | The name goes to another conversation | Stays with its own |
| Text pasted while a project is typed | Goes into the search | Goes into the project |
| `/model` under 70 columns | The keys move providers that aren't on screen | One pane at a time, → and ← between them |
| A search with 191 hits in a short window | One row | Half the window's height |
| One model at eight providers | Rows alike, two without their provider | Under the model's name, each named |
| Its effort levels | After Enter | Under the list |
| What a switch costs, at 60x20 | "…once: the next" | Whole |
| Who will see the code, on `/login`'s page | Cut in short windows | Always there |
| A key the provider refuses | "Key saved" | Not saved, said on the page, the one before stays |
| Nobody answers | "Key saved" | Saved, and said that it isn't checked |
| Taking a key out | By hand, in its file | Ctrl+X, after a question |
| Pins in `/resume` | Not shown | On top; `p` sets and unsets them |
| The key that removes a conversation | Not named at any width | Named |
| A long search | Its start | Its end, where the typing is |

The row marked when a list opens is taken by one click, as Enter would. `review/pickers.py` checks all of this (266 checks; C3's build
passes 73). On the same build: `cockpit.py` 99, `transcript.py` 94, `welcome.py` 96, P0 64 in both engines, P0 in the terminal 25
without a failure, 695 Rust tests. Played on a Mac; not on Linux or Windows.

## C5 results (review 42, 2026-12-23)

The real program in a terminal of its own, both designs, 40x14 to 100x30, light and dark: 26 keys as Terminal, iTerm2, Ghostty and
kitty send them, pastes, images from a stand-in clipboard, and `/vim`.

| Case | C4's build | Now |
|---|---|---|
| Option+← in macOS's Terminal | Types "b" | A word back |
| Option+←, Ctrl+← elsewhere | One letter | A word back |
| Option+Delete, Ctrl+Delete | One letter | The word ahead |
| Cmd+S under the kitty protocol | Types "s" | Nothing |
| Ctrl+C on a Russian layout, kitty | Types a letter | Clears, stops, quits |
| AltGr characters on Windows | Dropped | Typed (from the code; not tried there) |
| Several lines pasted on Windows, as keys | The first line is sent | One message (from the code; not tried there) |
| 300 lines pasted | The last six, nothing else said | "↑ 294 lines   ctrl-g opens your editor" |
| The question under a long paste, once sent | Folded away | On show |
| A tab, a colour code in a paste | No width; "[31m" | Four columns; left out |
| A pasted image in the box | Three rows of path | `image-1-1280x800.png` |
| One ⌫ after it | The path is broken, the image not sent, nothing said | The image is out |
| Ctrl+V with text on the clipboard | "the clipboard holds no image" | The text |
| The screen while the clipboard is read | Stands still | Goes on; Enter waits for the image, Esc drops it |
| A 6 MB image | Not sent, nothing said | Made smaller on a Mac; elsewhere said, with why |
| Vim's `x`, `e`, `w` over "é", an emoji, Japanese | Splits them, or passes the whole text | By letters and words |
| `cw`, `db`, `d$`, `u`, `2w`, `gg`, `O`, `fx` | Takes the space too, or nothing | As in Vim |
| Normal mode | "-- NORMAL --" after the text, a bar | A block on the letter, the mode in the status |

`review/writing.py` checks all of this (129 checks; C4's build passes 58). On the same build: `pickers.py` 266, `cockpit.py` 99,
`transcript.py` 94, `welcome.py` 96, 703 Rust tests, P0 64 in both engines and 25 in the terminal without a failure. Kitty's
protocol was tried as the bytes it sends, not in kitty itself.

## C6 results (review 43, 2026-12-23)

The real program in a terminal of its own, both designs, 40x24 to 120x36, on both paths: a stand-in plays claude's stream
(`review/player.py`), a scripted server a model on tazuna's own loop. $0.

| Case | C5's build | Now |
|---|---|---|
| Esc during the first of three steps (own loop) | The other two still run; a file is written after the stop | None starts |
| "Go on" after a stop (own loop) | The model gets "go on" alone | The message, its steps, and that the user stopped there |
| Claude overloaded, limited, failing or silent | "thinking", for minutes | What is wrong, try 2 of 11, the countdown, "failing for 1 min 20 s" |
| An answer that breaks off and starts over | Its half above the whole one | The whole one |
| A connection that closes mid-answer (own loop) | "✓ Done" under half an answer | Asked for once more |
| "io: Peer disconnected" | As written | "the connection to the provider broke off" |
| 30 s without a word | The clock and the working line go | "no output for 31 s", the clock stays |
| A message sent while Claude works | Drawn as sent, far above its answer | Waits below, then stands where Claude took it |
| Claude dies with messages in its queue | They read as sent | Back in the box |
| Four questions at once | One after another, nothing says so | "3 more waiting", "ctrl-c stops all" |
| "a" with the same command waiting twice more | Asked again, twice | Answered with it |
| Whose question it is, with two agents | Not said | "asked by the agent “look at part 1”" |
| After an answer | "allowed Bash" | "allowed bash: go test ./..." |
| Ctrl+C at a question (own loop) | The next call asks, under "■ Stopped" | Nothing asks |
| A stopped step in a folded line | Spins on under "■ Stopped" | "stopped bash" |
| The working line while a command runs | "thinking" after you type, or once one of several ends | "running make all, 1 more" |

`review/working.py` checks all of this (144 checks; C5's build passes 66). On the same build: `writing.py` 129, `pickers.py` 266,
`cockpit.py` 99, `transcript.py` 94, `welcome.py` 96, 712 Rust tests, P0 64 in both engines and 25 in the terminal without a failure.

Open, for the user: a stopped turn's steps stay in the model's history (it reverses part of #78, and is a commit of its own). A message
stopped before any step is still forgotten.

## S1 results (review 44, 2026-12-23)

Runs that change files on tazuna's own loop with a scripted model, in a terminal (both designs, 60 to 120 columns) and in the window on
the real core (Chromium and WebKit); SubRouter as a stand-in with the shape of its real account pages. $0.

| Case | C6's build | Now |
|---|---|---|
| A file a command wrote | Not on the answer's line | Named, with git's lines; one with changes of yours before, without a count |
| Checks that fail to the end | A green "✓ done" | "✗ checks fail"; the background row and its notification say it too |
| Two rounds | Each its own line and cost, the first failure's output still open | The first folds; the last says the files, "1 fix round", cost and time |
| A failure's paths | From the root, cut before the file's name | From the project's folder |
| "sent the failing tests back to claude" | Said on every model | "sent the failure back to be fixed" |
| Esc during the checks | They run on, up to ten minutes | Ended within a second, with what they started |
| Leaving during the checks | They run on | Ended |
| A type check's first reading cut off by a stop | (new with the stop) | Not kept: later errors would have read as new |
| The window | The check only in the side panel | On the change card, its output on request |
| A run on SubRouter charged $1.00 | $0.28, as if exact | "≈$1.00", from the account; "≥$0.28" where the account can't tell |
| The spend cap on SubRouter | Counted at the cheapest: 9 calls of $0.50 under a cap of $1.20 | 4 or 5 |
| At the cap | "stopped: $1.20 spent" | "your cap on API spend in 24 hours is reached", and where to raise it |

`review/receipts.py` checks this (44 checks), `review/work.cjs` the window's side (16 more, both engines). On the same build: `working.py`
144, `writing.py` 129, `pickers.py` 266, `cockpit.py` 99, `transcript.py` 94, `welcome.py` 96, 718 Rust tests, P0 64 in both engines and 25 in the
terminal without a failure.

The figure against a real account: review 49, below. Anything else that spends
on the same account during a run is counted with it when the run's tokens could have cost that much; the opened receipt says so.

## S3 results (review 45, 2026-12-23)

Two real terminals on one conversation, and the window on the real core (Chromium and WebKit) beside a real terminal, on tazuna's own loop with a
scripted model that says what it was sent; Claude as a stand-in. The desktop app itself is a stand-in program there. $0.

| Case | S1's build | Now |
|---|---|---|
| A turn sent in the second window | Never shown in the first | There about a second after it ends, "The last message came in from another window" |
| A message from the first one after it | Sent without that turn; on the own loop it then replaced it in the history | Goes on after it |
| A message while the other one works | Both run, one of the two is lost | Refused with the reason, the text stays in the box |
| That other one crashes | (nothing shown) | Its run is closed as a crash leaves it, and the next message goes out |
| Reading further up, or a list open | (nothing shown) | What came in waits until you are back |
| `/desktop` | The app to the front, on whatever it showed; "unknown command" before the first message | This conversation there, in its folder and mode |
| Open conversation in CLI | Mode lost; after a change of model a new conversation | The same one, its mode and model |
| `--resume ID` from another folder | Ran in that folder | In the conversation's own, and says so; gone: says why |
| A model picked after the last message | Back to the one before when opened again | Kept, over providers too |
| The start screen in a folder used before | Only how to continue | "Last here, 2h ago: …" |

`review/continuity.py` checks this (40 checks). On the same build: `receipts.py` 44, `working.py` 144, `writing.py` 129,
`pickers.py` 266, `cockpit.py` 99, `transcript.py` 94, `welcome.py` 96, `work.cjs` 155 in both engines, 723 Rust tests and 37 of the desktop's, P0 64 in
both engines and 25 in the terminal without a failure.

Open, for the user: opening the installed app from `/desktop`, and iTerm, Ghostty and Windows Terminal from the app, can't be tried without
starting programs in your session (what they are told is tested). After turns came in, the terminal's `/rewind` has no points from before them.

## S4 results (review 46, 2026-12-23)

The real terminal, killed, closed and left at every point of a run on tazuna's own loop with a scripted model that says what it was sent, and
the window on the real core in Chromium and WebKit. $0.

| Case | S3's build | Now |
|---|---|---|
| Everything killed after three steps | "✗ Failed"; the model knows nothing of them | "✗ Cut off"; "go on" continues after the third |
| Left, closed or killed while the model keeps you waiting | The message is in the history without an answer and forgotten by the model | Back in the box when opened again, and said so on leaving |
| Retry in a conversation opened again | "cannot be sent again from here" | Sends it, images too |
| A message the spend cap, an untrusted provider, `/jira` or the router stops | Gone from the terminal's box | Back in it, under the reason |
| A failed send with three attachments (window) | All back, without a word | All back: "Not sent. Your message is back in the box." |
| Two attachments whose files are gone (window) | An answer as if it had seen them | Says which ones went as a path |
| Reading further up, then another conversation, or a crash | At the end | At the same line |
| A full disk while a file is edited | An empty file | The file as it was |
| `/exit` | "no command matches" | Leaves |
| `--run --resume` beside a working window | Both run, one is lost | Refused with the reason |

`review/recovery.py` checks this (46 checks, the build before passes 20), and `reading.cjs` has a part for the reading place (9 checks; the build
before passes 5 of 8). On the same build: `receipts.py` 44, `working.py` 144, `writing.py` 129, `pickers.py` 266, `cockpit.py` 99,
`transcript.py` 94, `welcome.py` 96, `continuity.py` 40, `work.cjs` 155 in both engines, 725 Rust tests and 37 of the desktop's, P0 64 in
both engines and 25 in the terminal without a failure.

Open: a message stopped with Esc before the model did anything is still not part of what the model knows (the run is left out on purpose).
A replaced file loses extended attributes such as Finder tags.

## S5 results (review 47, 2026-12-23)

The real terminal with a scripted provider that refuses in every usual way and a stand-in claude with its own refusals; the window on the real
core in Chromium and WebKit, with and without a model set up. $0. The shapes of the errors are those the providers and claude's program use; none was
asked.

| Case | S4's build | Now |
|---|---|---|
| The provider refuses the key | "provider error: HTTP 401: … (invalid_api_key, invalid_request_error)" | "the provider refused the key (HTTP 401: …)"; Check its key, `/login` |
| No balance left (402, or 429 with "insufficient_quota") | The raw error | "the provider account has no balance left"; Provider settings |
| Claude is overloaded, offline, or its API account is empty | "API Error: 529 {…}" | "Claude is overloaded: try again in a moment" and the like |
| Sent in the first half second, Claude signed out (window) | The reason, no Retry | Retry, and Sign in to Claude |
| First start with no model (window) | Said only after a message was sent | Under the box, with Set up a model |
| A folder that was moved or deleted (window) | "tazuna could not start in this project" | "This folder is not there any more"; Look again |
| `/usage` with nothing set up | "is claude installed and logged in to a subscription?" | "Nothing to read yet: Claude Code isn't installed." |
| `/agent` alone, `/loop WORD` | Sent to the model | Says what it needs |
| `tazuna` in a pipe | A panic | "tazuna's screen needs a terminal" |
| `-c` after taking the last conversation off the list | Opens that one | The one before it |
| `/update` offline | "the update failed: io: Connection refused (os error 61)" | "no new version could be looked for: check your internet connection" |

`review/states.py` checks this (73 checks, the build before passes 31). On the same build: `receipts.py` 44, `working.py` 144, `writing.py` 129, `pickers.py` 266, `cockpit.py` 99, `transcript.py` 94,
`welcome.py` 96, `continuity.py` 40, `recovery.py` 46, `work.cjs` 155 and `reading.cjs` 76 in both engines, P0 64 in both engines and 25 in the terminal, 729 Rust tests
and 37 of the desktop's.

Open: conversations of a folder that is gone leave the sidebar after a restart until the folder is back. An error of a kind nobody has seen yet is shown as
the provider wrote it.

## Sign-off results (review 48, 2026-12-23)

**Processor and memory.** A made-up conversation of 1, 150 and 600 messages (1,354 and 5,444 calls), a stand-in claude that writes 40 pieces a second, $0. Share of one core:

| Case | S5's build | Now |
|---|---|---|
| Terminal, a reply streams, 1 / 150 / 600 messages | 2.8 / 24 / 66% | 2.4 / 2.6 / 3.4% |
| Terminal, nothing going on, 600 messages | 6.0% | 0.0% |
| Terminal, everything open (Ctrl+O), a reply streams, 150 / 600 messages | 74.5 / 97% | 4.5 / 10.5% |
| Memory of that at 600 messages | 829 MB | 467 MB |
| The window's core, a reply streams, 150 / 600 messages | 18.8 / 38.8% (with opening) | 1.0 / 15.7% (with opening) |
| The window's page at 600 messages, WebKit / Chromium | about 42 / 40% | about 37 / 35% |

The page is what is left: at 600 messages it still takes a third of a core while a reply streams.

**Beside the others.** Each started offline in a clean home, three times, in a terminal that answers what a program asks it. First text on screen, then idle:

| Program | First text | Memory | Processor, idle |
|---|---|---|---|
| tazuna | 12 ms | 14.7 MB | 0.0% |
| Claude Code 2.1.354 | 88 ms | 128 MB | 0.2% |
| Freehand | 123 ms | 55 MB | 2.4% |
| pi 1.10.0 | 150 ms | 139 MB | 0.0% |
| opencode 2.5.1 | 268 ms | about 555 MB | 1.6% |
| codex 0.177.4 | 273 ms | 102 MB | 2.3% |
| omp 19.8.9 | about 1,030 ms | about 480 MB | 1.2% |

**The packaged app.** Built here without a signature: 15.6 MB, it holds exactly this build's core, needs system libraries only, and its core answers in a clean
home. It was not opened. Found: it says that it runs from macOS 10.13 on. Its programs need 11.0, and its page needs the WebKit of macOS 13.3 (Safari 16.4); on
an older Mac the window would stay blank.

**Found on the way.** A check that was cut off when tazuna closed or crashed read "checking" for good when the conversation was opened again; it reads "checks stopped".
Two readings are taken beside a run's first call so that nobody waits for them, and both could come too late. The project's state: a file the run had already changed counted as there before
it, so the run "changed no files", no checks ran, and a `--run` on another provider went on to Opus as it does after a run that changed nothing. What was written after the reading began
counts as changed now. SubRouter's account: its figure "before" had the first call in it, and a run of $1.00 read "≈$0.50". It now counts in full only when it was in before the first call was charged; else it
shows a part, the run reads "at least", and a spend cap still goes by it. Seen with ten checks at once, where 14 to 22 of 22 passed each time; now all 220 do.
A second fresh reader went through this phase's Rust changes for faults: none in the kept rows or in what the window is sent, four in the smaller fixes (the cap no longer followed a late reading;
a change taken back in the first moments; your own lines counted as the run's; a check at work in another window read as stopped), fixed before the build measured here.

**Read by someone new.** A fresh reviewer got 34 pictures of both programs and nothing else, and reported 15 findings. Five came from the made-up data in the pictures (two titles
for one conversation, a usage switch that is on without a source, "free on this machine" for a refused key, a live panel at zero, a price without "not billed"). Fixed: the question's keys ("a always" beside the
window's "Allow for session"; the hint "then y, a or n" beside buttons without letters), Retry as the only real button after a refused key, a reply that was cut off without a word on
its steps, "1 message came in" under the message it meant, the queue's note that looked typed, a sidebar row's icons over bits of letters, a bare "920", and the palette that lowered the
effort on Enter. Left: the side chat's receipt wraps early, because it keeps room for Copy, which shows on hover; "extra usage $0.10 below zero" on the Usage page; the arrow at a subagent's prompt that has nothing more to show.

**Checks on this build.** 735 Rust tests, the desktop's 37. In the terminal: receipts 44, working 144, transcript 94, welcome 96, cockpit 99, pickers 266, writing 129, continuity 40, recovery 46, states 73, P0's 25. In the window, in
Chromium and WebKit: P0's 64, work 155, reading 76, navigation 69, settings 109, composer 226, models 74, review 98, looks 1,650, workflows 80, journeys 66, motion 104, and 15 of 15 demos.
The design sweep (`review/sweep.cjs`) in its 16 parts, both engines: 128 of its steps fail in Chromium and 150 in WebKit. None of them is new: 0.10.1's window fails the same ones and more (151 and 159).
They look for buttons and words from before 0.4.1; the sweep needs to be brought up to date or dropped, now that each area has its own checks.

**Left for a person:**
- VoiceOver through the window and the terminal.
- Signing in with real accounts (Claude, ChatGPT, a provider's key).
- Installing and opening the packaged app, and a conversation in it. `/desktop` and "Open conversation in CLI" with the real apps.
- Which macOS the package names as its oldest: 13.3 (review 49).
- The desktop apps of the others, side by side: they would have opened windows in the user's session.

## Review 49: the user's answers (2026-12-23)

All phases from C5 to Sign-off are kept. What was asked for with that:

| Asked | Before | Now |
|---|---|---|
| "Checks failed" sits above its ✕ and its command | In Chromium (the Windows app) 1 px above the command and up to 1.5 px above the ✕, in WebKit up to half a pixel | One baseline in both, the ✕ within half a pixel of their middle; step rows too |
| SubRouter: check the delay | "Done" 1.3 s after the last reply on the real account, 4 s and more when it is slow; the figure missed the last call ($0.000084 for $0.000104) | "Done" at once with "≥"; "≈" with every call in it 8 to 9 s later |
| The oldest macOS | 10.13 in the package, a blank window below 13.3 | 13.3 |
| `--run` going on to Opus by itself | After a failure or a run without changes, on any other provider | Only with `--escalate` |

**SubRouter's account, measured** in two real runs of 5 and 4 calls (deepseek-v4.1-flash-1214, $0.0002 together): it answers in 0.3 to 0.9 s in the middle case, nine of ten in under 2 s, once in 7 s. It books a call 0 to
5.3 s after its end. Its request log can't be read with the key, only on the website. The new way was then checked against a stand-in that books after 5.2 s and answers after 1.5 s:
"Done" 0.1 s after the last reply, the figure 8 to 9 s after it, also with a second message sent meanwhile, a fix round, an exit right after the answer, a new conversation, a
router's chat, the window's core and `--run`. It has not run against the real account since the change.

A fresh reader went through the change for faults and found five, all fixed: a fallback to another key of the same account counted calls twice; a model switch, a hand-off or `--escalate`
within those seconds lost the figure; a run whose start the account didn't tell made the next one too cheap; the spend cap missed what came after the next message had begun, in a fix
round without an answer from the account, and in subagents. A sixth stays, as before: two tazuna processes on one account at the same moment count each other's calls.

**Found on the way.** A run on SubRouter without `--price` ended after 6 s on "without a price", though tazuna keeps SubRouter's list: it is used now, and that request is gone. A
question the router answered as a chat stood in the run log at $0, so neither today's spend nor the spend cap had it.

**Checks on this build.** 741 Rust tests. In the terminal: receipts 68 (44 before), working 144, transcript 94, welcome 96, cockpit 99, pickers 266, writing 129, continuity 40, recovery 46,
states 73, P0's 25. In the window, in Chromium and WebKit: P0's 64, work 155, reading 76, navigation 69, settings 109, composer 226, models 74, review 98, looks 1,650, workflows 80, journeys 66,
motion 104. The package, built again without a signature, says macOS 13.3.

**After it, for 0.11.0** (2026-12-23): a third real run on SubRouter, 4 calls, $0.0001: "≥$0.000030" with the last reply, "≈$0.000098" 6.5 s later, exactly what the account went
down by. The user keeps what was open: "go on" remembers the steps, `/desktop` opens on Auto from a conversation with full access, and edited files are replaced whole (Finder tags on them go).
Two finished fixes came along: Auto-compact on Claude counts from 400K, and a reply that thought until its output limit ends the run.

**Left for a person:** what review 48 lists, without the macOS question.

## Review 55: beside seven harnesses (2026-12-24 to 12-25)

0.16.1 in the terminal and in the window, every tab, menu and movement by hand, over a scripted model and one run on a free model. The same bug report went to opencode and T3 Code
(windows) and to Claude Code, Codex, opencode, pi, omp and kilo (terminals); the Codex and Claude desktop apps were compared from their documentation. The user took the whole list.

| | Before | Now |
|---|---|---|
| **Bugs** | | |
| The red button, ⌘W, ⌘Q, the Dock's Quit | Every running reply and terminal ended, no question | They ask while something runs, by name, and can close once it is done. ⌘W closes what is on top first |
| Edit and Fork on your messages | Gone once the conversation was opened again | They stay, after a restart too. A fork ends at its message, a message edited away stays gone |
| The first message with no model that can run | Lost from the box in 7 of 10 fresh starts (WebKit) | Back in the box, with the reason |
| An SVG with a viewBox and no size | 0 by 0 px in an answer | At its own units, 240 px wide at least |
| A command that prints colours | Its codes in the text | Its colours |
| 2 to the power of (n − 1) in the terminal | `2^n-1`, another number | Raised or in brackets; fractions, sums and sets keep their value too |
| Your own model server, without Claude | "No model can run yet" | It counts as a model and is started on |
| Small slips | The chosen row brown under the pointer, messages at the foot centred on the window, half a line of code over a file's name in Review, "[read #1]" on a file, two countdowns on one retry | Gone |
| **Ideas** | | |
| The dark theme | Olive brown (#211f1b under the text) | Ink (#171613), every text at 4.5:1 or more |
| A step | "edited main.rs", Peek, "0.1 s", "Thought, ~17 tokens" before most of them | What came of it: the lines an edit changed, the tests that passed, a time from one second up; a short thought is told by the step it led to. The row opens its diff |
| The start page's choices | Four pills | One sentence whose words are the choices |
| The box after the first message | In the middle in one frame, at the foot in the next | It glides there in 260 ms |
| The terminal's steps | "ran 4 tools, edit ×3, bash ×1, 13 lines" | Each step by its file, command and test count, one line at the end; the ground fills the window |
| **Added** | | |
| Commit and pull request | Staging was the end | `c` in Review: one box, what goes in, to which branch and what follows in one sentence; undo; a failure says what helps |
| Keys | None for the next conversation, the terminal, the sidebar | ⌃Tab, ⌘1 to ⌘9, ⌘J, ⌘B, ⌃⇧G and more, in the Mac's menu bar too |
| The sidebar | 248 px on every screen | 208 to 400 px, or hidden |
| The terminal | 33 characters wide at the side | Under the conversation, as wide as it is; the side is one click away |
| A receipt | To copy as text | As a picture too, dark or light, your own words off it until you pick them |
| A free model that keeps being refused | 13 tries in 75 s, nothing offered | Another free one, one press away, from the second try on |
| **Removed** | "How the runs went" on Usage, the Context chip, the title's second half in the header, one of an automation's two switches, "Loopback" in the model list, the two-line note that opened a terminal conversation | |

**Found while building, fixed too.** Going back to a conversation showed a new chat's page on the default model until its core had read it; it stands there at once, as it was left. A first
message a slow core had not answered was nowhere to be seen. A dialog left the status bar bright and in use. Tab passed every button by in the Mac app. A question left open on another page
of Settings took the first Escape, and nothing one could see happened. Settings opened from the model picker gave the focus back to nothing. A side chat floating over the conversation had
two dark bands. The quick-chat shortcut had to be typed as text; now it is pressed. Times stood in 12 hours on a computer set to 24. After a pick in one of the message box's menus Enter
opened the menu again instead of sending. One part of the window that failed took all of it along and left it black; now it stops alone, and there is always a way back. And one of our own
from this review, seen on a picture for it: a command that ended in the terminal while that was put away moved the whole window 42 px up, for good. The window's frames cannot scroll any more.
The terminal counted a line an edit had left alone, between two it changed, as removed and added: "+4 −4" over a reply that said "+3 −3". It compares line by line now, as git does (400 made-up
edits counted by both, all alike), and marks in a changed line only what changed, not the word beside it. Two presses close together could let the text being read slip by a few pixels. The start
page's sentence said "on Studio" a fifth of a second after its first frame; it keeps the room now, for a seller too.

**Found by three fresh readers of the finished work, and by its checks.** Some thirty faults, in what this review built and in what was there before, all fixed.
- *Committing.* A Stop, or the window closed while a hook ran, could lose edits that were not staged (pre-commit puts them aside meanwhile). A push went to the branch the folder was on by
  then, not to the one in the sentence. Undo could take back somebody else's commit, and an update could end a push.
- *Conversations.* Plan or Ask was Auto again after a look at another conversation. A message sent while one opened, or after its process had ended, could be lost or overtake the one before
  it. One opened earlier changed its model by itself where Claude was not there. Retry and Edit could mean an earlier message with the same words ("go on").
- *How steps are told.* 195 of 17,922 recorded commands had failed behind a pipe and showed a green tick; a test loop counted its tests as many times as it ran; a stopped command was red.
  A cost nobody knows read "$0". It is decided in one place now, for both faces (`src/session/ran.rs`), and read against those commands: no false alarm in the 104 that can be checked.
- *Memory on a Mac.* Pictures the engine held on to made up 1.2 of the 1.6 GB of a window open for a day. Three habits in the styles end that ([which](DESKTOP.md#architecture)), and `tiles.cjs` watches them.
- *Scrolling up while a reply is written.* A turn of the wheel was taken back in 27 of 39 tries in WebKit, Page Up in 9 of 10, a match of the find bar in 8 of 9 (Chromium 6 of 9). A check that
  failed now and then for "load" was this fault. None of 52 now, and one turn moves the page once.
- *The terminal's window closed.* tazuna ended by a crash after all was saved, each time. The check had sent the signal and left the terminal open; it closes it now.

**Checks on this build**, 0.16.10 merged into it. 868 Rust tests, the desktop's 42, and the 44 self-checks in the window's sources. In the terminal: receipts 68, working 144, transcript 94, welcome 96, cockpit 99,
pickers 266, writing 129, continuity 40, recovery 53, states 73. In the window, in Chromium and WebKit: around 200 (new: this review's own), turns 47 (new: conversations in unusual orders),
automations 92, composer 226, earlier 35, journeys 66, looks 1,652, models 88, motion 104, navigation 81, reading 94, review 98, rich 108, settings 123, work 155, workflows 80, and the
console without a word. With the machine busy one check in some thousands can fail for its timing; each that did passed when it was run again.
The design sweep in its 18 parts, 1,156 steps in each engine: nothing fails. It had been left behind since 0.4.1 with up to 150 steps failing; it is up to date, and now also looks at every
step for a frame that has moved. (`AT_ONCE=1` runs its main part's four blocks one after another, for a small machine.)
The real program over a scripted model: the mode kept, Retry and Edit after a conversation was opened again, and a commit stopped in the real pre-commit.
In the app's own shell on a Mac, over the real program and a scripted model, its window in sight and hidden: a quit with nothing running takes 0.2 s. While a reply runs the red button and the
Dock's Quit ask; "Keep it open" keeps it, "Close when it is done" closes two seconds after the reply, with the conversation saved whole and nothing left running. A page that no longer answers
closes five seconds after the quit, and what was written until then is saved. The quick-chat shortcut takes a rare chord, refuses a letter alone, and goes off again. A window nobody sees sleeps,
and what hangs on an event still happens ([how](DESKTOP.md#architecture)).

**Left for a person:** what review 48 lists, and
- The Windows and Linux builds: their picture on the clipboard, their shortcut and their clock setting have not run. For Windows the program and the app's shell are type-checked. On Windows a
  Stop ends a commit's hook at once.
- The packaged app with its menu bar, and VoiceOver.
- A conversation with Claude on a subscription: this review ran on scripted and free models.
- The pages in [benchmarks](benchmarks) keep the old dark: they are of the versions they measured.

## Blocked or deliberately excluded

The 14 environment-dependent checks need native accounts or downloads (login/expiry/logout, update and restart,
permissions and notifications), physical refresh rates, and **C7** coverage in macOS Terminal, iTerm2, Ghostty,
Warp, VS Code, Windows Terminal, tmux, SSH, different fonts and a physical Linux display.

The 19 ideas not advised in review 27:

- Keep the editorial layout: no floating command surface or auto-hiding cost figures while drafting.
- **D5 / S2:** don't infer quality, cheapest route or locality. No quality or value ranking, speed prediction or
  automatic route switching without fresh model-specific evidence. Loopback is an address, not a privacy guarantee.
- Protect readability, predictability and footprint: no extra CLI designs, decorative dashboards, new paid requests,
  automatic provider changes, ambient animation, decorative gradients, always-visible secondary actions, heavy
  dependencies, onboarding carousel or unverified scores.

## Evidence and next verification

Review 27 recorded 85 baseline, 105 newly implemented and 106 sampled checklist items. The Rust suite, 28 terminal
layout samples (Zen and Cockpit, light and dark, seven sizes from 40×12 to 220×60), and 36 automated accessibility scans
are not exhaustive native QA. Use `cargo test --locked`, build `desktop` with `npm ci` and `npm run build`, then serve
`desktop/dist` locally. Run [workflows](../desktop/review/workflows.cjs) and [journeys](../desktop/review/journeys.cjs)
in Chromium and WebKit with the fixture bridge. No model is needed. [looks](../desktop/review/looks.cjs) checks every
accent on every ground without a browser, and the controls' states on a built window;
[composer](../desktop/review/composer.cjs) checks the message box and every menu on it;
[reading](../desktop/review/reading.cjs) checks answers as they are written, scrolled, selected, copied and opened in an
editor; [rich](../desktop/review/rich.cjs) checks their pictures, sounds, diagrams, tables and charts; [sound](../desktop/review/sound.cjs) checks the player for a sound and the browser's speaker; [navigation](../desktop/review/navigation.cjs) checks the sidebar with hundreds of conversations;
[models](../desktop/review/models.cjs) checks the model picker; [review](../desktop/review/review.cjs) checks Review;
[work](../desktop/review/work.cjs) checks the work panel, and what asks for you;
[settings](../desktop/review/settings.cjs) checks Settings and the usage dates. Record build metrics in the
[changelog](../CHANGELOG.md) and keep live provider testing separate.
[around](../desktop/review/around.cjs) checks review 55's additions: closing, committing, keys, sidebar, terminal, a receipt's picture;
[turns](../desktop/review/turns.cjs) what becomes of a conversation and its messages when its process is slow, gone or started again;
[sweep](../desktop/review/sweep.cjs) goes through every screen in 18 parts for text cut off, contrast, small targets and frames that moved.
It is up to date since review 55 and passes in both engines.
[chats](../desktop/review/chats.cjs) checks chats named by their ID: copying one, its title in the box and in messages, what went along; [chats.py](../desktop/review/chats.py) the same in the terminal.
[listening](../desktop/review/listening.cjs) checks who listens to recordings and what was heard: choosing one by its test sound, the step with its player and lines, what it cost in the receipt; the case `listen` of [pickers.py](../desktop/review/pickers.py) the same choice in the terminal.
[tiles](../desktop/review/tiles.cjs) is in all of them but motion: it fails a run in which a list leaves pictures behind on a Mac ([why](DESKTOP.md#architecture)).
