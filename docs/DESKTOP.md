# tazuna desktop: plan (2026-11-15)

What the app is for, what each version contains, how it should look, and what we take from the other harnesses.

Built so far (0.1.0, `desktop/`): the window in design A (DESIGN.md); `tazuna app-server` runs the core behind
it (JSON lines: the window's commands in, Session::view snapshots out); New chat (a plain chat in the home folder) and
Open folder (a project, recent ones in the sidebar); inside a project the router answers general questions as a chat,
tagged, with "send to agent"; a folder whose settings run code runs lean until the user trusts it; tool steps, markdown
answers, cost per turn and thread, context and plan usage; the model picker (the /model catalog by provider, searchable, with
what a locked row needs) and the effort menu; saved conversations in the sidebar (chats and each project's, the CLI's
/resume list: either side opens the other's); the permission mode under the composer (auto, ask, edits, review, plan, full; shift-tab)
and approvals inline (allow, always, decline; y / a / n); each turn's changes as a card (files, +/-, each file's diff) with
undo of the last turn (git snapshots before and after, src/turns.rs; the next message tells the model); Cmd-K palette
(chats, folders, conversations, model, effort, mode, undo, theme) and the Cmd-/ shortcut sheet. 0.1.1 carries its own tazuna (built
from the same commit; TAZUNA_BIN still overrides it) and CI builds it for macOS, Linux and Windows (.github/workflows/
desktop.yml, tags desktop-vX.Y.Z). 0.1.2: steps open to show what
a call was given and what came back (edits as removed and added lines), thinking rows, messages typed during a reply
queue behind it, attachments (paperclip and drop; images go as images), a macOS menu bar, and Settings (provider keys,
the data policy, the router). 0.1.3: markdown tables, links (to the browser,
http and https only), quotes and coloured code; long conversations send only what changed and draw their latest 40
messages; conversations renamed or removed from the lists; the plan window's reset time and SubRouter's balance; CI opens
the app once on macOS, Linux and Windows. 0.1 is complete.

0.2 so far: 0.1.4 keeps each open conversation in a core of its own (`tazuna app-server` per thread): one works while
another is on screen; "Open now" in the sidebar shows each with a dot (working, waiting for an answer, idle, stopped); at
most four idle ones stay open (the oldest close; they stay resumable). 0.1.5: a conversation out of sight that finishes or asks for an
answer says so with a system notification. 0.1.6: "edit from here" on your messages (claude path): the message comes back
to the box, the rest fades, and sending goes back to before it, with the files tazuna changed since if you leave that on. 0.1.7: Review (header, change cards, Cmd-K): uncommitted
changes, the branch against its base, or one turn, file by file and piece by piece; each piece staged or reverted; a click
on a line leaves a comment, and the comments go to the agent in one message. CI opens the app on all three systems on each run; on Linux it needed a D-Bus
session under Xvfb (a desktop has one), not a change to the app. 0.1.8: the notification plugin's own permission check is
allowed (its script was refused, so notifications could stay silent), and tazuna asks for the permission once. 0.1.15:
each conversation keeps its own draft in the box, through a restart; messages queued behind a reply when the window closed
come back in that conversation's box; "Your messages" in the rail lists what you sent and scrolls to it; a shortcut from
anywhere (Option-Space on macOS, Ctrl-Alt-Space elsewhere; Settings changes or clears it) brings the window up with a new chat. 0.1.16: a side chat (header, Cmd-K) beside a
Claude conversation: a fork of it on the same model (so the cache is the conversation's), in plan mode, in place of the
rail; nothing in it goes back, its fork stays out of the saved lists, and its questions take clicks only (y / n stay the
conversation's). 0.1.17: the core puts a side chat in plan mode itself, and the side box sends nothing until it is.
0.1.18: Usage (Cmd-Shift-U, the View menu, Cmd-K): API spend (billed) and the Claude plan at API prices (not billed), the
share of input the cache served, the plan now; cost per day; by model; and per version and model what the run log knows of
trouble in your own runs (stopped, errors, failed checks). Not yet: the cache's saving in dollars (worked back from run
costs the prices were too noisy to show) and real use's corrections and rewinds (bench/realuse.py reads recordings).
0.1.19 (with tazuna 0.1.141): own-loop models get "edit from here", side chats (on the conversation's own provider),
resume from the sidebar (moving to the model it ran on), and plan mode. 0.1.20: the app updates itself. It looks at
start and twice a day (and on Check for Updates in the tazuna menu or Cmd-K); a new version shows above Settings, and
two clicks install it and restart (the conversations' cores stop and stay resumable). Releases: `desktop/release.sh`
tags desktop-vX.Y.Z; CI builds the three systems, signs the update packages and writes latest.json onto the
desktop-latest release, which the apps read. The signature is tazuna's own updater key (free, not Apple's or a Windows
certificate): the private half is ~/.tauri/tazuna-updater.key on the Mac and the GitHub secret TAURI_SIGNING_PRIVATE_KEY,
the public half in tauri.conf.json. Losing it means one manual reinstall with a new key. Linux updates the AppImage
(.deb and .rpm through the package manager). On Windows the installer moves the core aside before it writes
(src-tauri/installer.nsh): the phone host and tool servers run on without the app, Windows overwrites no running program,
and an update stopped halfway, a new app with an old core (2026-12-28). 0.1.21 (with tazuna 0.1.142), routing that explains itself: a line under the
message box says where the next message goes and what it costs (Claude on your plan with the 5-hour window's use; a free
model; a paid one with about what a message cost on it in your own use, else its price per million tokens). When the
plan's 5 hours pass 90%, it offers the own-loop model you used most in the last 30 days. The first message to a paid
model asks once; paid spend stops at a cap per 24 hours ($1 by default, Settings), enforced in the core. 0.1.22 (with
tazuna 0.1.143): a conversation in a worktree of its own (Cmd-K "New conversation in a worktree"): branch
`tazuna/wt-...`, the folder under tazuna's data folder, `.env*` files and `.worktreeinclude` paths copied in, the
project's `.tazuna/setup.sh` run if you say so, ten ports in TAZUNA_PORT; it shows in the sidebar as "project · wt-...",
and Cmd-K removes it (its branch stays). The PR panel (header chip, Cmd-K): the branch's pull request through gh, its
checks and reviews; a failing check or the review comments go to the agent in one click, no PR yet asks tazuna to
open one, a merged worktree offers its removal. CheaperInference joins the providers in Settings. 0.1.25 (with tazuna
0.1.147): the usage page's real-use score, the same rules as bench/realuse.py (now in the core): per lane (Claude on the
plan, the own loop) and per version and model, how often your own runs were a clear miss (stopped, rewound, an error, a
change thrown away, the next message correcting it or asking again) or met pushback ("wait, ...", "progress?"). On the
last 90 days: Claude 4% clear misses over 350 runs, the own loop 5% over 40.
0.1.26-0.1.27 (with tazuna 0.1.150-0.1.151): the core's command menu, end-to-end speed and Cheaper Inference fixes, and model providers' keys kept out of the agent's commands.
0.1.28 (with tazuna 0.1.152-0.1.153), creator mode for behaviour: /create asks "part of the window" (a panel or plugin)
or "something tazuna does": a command, a skill or a tool (an MCP server), made in a new conversation, checked by the
core, turned on with Enable after you read it. They work on every model: claude gets them as a plugin (--plugin-dir),
the own loop and the lean profile through tazuna (commands expanded, skills listed in the prompt).
0.1.29-0.1.32 (with tazuna 0.1.154-0.1.157): /create follows /data, and a creation holding a link or a private key fails its check.
0.1.33 (with tazuna 0.1.158), from 1.1: under each reply, "N calls" opens its model calls, one row each: what it called,
new and cached input, output, time to the first token, writing speed, the whole call's time and its cost.
0.1.34, the accessibility pass: axe-core (WCAG 2.2 AA and best practice) finds nothing on the main window, the palette,
usage and settings, light and dark (before: faint text at 2.3-2.9:1 in 31-45 places a screen, unlabelled landmarks, no
heading). Panels are dialogs: focus goes in, Tab stays inside, Escape closes them from anywhere in them (the palette
only closed from its search box) and focus goes back where it was; one focus ring everywhere; diff lines take a comment
from the keyboard; the reply's progress is announced. Reduced motion was honoured already.
0.1.35 (with tazuna 0.1.159): Settings lists the MCP servers for every model (add a URL or a command, check, log in,
remove, on or off for the conversation) and takes the folder's hook: a command after each turn that changed files, at
no token cost (the terminal's /mcp and /hook).
0.1.36, best-of-N (from 1.1): "Try on several models…" (Cmd-K, in a project) takes a task and two to four models; each
lane gets a worktree of its own (no setup script), its model, auto mode and the task. "Compare the lanes" shows each
one's state, cost (the cheapest finished one marked), time, files and lines changed and its checks; Open goes to it,
Keep removes the other lanes' worktrees after a yes (their branches stay). Lanes last while the window is open. A
dialog now also takes back focus that a conversation opening behind it took.
0.1.37 (with tazuna 0.1.160), the first run: "Set up tazuna" opens once and says what is set and what is left, each with
its own way there: Claude on the subscription (the claude CLI found, with its version, or how to install it), other
models' keys, who may see the code, the quick-chat key. "Choose later" closes it; Cmd-K "Set up tazuna" brings it back.
0.1.38 (with tazuna 0.1.161), from 1.1: review mode in the mode menu: a reviewer model answers command requests and
what it allows runs in a sandbox (tazuna 0.1.161's notes); the question card says while the reviewer checks it.
0.1.39 (with tazuna 0.1.162): sharing and the gallery (docs/PLUGINS.md): Share saves a panel or plugin as one file, Add
from a file and Browse the gallery bring one in. A plugin from either stays off until Read and enable, which now shows
what it would register and its code first (Settings' Enable turned a plugin on without showing its code before).
0.1.40 (with tazuna 0.1.163): the review sandbox tightened (tazuna 0.1.163's notes); a plugin from a shared file or the
gallery is marked as such and warns harder before Enable, and the trial run's list is shown as what it did there, not
a promise: the code is what counts.
0.1.41-0.1.42 (with tazuna 0.1.164-0.1.165): the review sandbox closes .git, the keychain and every system service but the
user-name lookup, and is macOS only for now.
0.1.51: the message box grows upwards with what is typed (it stayed one line and earlier lines went out of sight), up
to 40% of the window, then scrolls; its card's border shows the focus.
0.1.52: what is still going on moves, as in the terminal: a running step spins and its time ticks between the core's
views (a long command's time stood still), live thinking pulses and its words shimmer, and under the reply a spinner,
what it is doing with counting dots and how long it has run. Step times no longer wrap. Reduced motion stops all of it.
0.1.53: an opened step reads as words, not JSON: a read is its file and lines, other calls' inputs labelled lines; a
skill's, subagent's or page's answer is drawn as markdown, its JSON as labelled lines (a skill's findings came as raw
```json); commands' and files' output stays as it is. A failed step shows a cross, not a red check; a skill's name is
on its line.
0.1.54: every button answers the pointer: a hand, a hover background, a press (the hover colour was the pills' own
background in dark mode, the cursor stayed an arrow, half the buttons had no hover style); the accent buttons darken.
Hover colours keep every text level at 4.5:1 or more (light #e7e3db, dark #302e29).
0.1.55: a button with a border takes an accent-tinted one on hover (the lighter background alone barely showed in dark
mode); the composer's pills answer the pointer only when they can be used, and look dimmed when they cannot (during a
reply, or a model with one effort). The app looks for an update hourly, not every 12 hours.
0.1.56: Settings ends with the app's version and its core's ("tazuna desktop 0.1.56 · its core 0.1.173"); "tazuna 0.1.173"
alone read as the terminal's.
0.1.57: another conversation comes in with a short fade up, its title too, so a switch is seen; a project's chevron folds
and unfolds its conversations (it only ever opened: open meant "the active project"), its name opens it; the sidebar's
rows act as buttons for the keyboard (Tab, Enter) and the pointer.
0.1.58: Settings ends with Updates: the app's version and its core's, Check for updates (checking, up to date, or the
new version with Install and restart).
0.1.59: snackbars (lib/toast.ts): a check for updates, from Settings, Cmd-K or the menu, ends in one at the bottom: up to
date, the new version with Install and restart, or why it could not check; installing says so too.
0.1.60: the snackbar alone says it: the sidebar's update row and Settings' line are gone; a new version found by the
hourly check shows once, and stays until installed or closed.
0.1.61: the usage page opens with "Your accounts now": Claude's plan from claude's own /usage (no model call), the
providers' credits with a link to each page, and OmniRoute's accounts with their quota windows. A click on the rail's plan,
cost or balance card opens it.
0.1.62: the sidebar's Settings row hovers like the rows above it: the fill sits evenly around its line (it had no padding
below), with the divider above it outside the fill.
0.1.63: Settings in sections: each a heading, a line on what it is for, and a card of rows (a setting and what it does
on the left, its control on the right), with switches for on and off and a two-way choice for who may see the code. About
shows the version as a tag. Check for updates answers in the middle over a dimmed window (up to date, a new version with
Install and restart, or why it could not check): Esc, × or a click outside closes it and Settings stays; a snackbar at
the bottom had covered Settings' own text. A new version found by the hourly check still shows as a snackbar.
0.1.64: the main screen after the design review (2026-11-18, prototype mockups/v2.html): each number once (the model in the
composer, the plan and context in a bar beside send with its card on hover, the thread's cost in the header, an answer's
numbers on hover); no speaker labels; a reply's steps folded into one line; the right column is the work panel (changes,
checks, pull request, your messages), open in a project, ⌘\ to switch; the sidebar grouped by what each conversation
needs (Needs you, Working, Open), then Recent in two-line rows with project and age.
0.1.65: an update's restart no longer waits on a busy conversation: each core gets 3 seconds to quit, all at once, then is
ended (a core in a model call or a test run read the quit only when it finished, so "Installing… tazuna restarts by
itself" could stay for minutes). Quitting the app waits the same way.
0.1.66: an update shows its download at the bottom until the restart ("Downloading 0.1.66 · 3.0 of 6.0 MB", a bar, then
"Installing… tazuna restarts by itself"), with a 5-minute limit: GitHub's release storage served the 6 MB at 80-200 KB/s,
and "Installing…" alone read as stuck for over a minute. The sidebar's rows keep their height in a long list (it
scrolls; 0.1.64 squeezed them until they overlapped).
0.1.67: the second design review's fixes: below 1280 px the work panel starts closed and below 1000 px the sidebar opens
from the header; the composer's pills never wrap and stay readable during a reply; one live status per reply ("Working
12 s", or "Waiting for you" during an approval), its time kept across a switch; no empty "New conversation" rows; no
$0.000 in a new chat's header; numbers in tabular Geist, mono only for code; no "−0"; the side chat a header icon like the
panel's; "Ask tazuna to open one" for a branch without a pull request.
0.1.68: the two screens of the second review's prototype (mockups/v3.html). A new conversation opens on a start screen:
"What are we working on?", the composer in the middle with a pill for where it runs (a chat, or a project: its own new
conversation there), the last three conversations to pick up, the projects to start in. The usage page is in Settings'
cards: Right now (every account's meters and credits), Spending (three figures with quiet zeros, the daily bars with
plan and paid parts, the models), How your runs went.
0.1.69: the third review's polish: no square focus ring inside the palette's, the model picker's or the side chat's
rounded boxes (the ring is in the base layer now, so a field whose box shows the focus is not ringed inside it; bordered
fields turn their border accent); a change card's Diff opens the review view at that file (one diff view, with line
numbers, Stage and Revert); the side chat's box takes the main one's focus border and send button; the palette names the
permission modes with what each does.
0.1.70: from the comparison with the harnesses installed on the Mac (Claude, T3 Code, MonoCode, DeepSeek Harness, Hermes):
the model and its effort in one pill ("Opus 5.5 · high"), the effort levels at the top of its picker, which opens above
the whole box (it covered the box's text); a copy button on each answer, beside its numbers; each conversation in the
sidebar marked with its provider (a letter: C Claude, D DeepSeek, O OpenAI, G Gemini, M Mistral…; core 0.1.178 sends the
model).
0.1.71: a status bar along the window's bottom (prototype mockups/v4.html, variant B): the plan's 5 hours and week with
their bars and what is left, SubRouter's balance, this conversation's context, cache and cost, the app's version; a click
on the plan or the cost opens the usage page. It replaces the plan bar by the send button and the cost in the header
(each number once). A narrow window drops the cache and the version first.

0.1.72: the usage page's "What's contributing to your Claude usage" laid out, where it was claude's text as it came:
one period at a time (24 hours, 7 days), each cause with its share as a bar and its hint below, the command that helps
as a chip, the top skills, subagents and MCP servers as tags. The 7/30/90 days choice moved from the page's header to
Spending, the section it changes (with "How your runs went"): in the header it read as changing "Right now" too.

0.1.73: the model picker opens below the message box where there is no room above it (the start page, whose box sits
high, cut it off at the top), and its height is what the page has room for.

0.1.74 (design review 4, every screen and menu on test data; before and after compared side by side):
- One placement rule for every menu on the composer (usePlace): the permission and folder menus open above the whole box
  where they fit, else below it. The permission menu was cut off on the start page and covered the box's text elsewhere.
- A reply that failed shows an error card: the provider's message in words, Retry, its raw reply on request. The raw
  JSON was printed as the answer, after a "⚠", and a failed reply otherwise ended with nothing; a stopped one says so.
- Answers: # and ## are headings (all headings were bold paragraphs); a numbered list goes on from its number after a
  code block (it restarted at 1); lists nest; code blocks show their language and a copy button; table columns align as
  their |--:| line says; *italic*.
- The backdrop behind a dialog darkens in both themes (the ink at 15% turned the dark window grey); dialogs, menus and
  the palette come up with a short motion, as toasts and the work panel did. The usage page keeps one height.
- One format for every reset on the usage page ("resets Nov 25 at 12:03pm"; OmniRoute's read "in 5 d"); the status bar
  says "5 h · resets in 2 h 14 min" and shows no context and cache before a conversation; money as "$0.41".
- Models by name ("Opus 5.5") in the usage tables, the sidebar's second line (instead of a letter in a box) and the
  model button before the list arrives. The picker labels its columns and names the provider once.
- The text column is as wide as the message box; the start page's rows ring their focus inside the card; the palette
  marks the typed words and lists its keys; the review's diff keeps the code's colours; ⌘\ in the shortcut sheet;
  plainer Settings wording.
- `desktop/review/sweep.cjs` takes the screenshots of all of this on test data (`review/mock.js`): run before a release.

0.1.75: the sidebar fills its column whatever its rows (with one project and no conversations it shrank to them and left
a strip of the window's background beside it); the start page sits in the middle of the window, a little above it (12%
from the top left a tall window empty in its lower half); a lone "Start in a project" card spans the width. The sweep
has this new user's window now.

0.1.76: the conversation lists load once the conversation on screen has its view. A project opened before its core had
answered (right after launch) skipped the fetch, so the sidebar and the start page stayed empty until a switch to a chat.
In a project the start page offers that project's own recent conversations, and the open project's list is unfolded.

0.1.77 (design review 5, on real data: `desktop/review/bridge.mjs` runs the window on the real core, read-only, and
`review/real.cjs` goes through your conversations, projects, models, accounts and settings with the in-page checks of
`review/audit.cjs`: text cut without "…", contrast under WCAG AA, targets under 24 px, anything wider than the window):
- A core that does not start shows why and Try again; the demo's title, plan and cost no longer fill the window around it.
- The model picker's search takes the typing as it opens (0.1.74 to 0.1.76 it did not); a menu or picker that closes
  gives the focus back to its button; the permission and folder menus move with the arrow keys.
- The status bar's plan is the account's newest reading, not the open conversation's own (it changed with each
  conversation opened, up to days old).
- Conversation names say what a pasted link is: "app PR #1521", "Claude artifact", with the next line when the
  first was only a link (eight rows read "https://github.com/acme/a…").
- Opening another conversation closes the idle one on screen (it stays in the lists); the one on screen stays in Recent,
  marked; projects stay folded until unfolded (0.1.76 listed each project conversation twice).
- **`code`** inside bold or italic; money in cents from ten cents up ("$10.13", was "$10.127"), "< $0.01" and "$0" in the
  usage tables; "of 1M" (was "1000k"); "1 min" (was "1 min 0 s"); tools without a verb counted ("used 4 other tools", not
  "toolsearch ×3, guide"); the usage page's model table shows the eight most used, the rest on request; a provider's Save
  shows once a key is typed; the sidebar's row buttons are 24 px; a long first message folds to six lines.

0.1.78 (the user's four points with design review 6):
- The usage page's model table names the provider of each API run ("SubRouter", "Mistral", "OmniRoute"; recorded since
  CLI 0.1.182, inferred for older runs where only one provider serves the model, else "API") and every model by its name
  ("DeepSeek V4.1 Flash 1017 Fast", not deepseek-v4.1-flash-1017-fast). The same names in the model picker, its button,
  the header and the palette (one rule, `modelLabel`, with the terminal's `pretty_model` on the same cases).
- "Show all 32 models" and "Show fewer" are a full-width button with a chevron (it read as a line of text).
- No middle dots: a stat sits under or beside its value ("3% clear misses", then "3% pushback  468 runs"), and items of one
  line are apart by a hairline (`Sep`, `Parts`): sidebar rows, the line under an answer, the steps' line, chips, pills,
  the picker, Settings, the PR view. The lanes are "Claude plan" and "API providers" (were "Claude (plan)", "own loop (API)").
- The status bar's usage: three variants in desktop/mockups/v5.html, for the user to choose.

0.1.79: the status bar's usage is variant A of mockups/v5.html. On the left the account the conversation runs on (the
plan's 5 hours and week on Claude, the credit on SubRouter, Mortera or OpenRouter, the window on OmniRoute), its dot in
its standing's colour; beside it one badge when another account needs you: its name and reading when it is one
("OpenRouter $0.17 over"), a count when more. Hover: every account, the conversation's own marked. A standing per account
(lib/health.ts: fine, running low from 75% or under $2, stopped from 90%, at $0 or a lapsed login), not one score: 93% of
a week and $12.40 left add up to nothing anyone can act on. The readings come at the start, every 15 minutes and with
the usage page.

0.1.80 (design review 6):
- Under each answer its own cost and tokens (CLI 0.1.183's `run_cost` and `run_usage`): "$0.29, 673k tokens" where it
  showed the conversation's total so far ("$12.13, 4.8M tokens" under a 31-second reply).
- The steps say what a command runs, not the `cd "<project>" &&` before it; a short thought with nothing to read is no
  row of its own (thoughts from 1k tokens stay).
- "Your messages" keeps its rows' height and scrolls (a long list squeezed them and cut the letters' tails).
- The usage page names each OmniRoute account ("agy, someone") and says "OpenAI-compatible" for a generated provider id;
  plainer wording on the usage page and in Settings' About.
- The model picker's prices evenly: "0.021 / 0.064" for "0.0213 / 0.0639", "free" for "0 / 0".

0.1.81: when each window starts again, as Claude says it: "in 2 h 14 min" within a day, "Sat 3am" within the week,
"Nov 26" later, the exact time on hover (lib/health.ts `whenReset`). The status bar shows one: the window closest to
stopping you when one runs low (the week at 96%), else the soonest; it had none since 0.1.79. The card shows every
window's (the conversation's own too, where it said only "this conversation"), and the usage page writes Claude's and
OmniRoute's the same way (OmniRoute's had no reset in the card; the page wrote dates only). A window from 90% is red on
the usage page as in the status bar.

0.1.82: the usage page's accounts in groups under headings written out whole: "Claude plan", each OmniRoute account
("OmniRoute | agy | someone@example.com | Antigravity starter quota") with its windows by name below, "Credit with each
provider". Under each window the account and plan were cut to "…" in 200 px, with no way to read them (the user). The
review's in-page check (review/audit.cjs) now also flags text cut to "…" that nothing lets you read whole; on real data
it found only the start page's recent titles besides, which now have it on hover.

0.1.83 (the user): every window in the status bar with its own reset after a small ↻ ("5% 5 h ↻ 3 h 30 min ▬ 96% week ↻
Sat 2:59am"; the words and the exact time on hover), where one reset stood for the bar and the 5 hours' was missing. The
badge for another account has its own hover, what it means and what to do ("Your OpenRouter credit is $0.17 past zero.
Add credit, or runs on OpenRouter will fail."; a Claude window from 90%: "Once it is full Claude stops, or bills extra
usage if you turned that on. It resets on Sat 3am."); it opened the account card, the same as the plan beside it.

0.1.84 (design review 7, with an interaction crawl: every control on every screen hovered and clicked on real data):
- The status bar's account card in groups, as the usage page (Claude plan, credit, each OmniRoute account written out
  whole), every line wrapping; a flat list of 13 rows cut "OmniRoute OpenAI-compatibl…" and the resets.
- The spending chart is one stop for the keyboard, the arrows along the days; each of its 30 to 90 bars was a stop and a
  click on one did nothing.
- A link pasted without its scheme names itself too ("app PR #1476"), and a Jira issue as "Jira T-1214".

0.1.85 (the user): the badge is no button (the account beside it opens the usage page); several accounts that need you
name the most urgent and count the rest, "OpenRouter $0.17 over +2", the stopped ones first, each in the hover under "3
accounts need you" (it said only "3 accounts need you"); "Add credits".

0.1.86 (the user): the version at the status bar's end checks for updates on a click and answers in place ("checking",
"up to date" for a few seconds; an update found opens its dialog, as Settings' button); an update the hourly check found
shows there by itself, "update to 0.1.87" in the accent. It was a line of text that did nothing.

0.1.87 (with tazuna 0.1.185; design review 8, against the other harnesses' windows: Conductor, T3 Code, Cursor's agents
window; before and after of each change side by side, as review 4's):
- The message box completes. `/` at its start lists the conversation's commands with what each does (the core's
  `complete`: the terminal's menu), `@` anywhere the project's tracked files; arrows, Enter or Tab to take, Esc to shut.
  The placeholder says so. It was a plain text field: typing `/` showed nothing.
- Attachments are chips over the text (a name, a thumbnail for an image, a way to take it off), sent as paths after the
  message as before. They were paths typed into the message.
- An answer that names an image file (`out/chart.png` in code marks, or a markdown image) shows it under the answer, up
  to four, each only if it is there; a click shows it whole. The shell's `image_data` reads it (images only, up to 8 MB):
  the page's policy loads nothing from disk or the network. (Since 2026-12-24 a markdown image stands where the answer puts it; one on
  the web comes through the shell's `web_image`, by a click alone: http or https, 8 MB, 20 s, no cookies, no referrer.)
- Settings is one part at a time with a list on its left, and has Appearance: theme (System, Light, Dark; a flip now
  stays), text size (the webview's zoom) and the type answers are set in. A provider's key field shows when asked for.
- What floats lifts off the page (DESIGN.md's `pop` shadow, a lighter fill in dark), and a popover's list fades at its
  lower edge. Every `title` shows in the window's own tooltip (118 system ones). Selected text is the accent. A closed
  menu or dialog fades out; the work panel's column slides. All of it in lib/chrome.ts and styles.css.
- Scrolled up, a button goes back to the latest; an answer's calls open into view; one time format per answer ("16 min
  4 s" in the fold and under it); the approval card has the warn colour on its edge; the work panel says why it is empty
  in a plain chat.
- Not done from the review: the model picker's rows that need a key (one repeated sentence), the status bar changing
  shape between screens, days and pins in the sidebar, shorter copy on the usage page, the best-of dialog's raw ids,
  math, pasting an image, the app icon.
- The sweep (review/sweep.cjs, now with the message box's menus, chips, a picture and Settings' parts) ran in Chromium
  and, after the release, in WebKit (Playwright's, `chromium` swapped for `webkit`): 84 steps each, no page error. Then
  in the real window: the shell in dev mode with a script in the page that drives it and reports through `ui_log`
  (the zoom at 1.25 measured on the window's width, a dropped image's chip and thumbnail through `image_data`, which
  refuses a file that is no image, the tooltip, the `/` menu on the real core, a closed menu's and dialog's fading
  copy, the panel's column mid-slide), with the window captured at each step. Not seen there: a picture under an
  answer (the same `image_data` and `<img>`), the `@` menu (seen on the real core in a browser).

0.1.88 (the user, with MonoCode's bar as the example): a refresh button at the
end of the status bar's account reading (two arrows; the single one marks a reset). It reads every account again
(claude's own /usage, a few seconds, no model call), turns while it does, and says on hover when the reading on screen
came ("read 4 min ago"). The reading came only at the start and every 15 minutes: a stored one from an hour before
said "week 99%" where the live one said 72%. Seen in the real window against the real accounts (5.7 s).

0.1.89 (the user: "it was stuck at 15%, then I refreshed it once and it became 21%"): the status bar's usage follows the work, not the clock.
- Between full readings the plan's 5 hours and week come from the conversations themselves (lib/health.ts, `withLive`):
  claude's rate-limit event during a reply, which the core already kept and the bar ignored once the first full reading
  had come. Free. In 101 stored recordings it comes about three times a turn, 55 s apart at the median while a reply
  runs. The week on one model is not in it and waits for a full reading.
- The full reading (`claude -p /usage`: the CLI for about six seconds, no model call) is asked for when a reply ends, when
  the window comes back after three minutes or more (other programs spend the same plan), every 15 minutes while a reply
  runs, from the usage page and from the bar's button; an automatic one at most once a minute. Idle, none: it was every
  15 minutes whatever happened.
- Checked with a clock the test moves (12 cases: one reading at the start, none 10 minutes into a reply, one at 16, the
  conversation's newer numbers in the bar, one when the reply ends, none through an idle hour, one when the window comes
  back, none when it comes back again at once, the button always); the real window does get its focus event.

0.1.90 (with tazuna 0.1.186; the user: the refresh "takes like a few seconds", MonoCode's feels instant): a click on
refresh shows the plan's numbers in under two seconds where it took 5.7 (the core reads the plan over the CLI's stream
and sends it first, tazuna 0.1.186's notes; the bar takes that line, `accounts_plan`, and keeps the other accounts as
they were until theirs come a moment later). Timed in the real window, stamped when the button's state changes.

0.1.91 (with tazuna 0.1.187; the user, three things from one afternoon):
- The status bar's usage in MonoCode's few characters: "Claude ▬ 36% 2h 14m | ▬ 79% 1d 2h", a window being its meter,
  how full it is and how long until it resets. It read "Claude plan ▬ 36% 5 h ↻ 2 h 14 min ▬ 79% week ↻ Sat 3am": each
  window's name and a ↻ before its time ("way too much text"). Which window and the exact time are on its hover and in
  the card. The meters stay (their amber and red are the warning); no logo, the word.
- A window whose reset has passed reads "0% new" (a new one starts with the next message): claude's usage page goes on
  saying what the finished window held, and the bar said "100% 5 h, resets now" through two refreshes. A reset further
  off than its window is long is one that has passed (a time with no date was read as tomorrow's).
- A step cut off by a stop is "■ Asked a subagent | stopped 1.4 s" and counts no further (tazuna 0.1.187's notes).
- review/mock.js: the plan's resets move with the clock (its fixed dates had passed).

0.1.92 (with tazuna 0.1.188; the user: "see the background chat (the subagent that the main agent spawned)", as the
terminal's ctrl-b):
- A subagent's own conversation opens beside the one that started it (components/AgentPanel.tsx, the side chat's
  column): what it was asked, each step, what it wrote, drawn as any conversation and read only; it follows the agent
  while it runs (asked again every 1.5 s) and has a Stop for it. From "Open" on any "Asked a subagent" step, also in a
  resumed conversation, and from the row below.
- While claude's work goes on after a reply, a row over the message box says so: "Subagent in the background", what it
  is doing, its tokens, "Watch" (a command in the background the same, without the conversation). The conversation
  looked idle while a reviewer ran and spent the plan.
- claude passes on a subagent's steps and messages, not its reasoning (none in the recordings): the panel shows what it
  did and said.
- Checked on a real session's recording through the core (three subagents' conversations of 40 to 112 steps; the one
  stopped before it began has none) and on test data (review/mock.js has one working; the sweep opens it). Not seen: the
  real window, and one followed live (that takes a real reply).

0.1.93 (the user: "every single time I reinstall an update and open a chat it keeps asking me this", and the new-chat
page flashing before the chat):
- The macOS app is signed with tazuna's own certificate (self-signed, free; .github/workflows/desktop.yml). macOS knows
  an app by its signature: ad hoc, that was each build's own hash, so every update was a new app and it asked for the
  Desktop folder again. Signed, it is "dev.tazuna.desktop and this certificate" in every build (two test binaries signed
  so had the same requirement; the app built here with it verifies and starts). One more question on the first signed
  update, then none: that last part is seen only after two signed updates. Not Apple's signing (still no $99): a
  download's first open warns as before. (Since then macOS calls the downloaded .dmg "damaged" and offers only the
  Trash: `xattr -d com.apple.quarantine ~/Downloads/tazuna_*_aarch64.dmg` before opening it, as the README says.) The certificate is beside the updater's key (~/.tauri/tazuna-macos-signing.*)
  and in the repository's secrets; without it macOS asks once more after the next update, no more than that.
- When GitHub has no macOS machine (the first try was enough for 24 of 52 desktop releases from 2026-12-21 to 31), the Mac files can be
  built here: `./release-mac.sh desktop-vX.Y.Z` (or `vX.Y.Z` for the terminal) builds them from the tag and checks them, with `--publish` it uploads them
  and has sign.yml sign and publish. About 9 minutes, up to 5 GB of disk. It takes Apple's SDK of the last public release: an app built with a newer one gets
  another look and behavior from macOS.
- Opening a saved conversation no longer shows the start screen for a moment first: its core comes up empty and its
  messages follow, and the window drew "What are we working on?" in between (0.8 s with a slow one, in the test; long
  enough to see while macOS asked its question).

0.1.94 (with tazuna 0.1.189; the user: "is it only supposed to have 2 commands? what about for mcp, for other commands
etc?"):
- The terminal's panels and switches are commands in the box too, and open the window's own: `/model` and `/effort` the
  model picker under the box, `/mcp`, `/login`, `/data`, `/route` (and `/hook` in a project) their Settings page,
  `/usage` and `/keys` their views, `/new` a new conversation here, `/resume` the palette on the conversations, `/diff`
  (in a project) the review of uncommitted changes. Taken from the menu or sent alone, one runs at once and leaves the
  box empty; nothing goes to the agent. Before, a typed `/mcp` went on to it.
- With core 0.1.189 the menu has claude's commands and skills before a conversation's first turn too.
- Seen on the real core (review/bridge.mjs) in a project's new conversation: the menu with 24 entries, `/mc` and Enter
  on Settings' MCP page, `/model` on the picker, `/resume` on the palette, no page errors. Not seen: light theme and
  the small window sizes.
- Design review 9, the quick fixes: a saved conversation whose model is gone shows its messages and a muted line that
  says so (it opened empty under a red "/model to the model it used first"); the status bar names its two windows ("5h",
  "wk"), and hides context and cache while they are 0; only Search keeps its key chip (New chat, Open folder and
  Settings show theirs on hover, the start page's Open folder card and Search hint lost theirs: eight chips on the
  start screen read as a cheat sheet); an error says its code once; the jump-to-latest button sits on a fade, not on a
  message's words. Seen on test data (the sweep, both themes) and on the real core with saved conversations.
- Design review 9, the user's picks from the prototype (mockups/v6.html): saved conversations under Today, Yesterday,
  This week and Earlier with short titles (by rules, no model call; a renamed one keeps its name), no model on the row,
  and the header saying what the title left out; the review as a pane over the conversation (Esc goes back), every
  file's diff one under another, changed words marked, Unified or Split, Stage and Revert per file too, comments with
  Add and Cancel; the usage page folding idle accounts, providers without a balance, and how the runs went. Seen on test
  data (the sweep, both themes, a comment written and sent, split) and on the real core (titles, date groups, usage).

0.1.95 (with tazuna 0.1.191; design review 10, set beside Claude, T3 Code, MonoCode, ZCode and DeepSeek Harness and the
terminals of Claude Code, Codex, opencode and pi; the user picked from the prototype mockups/v7.html, "lets do all of these"):
- A mark of its own: 手 (te, the hand of 手綱) drawn in the icons' round stroke, its last stroke ending in a rein's loop
  (components/Mark.tsx). It is the app icon (app-icon.svg, paper on indigo on macOS's icon grid; the ≡ read as a menu
  button), the sidebar's tile (a system font's 手 until now) and, as two cells, the terminal's welcome.
- Paper on the desk: the conversation is one sheet (12 px corners, a hairline and a soft shadow, 8 px from the window's
  edges), and so is a side chat or a subagent beside it; the sidebar, the work panel and the status bar lie on the desk
  without borders, and the work panel's parts are sections apart by a rule, not cards.
- The sidebar: what needs you or works lifts out (Needs you, Working); a conversation open with nothing to do stays under
  its day with an accent dot and × closes it (the row you clicked jumped into an "Open" group); rows slide to their new
  place (200 ms, kept by the conversation's id); the list fades at both ends (headings were sliced under Open folder); a
  list whose rows all say the same place drops it; a gear for Settings (an "S" in a circle read as an avatar).
- The message box: one pill style (the where-pill was dashed, the mode pill had no chevron), and no mode pill or Mode key in
  a plain chat, where nothing asks for permission.
- Answers: tables with rules between rows and a quiet header (a full grid); TeX drawn as MathML by the system
  (lib/math.tsx, a subset: scripts, \frac, \sqrt, Greek, operators, \text): $…$ only with a backslash, ^ or _ inside, so
  "$5 and $10" stays money, and \(…\), $$…$$, \[…\]. A reply's steps unfold and fold in height.
- The status bar names another account that needs you quietly (a dot in its colour, faint words), not as a red chip on
  every screen.
- The review: a wrapped line hangs under its own indent; the usage page: the paid part of a day solid over the plan's light
  part (a pixel-high dark cap before), days as "Nov 6" (were "11-06" and "2026-11-06"); the last middle dots are hairlines.
- The side chat's box sits on the main box's line. Already so, and left: the long draft's 40% cap; the start page names
  the project when it runs in one.
- Seen on test data (the sweep, 88 steps in Chromium, both themes, three sizes; the answer with math in WebKit), out/review-10.

0.1.96 (with tazuna 0.1.192; design review 11, both the window and the terminal: every screen of the sweep, an interaction and
motion crawl, a WebKit pass, the real window; "no pass" on defects seen on everyday screens. The look's changes wait for the
user's pick from the prototype mockups/v8.html):
- The header's title uses the row: it was cut at 60% of its own words' width with the header empty beside it ("Bump the TLS
  library to the late…"), on every conversation whose title was its whole first message. A long folder name gives way too.
- Sidebar rows no longer fly over each other with a project unfolded: a conversation listed twice (its day, its project)
  had one id for the slide, so each render slid one copy from the other's place. The project's copy does not slide.
- A long link, path or unbroken word wraps in an answer (it ran off the sheet and the transcript scrolled sideways).
- Shortcuts as this machine's keyboard says them (lib/types.ts `keysOf`): "Ctrl+K" on Windows and Linux, where every
  chip, tooltip and the shortcut sheet showed ⌘.
- The usage page says what its meters show: how much is used ("36% used"), where the line over them said "what each
  account has left".
- Dialogs fit the smallest window (960x600): Settings was 620 px tall and lost its lower 60.
- One clock: "9:39pm" in the sidebar as on the usage page (it said "09:39 PM").
- Tooltips: none over rows that moved under the pointer after a click (it covered the answer's first words), none on a
  sidebar row whose title is shown whole; a control with an icon alone keeps a name for a screen reader while its tooltip
  is up.
- A side chat's and a subagent's header are one row at the conversation's header's height (three rules at three heights);
  the work panel's button goes while a subagent's sheet has the column, as with a side chat (it stayed, pressed).
- What floats without opening from a button (a toast, the status bar's cards, the chart's tip, the narrow window's
  sidebar) has the pop shadow and fill (`tz-float`): they had the composer's shadow, none in dark.
- Rename and Remove on a sidebar row come with keyboard focus, not only the pointer; the remove question keeps the
  row's name and height; a spinner still turns under reduced motion (slower); the start page's cards are the box's
  width in a narrow window; the sidebar's search field shows in light (its fill was the desk's own colour); Allow is as
  tall as Always and Decline; the line under the box says the plan is nearly used once; Best-of names its models as the
  picker does; "▸" became the icons' chevron; the list's last row is clear of the fade.
- A check that gave no result (the test command is not installed, core 0.1.192, or it ran out of time) reads "Could not
  run" or "Timed out" in the work panel, with a quiet mark: not a red "Failed".
- A call you declined is a quiet "declined" step (core 0.1.192 marks it), not a failed one with the sentence meant for the
  model under it.
- An independent review of these fixes found thirteen more defects, fixed here: after a click the keyboard got no
  tooltips until the mouse moved, and the next control under the pointer none at all; the title still ran under the
  buttons in a narrow column (the title and the folder now give way, the rest first); at text size Large the dialogs were
  wider than the smallest window (`max-w-[calc(100vw-5rem)]`); a row's Rename and Remove are in Tab's way in WebKit and
  Chromium (unseen, not `display: none`) and no longer stay on a row clicked with the mouse; the remove question leaves by
  Esc, Cancel or the focus going elsewhere, with the focus back on the row; the panel's key does nothing while a side chat
  or subagent has the column; a check that found no tests reads "No tests found", not a green "Passed"; Best-of's lanes
  name their models as the picker does and say "timed out" or "could not run"; a control with words keeps its tooltip
  as its description for a screen reader.
- The sweep shows the first-run setup (it showed the start page in its place) and no longer waits 30 s for a pill a
  chat does not have.
- Seen on test data: the sweep (86 steps, both themes, three sizes, no page errors), and each fix measured in the browser
  (out/review-11/verify). Not fixed here: a duplicate-key warning from an answer with math (console only); two findings
  that need the real core to judge (the start page's echo of a sent message, "Ask tazuna to open one" during a reply).

0.1.97 (with tazuna 0.1.193; design review 11's look, the user's picks from mockups/v8.html: "all"):
- The start page has the user's own day on it: the mark at 44 px, the question, then "Today 13 runs | $0.41 paid | 93%
  from the cache" from the run log (no line on a day without runs, no part that would be a zero; a click opens the usage
  page; read again when the page shows and at midnight).
- A receipt under every answer: a faint line that is always there ("$0.031 | 10.2k in (87% cached) | 560 out | 38 s")
  and unfolds a slip of paper: a row per model call (its model, what it did, in, cached, out, time, price), the tools'
  time, the total at API prices, "On your Claude plan: not billed" or "Paid to SubRouter", and what the same would have
  cost without the cache. Every statement comes from what the core recorded for that turn (core 0.1.193): a turn from
  before says "Total" and nothing else; a turn that went to two providers names both; rows that do not add up to the
  total say why (the CLI's exact total against list prices; subagent calls that are in the total). "this chat $0.05" in
  the status bar opens the conversation's receipt (its turns, plan and paid apart, a row for what runs now).
- Dark has depth: the sheet is lifted (#211f1b on the desk's #121110, 1.15:1 where it was 1.08:1), with `faint` a step
  lighter so every text level stays at 4.5:1 or more on every fill.
- A project conversation with nothing to show (no change, no check, no pull request by number) folds its panel into a
  "Changes 0" tab on the sheet's edge; it opens by a click, by ⌘\, or by itself when work arrives. A choice made by hand
  holds for that conversation only (`panelState` in lib/types.ts, with its self-check).
- The transcript fades under the header and over the box (two gradients over the scroller, clear of its scrollbar).
- One segmented control (a raised key on a field track, a real radio group: one Tab stop, arrows, Home, End), one quiet
  and one accent button, one dialog shell at 600, 780 or 860 px (components/Controls.tsx); 32 inline buttons and four
  inline segmented controls went.
- The model picker's search takes words in any order, as the terminal's does now.
- The "asks" badge on a row under "Needs you" is a dot (the row said it three times); no "Start in a project" card on a
  project's own start page.
- A receipt says "about" for a stopped turn's estimate, "–" for a call whose cost was not reported, and counts the tries
  that are not in a total; "without the cache" is the turn's own cost plus what its cached tokens would have cost at
  the input price, and is left out where that cannot be said (subagent calls in the total, two providers, no prices).
- Independent reviews found eighteen defects in the first build and four more in the receipt's rules (a receipt took its
  payer from the conversation's current model, the tab's choice was window-wide, a gh error kept the panel open, list
  prices stood beside a provider's billed figure), fixed before this release.
- Seen on test data: the sweep (138 steps, both themes, 980 and 760 px, text sizes Large and Larger, no page errors) and a
  WebKit pass of the new states (out/review-11/built3). Not seen: the real window on the real core; classic scrollbars
  on Windows and Linux (the tab's and the fades' inset there).

0.1.98 (with tazuna 0.1.194):
- A chat hands what it cannot know to the agent (the user asked a chat for the weather and the crypto market): the
  model's reply `[[agent]]` never shows; the agent answers in one turn that fetches and searches without asking and asks
  before anything else, and the answer says "answered by the agent · needed to look something up". The chat stays
  one conversation in the sidebar. Every chat answer has "Send to agent" beside Copy. An approval in a hand-off has no
  "Always". Measured on four models before it stayed (CHANGELOG 0.1.194).
- SubRouter's balance in dollars (it showed $0.046 for $0.32), Mortera's models back in the picker.
- Seen: the sweep on test data (144 steps, both themes, the hand-off tag and Send to agent), the hand-off on the real
  claude CLI in the terminal. Not seen: the desktop window on the real core.

0.1.99 (with tazuna 0.1.195): a hand-off on the own loop can search the web (Exa, no key needed); its steps read
"Searched …" in the fold.

0.1.100 (with tazuna 0.1.196): Settings → Providers lists yours first (a key, or a local server running) and folds the
other 69 under "More providers" with a search; a provider's terms note sits on its row; a model without a key says "No
key yet · add one in Settings" and opens that provider's settings. The fold has no "ToolSearch" step (Claude Code
loading a tool), a step that waits for your answer says so without a clock, and a declined step is not counted as run.

0.1.101 (with tazuna 0.1.197): sign-ins next to keys (core src/oauth.rs). Settings → Providers has ChatGPT ("Continue with
ChatGPT": OpenAI's Sign in with ChatGPT for open-source apps, the browser, then "You're using your ChatGPT plan" once),
GitHub Copilot and SuperGrok ("Sign in": a code to type on the provider's page, shown on the row; they send another app's
identity, so the first one asks "I understand, sign in" under its warning, and the answer is kept). Signed in, the row
sits under Yours with Sign out; its models are in the picker ("on your plan"), never picked by tazuna on its own; a
model of one not signed in says "Not signed in · sign in in Settings". The usage page's ChatGPT row says "Manage usage".
- Seen: the sweep on test data (the picker's not-signed-in row, the warning, the code, ChatGPT's welcome, signed in).
  Not seen: a real sign-in (no account was used).

0.1.102 (with tazuna 0.1.198): Gemini CLI and Antigravity in Settings → Providers ("Sign in" under their warning: Google's
sign-in in the browser, then the account's Code Assist project); Antigravity's models include the Claude models its plan
serves, as Copilot's do. A signed-in row says "signed in" once: its outcome line is the account and its models ("3 models
in the model picker"), never a terminal command. Mistral and Mistral Vibe are two rows (per token, or the Vibe plan); a key
saved for both asks on each row which it is ("Yes" keeps it there; a new API key over it keeps the old one under Mistral
Vibe, unused, with "Yes" or "Remove it"). A key's save says how it went on its row, not in the conversation. A Gemini CLI
account that needs its Google Cloud project gets a field for it on the row. Signing out of a Google sign-in keeps
Google's grant (removing it at myaccount.google.com/connections also signs the real app out). A plan's model (a
sign-in, a plan key) shows the quiet line under the message box, "→ GPT-6.2 Sol on your ChatGPT plan", as a paid model's
does. Claude's thinking variants read "Opus 4.6 thinking".
- Seen: the sweep on test data (the Google rows' warning and signed-in state, Antigravity's picker, Mistral's two groups,
  the unsure key, the plan line). Not seen: a real sign-in (no account was used).

0.1.103 (with tazuna 0.1.199; design review 12, the first driven as a new user on the real core: a fresh home folder, claude
signed out, a scripted model on LM Studio's port, the production build in WebKit; the user had kept finding what the
reviews on test data missed):
- A new user without Claude: setup, the picker and an error now agree that claude is signed out (`claude auth status`);
  the error says it once and says to run `claude auth login`; Settings → Providers has a Claude row (signed in, not signed
  in with the command to copy and "Check again", not installed); the line under the box says "Claude isn't signed in".
  A model picked by hand that is not Claude is where new chats (and projects) start; signed out, a project with no pick of
  its own starts on the chat's.
- No trust bar in chats (it came from ~/.claude, Claude Code's own folder).
- One conversation across a model switch and a Retry: the new model gets the conversation so far, the list shows one row,
  "continued on X" marks the switch; Retry runs the failed turn again without a second copy of the question.
- A reopened conversation keeps its change cards; edit approvals show the change; the work panel never opens or closes by
  itself (its button counts the changes as they land), so the answer never moves sideways under the reader.
- Answers: strikethrough, rules, setext headings, task lists, line breaks inside a paragraph, inline math by pandoc's rule
  (money stays money, code and shell variables stay text), tables whose code cells wrap.
- Messages sent during a reply wait in the window and go one at a time; Stop gives them back to the box. A rate-limited
  chat says it is retrying while it does. Short asides before later steps go into the fold.
- Smaller: "<1 s", no "−0", no receipt under a turn that answered nothing, "Edit main.rs · declined", a step's time from its
  Allow, no "of 200k" for an unknown window, the header's faint part only what the title left out, the picker's empty
  Score column gone, the status bar's accounts in words ("$0.17 below zero and 4 more"), menus with their ARIA roles, no
  permission modes in a chat's palette, the start page fitting 960×600, tooltips only after the pointer moves.
- Independent reviews found 16 defects in the core's first round and 11 (2 major: an approval showing another file's
  diff, queued messages saved late) in the window's; fixed before this release.
- Seen: every fix on the real core (out/review-12/desktop-fix, z01-z12 the last pass), the sweep (210 steps, no page
  errors), WebKit and Chromium. Not seen: the real Tauri window, a real Claude sign-in, Windows and Linux.
- Prototype for the next step: mockups/v9.html (the title bar in the traffic lights' row; the open work panel keeping
  the column's left edge), waiting for the user's pick.

0.1.104: an edit's approval shows the change only when it is the asked call's for certain (its exact path, or the one open
call whose path ends in it); otherwise only the path, as before 0.1.103. It fell back to another open call, so two edits
waiting at once could show the wrong file's change before Allow (an automated security review of 0.1.103).

0.1.105 (with tazuna 0.1.202): a claude.ai artifact linked in a message is read on Claude (Claude Code's Artifact tool,
switched on for a conversation once it holds such a link). The user's conversation had answered "I couldn't open either
plan from this session" for two artifacts their account could open.

0.1.106 (with tazuna 0.1.204; the user's picks from mockups/v9.html, "A2 and B3"):
- The title bar is one row: the window's buttons, the brand and the conversation's header on one line (the lights at
  trafficLightPosition {x: 20, y: 30}, measured in the real window on macOS 26: their top sits at y - 8.5), the sheet still
  inset with its rounded top; the row is laid out in screen points, so text sizes Small to Larger keep it on the lights' line.
  Drag regions: the sidebar's top row, the sheet's header and its title, the desk; never a button or Search.
- An open work panel no longer moves the answer: the reading column keeps its left edge and narrows (700 to 614 px at
  1440); where the text would fall under 580 px (under ~1372 px, or no sidebar) the panel floats over the conversation
  (Esc, a click outside, the tab or the header button close it; focus goes in and back). The transcript keeps following a
  reply when the column narrows; "Jump to the latest" is centred on the column.
- Esc closes the innermost thing first: a menu, then the floating panel, then it stops the reply.
- Below 1000 px, Settings and Search open over the sidebar (they opened under it, and the first click only closed it).
- Qwen Cloud's Token Plan in Settings → Providers (core 0.1.204).
- An independent review of the first build found eight defects (the reply no longer followed when the panel opened, the
  floating panel's click-outside caught by Tauri's drag script, Esc order, focus, the zoom, the jump button, classic
  scrollbars), fixed before this release.
- Seen: the sweep (392 steps in Chromium and in WebKit, no page errors), the real window at 1440 and 960 and at every
  text size (out/review-12/a2b3/real2).

0.1.107 (with tazuna 0.1.205): Qwen Cloud's Token Plan models take an effort in the model picker (their levels from the
same service's models.dev catalog); they had none to choose.

0.1.108 (with tazuna 0.1.206): a chat asked "do you have access to my PC stats?" (or "can you browse the web?") hands the
question to the agent, which can, instead of answering "no".

0.1.109 (with tazuna 0.1.209): a new permission mode, full, which never asks (the old auto); auto now asks before a
destructive command (rm or chmod outside the project, force push, reset --hard, sudo, disk tools), with the rule in the
question. The mode menu lists full last, and its pill turns the warning colour while it is on.

0.1.110 (with tazuna 0.1.211): on Windows the app starts its core without a console window; every launch opened an
empty `tazuna.exe app-server` console over the app (found and fixed by Devin's QA run on Windows, PR #5).

0.1.111: one "tazuna desktop X is out" message at a time: two releases an hour apart stacked "0.1.109 is out" over
"0.1.110 is out". Either button installed the newest (the install looks for it again), but the older message read as
installing an older version.

0.1.112 (with tazuna 0.1.212; Devin's QA and design runs, PRs #7, #9, #10, #14, #17, #18): the message box's `@` file and
`/` command menu works (the window's bridge refused the core's "complete" request); a new chat that cannot send says
why under the message box; the review shows uncommitted files in a folder with no commit yet; a draft stays visible
when the window narrows; outside the app (the browser demo) everything says it is read-only.

0.1.113 (with tazuna 0.1.213; PRs #19, #22): a message the core refuses comes back into the box, as it was typed; a
jump from the narrow work panel closes it and shows the message it went to.

0.1.114 (with tazuna 0.1.214): Cmd-V of an image (a screenshot, or an image file copied in Finder) attaches it, with its
thumbnail, as a picked or dropped one does; the paste went nowhere before. The bytes are saved in a private temp folder
(src-tauri paste_image) and the message names that file; a Finder copy's name is not typed in as text. The design sweep
pastes one (d-paste-image).
Also from Devin's runs (PRs #26, #27, #29): the sidebar reads the run log once per refresh (20 folders: 1.1 s to 34 ms);
the model picker loads a newly configured provider's model list instead of waiting for the hourly refresh; the narrow
conversations drawer is a real dialog (focus stays in it, Esc closes it, a close button).

0.1.115 (with tazuna 0.1.215): a message queued behind a reply can go now: "Send now" beside "Queued: goes after this reply", or ⌘↩ (Ctrl+Enter)
in the box while a reply runs, stops the reply and sends that message at once (the user: "users should have the option to
force a reply … if they dont want it queued"). Not sent into the running turn: claude takes a message mid-turn only at
its next tool call, and as a turn of its own when the reply is plain text (tried on Haiku 5.5), so stopping first is the
one way that always answers now. A command still running stops too, as with Stop. Your messages keep their line breaks
and tabs: a pasted list or table ran together into one paragraph. The design sweep covers both (d-send-now,
d-send-now-key).
Also from Devin's runs (PRs #31 to #35): the model picker says which provider lists are ready, loading or unavailable, and
fetches a missing one again; unused code and a dependency went.

0.1.116 (with tazuna 0.1.216): in full mode a question a chat hands to the agent runs without asking too, as every other
turn in full does.

0.1.117 (with tazuna 0.1.217): a subagent's Watch showed "Reading what it has done so far…" for good, and its Stop did
nothing: the window's bridge refused both requests ("agent", "task_stop") and the error went nowhere, as "complete" did
until 0.1.112. A test now reads every request lib/tazuna.ts sends and fails on one the bridge would refuse. A message's
attachments show as tiles under it, not as paths in its text: an image as a thumbnail that opens whole over the window
(a click or Esc closes it), another file by its name; the conversation's title leaves the paths out too. The design
sweep covers it (d-message-attachment).

0.1.118 (with tazuna 0.1.218): a mode picked (shift-tab, the mode menu) shows at once and reaches the agent 0.7 s after
the last pick, so one passed on the way never judges a call; switching to full or auto answers the question waiting
where the new mode would not have asked. From Devin's runs (PRs #36 to #39, #41): a pasted image attaches on macOS in
every form Tauri hands it over, and on Linux; a refused routed message comes back into the box; a saved model whose list
is still loading is put back once it is; the model picker stays inside the conversation.

0.1.119: a plain chat shows its permission mode too, under the box and in Cmd-K. It was hidden there ("nothing there
asks"), but a question a chat hands to the agent asks for each command in every mode but full, and a chat in the home
folder (not a repo) starts in ask: the user got 17 questions in one chat with no way to see or change the mode.

0.1.120 (with tazuna 0.1.219): in auto, a question a chat hands to the agent asks only before a destructive command, as
every turn in auto does; ask, edits, review and plan keep its once-only questions.

0.1.121 (with tazuna 0.1.220): a new chat starts in auto (or the mode chosen), not in ask: the home folder it runs in is
not a repo, and the rule for a project outside git made every chat start in ask.

0.1.122 (with tazuna 0.1.221): a chat outside git switched to an agent profile drops to ask, as a project there starts.

0.1.123 (with tazuna 0.1.222): removing the conversation on screen from the list closes it, and a new one takes its place;
it stayed, and a message sent there put it back in the list (the user, 2026-11-24). A saved conversation clicked is its
row from the first frame: until its messages came it matched no row and showed as a "New conversation" of its own for a
second or two whenever another conversation was still working. The design sweep covers both (d-remove-open-conversation,
d-open-saved-no-new-row). After a stopped hand-off, "please continue" carries its question (tazuna 0.1.222).

0.1.124: typing no longer makes the conversation above jump up and down (the user's recording). The message box measured
its height by setting itself to "auto", one line for a moment: the conversation grew, the browser pulled its scroll back a
line, and the next key pinned it to the bottom again. The box is now measured on an invisible twin out of the layout.
In Chromium the scroll went back and forth while typing before, and moves once now, as the box grows a line. The design
sweep checks it (d-typing-keeps-scroll).

0.1.125 (with tazuna 0.1.224), design review 13: the user's own use against the real core, plus independent reviews.
- A permission question no longer takes the keys of a message being typed: the 'a' of "explain" had approved a force push
  for the whole session. Keys typed into the message box (empty or not), the palette, a dialog, a menu or the side chat
  never answer; a y / n on the card itself counts after the question has shown for 600 ms, Shift+Tab from the box reaches
  its buttons, and focus goes back to the box after an answer. A command auto asks about as destructive shows why
  (`risky_why`), offers no Always, and gives Allow and Decline the same weight.
- A send the core refuses puts its text back in the box with the error above it, in a conversation as on the start page;
  the refused message leaves the conversation, its title and the sidebar (the core marks the notice `rejected`).
- The model picker works from the keyboard (arrows, Home, End, Enter); Enter on an empty search only closes it.
- A run's folded line says how many steps failed.
- The mark is new: 手 as a 9×9 bitmap, paper on ink (the user's pick of six, kept in mockups/logo.html with the stroke mark
  it replaced). The app icon, the sidebar, the start screen and receipts use it.

0.1.126 (with tazuna 0.1.225), design review 13's approved prototype (mockups/v10.html, D1-D4) and two reviews:
- While a reply works, the mark writes itself in stroke order beside "Working", with the reply's own tokens out ("↓ 1.2k
  tokens"); the sidebar's mark works while any reply runs. Reduced motion keeps it still.
- An accent of your own in Settings › Appearance (Indigo, Jade, Amber, Rose, Graphite): buttons, focus and selection
  follow it; what means a state (running, usage meters, code keywords) stays indigo (`--live`), and plugins' own colours
  are left alone. A selected row has a thin ring, so it never reads as a hovered one.
- In chats, an older answer shows its cost line on hover; the last keeps it. Agent runs show everything.
- The mode pill says how free it is: full warn-tinted ("full · never asks"), plan tinted.
- A name you gave a conversation stands while its reply runs too (rows, header, notification), not only once it is done.
- The app icon's bitmap sits with room around it (64% of the tile, was about 85%).

0.1.127 (with tazuna 0.1.226), the user's asks of 2026-11-25 (prototype mockups/v11.html):
- The receipt shows each call's time to first token, its writing speed ("219 t/s") and its cache hit rate, with a totals
  row; a plan run reads "Total at Mistral Vibe's API prices / On your Mistral Vibe plan · not billed", a plan with no
  published price shows no amount, never "$0".
- A Stats section at the top of the work panel, for this turn or the whole conversation: In with its cache share, Out
  with t/s, cost, calls; time to first token, writing speed and cache hit rate per call as sparklines (hover or arrow keys
  for each call's value); the context's fill. Live while a reply runs, numbers counting up; reduced motion jumps.
- The usage page names each plan ("Mistral Vibe plan") instead of calling every plan run Claude's.
- A refused message comes back into the box once, not twice (after #53).

0.1.128 (with tazuna 0.1.227): the Stroke Order mark (#57, the user's pick from mockups/logo-directions.html): 手 as four
separate strokes that a running reply writes in order on its Working row, the sidebar's mark pulsing while any reply
runs. Paper on warm ink like the rest of the app, and centred on its tile (it came in cool graphite and 32 px left of the
middle). The receipt keeps each call's timing on its own row (#58, #59).

0.1.129 (with tazuna 0.1.228), design review 14's fixes (a user-level pass on the real core with a new user who has no
Claude, plus an anti-AI-slop round; the visual proposals wait in mockups/v12.html for the user's pick):
- A send refused because the model cannot run says so in words ("Claude Code isn't installed.", Install page, Choose
  another model) and goes once the model changes; the core now starts a new user on a model that can run.
- Retries: "waiting to retry · next try in 12 s" from the core's retry_at, with Stop and Change model on the retry line;
  a stop during retries reads "Stopped while retrying"; error codes behind the raw reply.
- A chat's hidden receipts take no room (the gap above a follow-up message was 54-66 px); costs in compact places by one
  rule ("<$0.001", never "$0.000019"); "<0.1 s", never "0.0 s"; one Total on the slip, as wide as the column.
- The model picker keeps its search field still while you type and shows the current model first, with why it cannot
  run; best-of and worktrees are reachable from the picker and the where menu, not only the palette.
- A right-click menu on conversations and projects; "Open in" (Finder, Terminal, installed editors) for a project, every
  program by absolute path with a PATH of absolute entries (a security review found binary planting in the first draft).
- The live status sits under its reply, above queued messages, and pauses while a question waits for you; the core's
  held messages show as queued; "Changes" without a 0; a short cut-off title shows whole; Undo greys its diffs; the
  working mark at 16 px; Usage and Settings copy true to a new user's state; palette ranks names above hints.

0.1.130 (with tazuna 0.1.229), design review 14's picks (mockups/v12.html, v13.html) and a copy pass:
- The accent Ai, true ai-iro, is the default and what means a state (`--live`) is drawn in; Indigo stays a choice, and an
  accent picked by hand is kept. The UI is set in the system's own face (Geist Mono and Source Serif 4 stay).
- The conversation's numbers are the composer's own strip under the box (context, cost, cache, speed while a reply runs);
  Settings › Appearance moves them above the box, back to the status bar, or off, and the status bar shows them only
  then. The strip's cost opens the conversation's receipt; "→ … a message" under the box is hidden for now.
- The reading column re-centres beside the work panel, gliding with it; Stats as rows on the desk, a setting; plain pills,
  sentence case, shorter mode descriptions and Settings copy; "Allow a shell command?" asks the approval.

0.1.131 (with tazuna 0.1.230), the user's next round on design review 14:
- A reply's steps drawn as code: an edit as a real diff (tinted rows, changed words marked, signs and line numbers in a
  gutter that copies leave out), the same rows as the review pane; a written file as code ("new file" only when it is
  one); a read, a one-file cat/head/tail/sed and grep -n output coloured by the file's language with the line numbers in
  a gutter and wrapped lines indented; "updated successfully" left out under a diff; paths from the project, the file name
  first; a cd into the project not shown. Very long lines stay plain, so a minified file no longer stalls the window.
- Live stats (Settings › Appearance, on by default): while a reply streams, the numbers strip, Stats and the Working
  row count up every frame from the core's live figures and settle to the exact ones at each call's end; a plan run
  says "at API prices, not billed" throughout; after a reply the strip keeps its average writing speed.
- The usage page takes 15 minutes, 1 hour, 3 hours, 24 hours, 7, 30 or 90 days, all time or a custom range, its bars in
  minutes, hours, days, weeks, months or years to fit; it updates while open.
- The conversation's receipt no longer runs a three-digit turn number into its title, says "1 h 39 min" and "$1,234.46",
  and keeps its numbers inside the slip; the work panel's Checks show their whole command.

0.1.132 (with tazuna 0.1.231):
- The work panel resizes: drag its inner edge (260 px up to 45% of the window or what leaves the text 580 px), arrows on
  the edge, double-click or Enter for 300 px; remembered, the reading column centred in the rest while dragging.
- An edit's diff in a reply's steps carries its file's line numbers from the turn's own diff, only where the edit is
  found in exactly one place and nothing later in the turn rewrote it (never a wrong number).
- Provider balances from more APIs (the core's 0.1.231): the status bar and the usage page go by each row's state, plan
  windows as meters; "$0.17 below zero" everywhere; OpenRouter's free requests come back tomorrow; stopped accounts lead.
- No flash when a receipt or the steps fold (Qwen's fix, reviewed); the cache's share to one decimal everywhere.

0.1.133 (with tazuna 0.1.232): usage sources. Settings › Providers gives each provider a Usage line: a Track switch, how
it is read and what it needs (an action: a key permission, Qwen's CLI commands to copy, an allowance to count against, or
the console). The console reader (experimental, off by default, macOS 14+): "Sign in…" opens the provider's own console
in a tazuna window with a store of its own; a learn visit records only field names and shapes so a reader can be written
(phase 2: none yet, so no hidden window runs); only those sites' exact hosts may send one bounded report; popups for
sign-in open in child windows without it; Forget sign-in clears the store and the reading. The status bar and usage page
show tracked providers only. Also: closing a window other than the main one no longer stops every core.

0.1.134 (with tazuna 0.1.232): hardening around the console reader. Every app command answers only the main window on
the app's own origin (checked from the request's Origin; the CSP now lets Tauri's IPC channel carry it). Console windows
and their sign-in popups load only the provider's sites and a list of sign-in hosts (Google, Apple, Microsoft, GitHub's
sign-in pages, Alibaba's for Qwen, Mistral's auth, id.ai for Caffeine); anything else opens in the browser, at most one tab
every 3 s per window, a URL carrying a sign-in code only as its site's root; a page bouncing back three times in 10 s
closes its window.

0.1.135 (with tazuna 0.1.233), the user's findings on usage sources: the usage page's captions wrap, never cut; each
provider's usage line is one short status and one action (no Admin key line, one terms note, Forget whenever a console
sign-in is kept); the console window draws nothing over the page: its state is in the window title and closing it is
done, and it opens on each provider's usage page (Qwen's Token Plan analytics, Mistral's subscription, Caffeine's
inference usage); "No usage data found yet" after a visit without any; every usage action shows that it is waiting and
ignores a second click, ending on the core's exit or after 20 s; the method picker keeps the last click; Qwen's CLI that
does not show the plan offers the console; provider statuses start with a capital.

0.1.136: the model picker's search lists the models that run first, and a provider's models that cannot run come after
them all as a group of their own (Qwen4 Max on a signed-in plan sat under five keyless providers); provider names at the
rows' size; "Models ready" only for a list that loaded while the picker was open; row hints without middle dots ("Add a
key in Settings"). The Changes section's branch wraps instead of being cut. The console reader's learn file keeps every
different answer of one address (Qwen's console sends all its calls to one, and kept only the last: an order list, not
the usage), at most 32 per address, the answers without usage-like fields going first when it is full.

0.1.137 (with tazuna 0.1.234): the context turns the warning colour at 85% of the window; a Compact button beside it
(Claude conversations whose claude offers /compact, not while a reply runs or an earlier message is edited) in the
numbers strip and the status bar; Claude's cache warmth after the cache share ("warm 4m", "warm <1m", "cold") and, when
cold, the box says what the next message re-reads; Settings › Providers › Claude auto-compact (Claude's default, 50, 70,
80 or 90%). Stats tiles step a too-wide figure down to fit; "at API prices, not billed" without a middle dot. Snackbars
can be dragged anywhere and come back there; they wait while the pointer is on them, and their text can be selected.

0.1.138: the work panel's last card, Your messages, grows into the room left below the others (an empty band sat under
a list cut at nine rows); it scrolls inside, and keeps up to nine rows when the cards fill the panel.

0.1.139: one switch for the work panel: the header's panel button counts the files changed beside its icon, and the
"Changes" tab on the sheet's edge, which opened the same panel, is gone.

0.1.140 (with tazuna 0.1.235): compaction for conversations on other providers (Compact at 85%, "Compacting" while it
runs, a "Context compacted" divider, "Compaction failed" when it could not, a Compaction row on the receipt); Settings
"Auto-compact" covers both; the work panel stays open or shut across conversations and restarts (the sheet over a
narrow window shuts for the moment only); no middle dots in any text or tooltip; the numbers strip's corners match the
box's.

0.1.141: the console reader reads a page's visible text, for providers whose usage page draws its numbers instead of
fetching them: Qwen Cloud Token Plan (Monthly Quota: remaining share of the plan's credits, reset time) and Mistral Vibe
(the Subscription page's Vibe & Studio allowance in dollars, its reset). A hidden window opens the provider's usage page
at most every 15 minutes with the window's own sign-in; only the numbers leave the page. Learning a page's text keeps
short usage lines on the usage page alone, every digit masked; Forget sign-in removes them. A signed-out reading says
"sign in again"; nothing is read before a sign-in or after Forget.

0.1.142: a conversation not started yet keeps one draft wherever it is to go: changing Chat to a folder and back keeps
the words in the box (each place had its own, and switching swapped them).

0.1.143: the status bar's usage card no longer lingers: a click on it (which opens the usage page) shuts the card until
the pointer comes back, focus handed back by a closing panel no longer shows it (keyboard focus still does), and it
disappears at once instead of fading out (a fade froze half-way over the sidebar).

0.1.174 (with tazuna 0.1.270), design review 16 (out/review-16/REVIEW.md): a first start without Claude begins on the
best free model that runs and says so under the box ("Claude Code isn't installed, so this starts on DeepSeek V4.1 Flash
(free) · Choose another"; it began on an Opus that could not run); the model picker lists the free models that run first
when nothing is typed, and "free" finds a model priced at nothing; Set up sees saved keys at the first start (its ask went
out before the core ran) and calls a local server running, not keyed; a saved key says so in a sentence with "Choose a
model". A call the provider holds with no output says "waiting for Mortera · no output yet" in the warning colour with
Stop and Change model, and the box's strip no longer counts the same seconds a second time. A stopped reply has Retry
and Change model. Undo has Redo, on the card and in a snackbar, until the next message; a check of a turn since undone
says so in the work panel. Caches and build output (`__pycache__`, `*.pyc`, `node_modules`, `dist/`…) come last in a
turn's card (folded into one row), the review and the panel, and @ completion leaves them out. A failed step a later run
of it passed is "retried", not "1 failed" in red. An answer that only thought reads "Thought 6 s" and opens to the thought
in one click. The header's title is the whole first sentence (cut at 60 characters, its rest after the dash began
mid-phrase). Esc leaves "edit from here". The approval card drops a `cd <project> &&`. A receipt wraps by whole parts on a
narrow column (the side chat's broke inside "3.4k in"); a first call has no "(0% cached)". tazuna's note after an undo
reads "Told the model you undid its last turn (1 file back)". Rows with the same title in the sidebar say their model or
length; the row buttons carry labels for screen readers; the focus comes back to the box after a model is picked and
after Set up closes. Then the items the review left for the user's call, at their go-ahead: the mark's vertical crosses
the horizontals as in 手 (taken back in 0.1.175); the work panel leads with Changes and Checks; your message
has an accent edge; a dialog frosts the window behind it in paper; Settings' fields are white; Find in a conversation
(⌘F, Edit › Find…: matches marked, Enter for the next); a hex colour in inline code shows its swatch; a project's start
page offers Run the tests, Explain this project, Review my changes; About links the release notes; the work panel says
"sent all at once" and "too short to measure speed". In the model picker a route's levels sold as models read "Opus 5.5
Low … Max Fast" in that order (ten rows read "Opus 5.5"), a provider named in the search comes first ("devin" listed
OmniRoute's Devin CLI rows and the 300 shown ended before Devin's own), and SWE and MiMo are spelt so. The Windows and
Linux icon fills its canvas (app-icon-full.svg; it was the macOS one, on Apple's grid with a margin and a shadow, and
looked small on a Windows taskbar); scripts/icons.sh makes the icons from both sources.

0.1.175: the mark is the Stroke Order one again (0.1.174 crossed its strokes, which the user did not want): in the
sidebar, the subagent avatars and the macOS icon. The Windows and Linux icon keeps 0.1.174's fix, filling its canvas, now
with the original glyph.

0.2.0 (with tazuna 0.2.0), reviews 18 and 19 (out/review-18, out/review-19/before-after.html). What changes for you: a
saved conversation's row button always removes it (a trash icon; it closed the conversation instead whenever more than
one was open, and a blank "New conversation" took its place while the row stayed: "deleting a chat opens New
conversation and the old one still exists"). Remove has Undo in its snackbar, and a folded Removed group under the
projects puts one back (its button) or puts it back and opens it (a click). Close is in the row's menu; closing one that
is working or asking asks first ("Stop its reply and close?"), and closing the one on screen shows the one used before it.
Retry after a reply stopped part-way asks again (it did nothing). Also: Find matches across bold text and links, a Turkish
İ no longer blanks the window, Esc gives the focus back to the box; Stop stays beside Send while a draft is typed; the
turn's steps, card and work panel count the same files, generated files folded in all three; an undone turn's counts are
struck through and lose their colours; Ask mode says "asks before commands, edits, web"; a free model's cost says "free on
Mortera", not "paid to Mortera"; the per-call cache metric is "Cached, last call" with its median (it repeated the overall
share); a project's start page no longer shows the whole machine's day; a model search with a model that runs folds the
ones that can't into "8 more that can't run yet · Show"; Settings says "Key from the environment only, not saved" (the
terminal's words were "in this terminal only") with Save it; Reduce Motion covers Jump to latest and Review's file list;
Esc in Review gives the focus back to the box; Stop has a name for screen readers. review/audit.cjs reads color(srgb …).

0.17.0, design review 55 ([before and now, line by line](UI-UX-ROADMAP.md#review-55-beside-seven-harnesses-2026-12-24-to-12-25)); it changes these of the notes on this page:
the grounds of the dark theme (0.1.97's lifted sheet is ink now); the start page's pill for where it runs (0.1.68) is a word of one sentence; the numbers on how your runs went (0.1.18,
0.1.25, 0.1.68) are off the usage page; Review (0.1.7) also commits, pushes and opens the pull request; the terminal (0.1.144) stands under the conversation, its tab in the work panel a
choice; the shortcut from anywhere (0.1.15) is pressed in Settings, not typed; ⌘W closes what is on top before the window, and closing asks while something runs; ⌘B hides the sidebar.

0.3.6 (with tazuna 0.3.5). Review's scopes are one switch of three (Uncommitted, Branch, Turn) with the turn picked in a
menu beside it (ReviewView.tsx `TurnMenu`: newest first, the latest marked, the one in view ticked): a segment per turn ran
off the header past the thirteenth with no way to reach the rest. Turn goes back to the turn last in view.

0.3.2 (with tazuna 0.3.2). A live thought's chevron points down while its latest lines show under it (Step.tsx `tail`,
`aria-expanded`); a click hides them (`hush`). The tail box is five lines (`5lh`) and its fade's clear part covers the line
the top edge cuts. The core splits a reply that closes `</think>` it never opened (session.rs `orphan_think`).

0.3.1 (with tazuna 0.3.1), design review 20. A thought still coming shows its latest lines under its row (the core
fills the own loop's thinking block as its deltas come, session.rs) and folds when it ends; the fold no longer says
"thought it through" over a live thought. Each conversation keeps its own model list (App.tsx `modelsBy`): showing an open
one emptied it, which dropped the free chip and the provider's meter and sent the side chat's fork without a route, so it
ran on claude and failed. A call with no first token after 30 s reads "waiting for <provider>, no output for <time>" with
Stop and Change model on every route (Transcript.tsx), not only where the core says the provider is still processing.
Snackbars sit 12 px over the visible message box, as a torn slip (Toaster.tsx). The header's title keeps its width and the
rest after it gives way; the user message keeps the edit button's slot while its reply runs; a step's verb never wraps;
inline code clones its padding over a line break; Review folds generated files; a solo thought opens to its words. Setup
leads with Add a provider when nothing runs; Providers opens unfolded with no key saved, its tuning under Advanced; the
"…, so this starts on X" line stops after a message on X; About opens on a colophon. No middle dot in the window's own
text: words, a comma or the `Sep` rule, and the model picker reads the core's with `unDot`.

0.3.0 (with tazuna 0.3.0). What changes for you: `@` in the message box lists the project's earlier conversations
under its files; picking one puts a "Continues from “…”" chip over the message, and the core sends a summary of that
conversation in front of the message, once (core src/recap.rs: built from its recording, no model call, about 4,000
tokens at most). A card under the message says how much went, and "Show what was sent" opens it whole. A saved row's
right-click menu has "Continue in a new conversation": a new one in its folder with the chip set. The chip is a field
of the send's draft (`draft.earlier`), so a refused send gives it back with the words; a message with one goes to the
agent, never the router, and is not held behind a reply. Seen on the real core in a throwaway home on a free Mortera model
($0): asked for a word told in an earlier conversation, the model said UNKNOWN without the pick and the word with it.

0.2.1: **Add model server…** in the model picker saves an OpenAI-compatible server on this device or a reachable
machine. Saving doesn't switch models; select a saved model to use it. Models can advertise effort levels individually;
**Default** leaves the effort to the server and **Off** is explicit where supported. See [Providers](GUIDE.md#providers)
for discovery, refresh and manual setup.

0.1.173: installing an update no longer stops a running reply: the update downloads, says "Update ready: tazuna
restarts once the work here is done" while any reply runs (or, since 0.17, a commit or a push), then installs and restarts. Since 0.17 it asks first where a command in a terminal would end with it. From this version's next update on.

0.1.172 (with tazuna 0.1.269): a model's longer notes between its steps fold into the steps once the reply has an
answer of its own after them; with only a short last line ("Done.") they stay the answer. A side chat of a home
conversation in auto or full runs its commands without asking (but a destructive one or an edit).

0.1.171 (with tazuna 0.1.268): a side chat opened from a conversation in auto or full runs its commands without asking,
except a destructive one (edits stay refused); a model's inline <think> text shows as thinking.

0.1.170 (with tazuna 0.1.267): a paid model in a conversation stops at the Settings cap per 24 hours (none when it is
off), no longer at $1 a message under a higher cap.

0.1.169: the model picker says what the chosen effort costs and buys, where it was measured: Low "Much faster, less
thorough", Max "Slowest and dearest, rarely better", no thinking "No thinking: coding runs often go wrong".

0.1.168 (with tazuna 0.1.266): Settings › Providers has "Send earlier reasoning back as text" (on by default): on other
providers' models the own loop checks once whether earlier reasoning reaches the model and, where the provider does not
already take it back as DeepSeek's API and Mistral do, sends it back as text. On Caffeine's router that ran about 60%
faster at a third less cost, scoring a little lower; switch it off for the most thorough runs.

0.1.167 (with tazuna 0.1.262): an image pasted or dragged into a conversation on another provider's model (the own loop)
reaches the model in its API's shape; before, only its path did. A model that refuses images gets the words alone and
the conversation says it answers blind. Also in it from tazuna 0.1.256-0.1.261: gentler waits on rate limits, Devin's
free-model limits waited out, opt-in subagents.

0.1.164 (with tazuna 0.1.255): 0.1.163 never published (GitHub's macOS build got no machine). A full Devin week says
its runs go on only while prepaid extra usage is left.

0.1.163 (with tazuna 0.1.254):
- Devin's plan usage shows like the other plans' (status bar, its card, the usage page): the week's quota and its reset,
  and the extra usage balance. A full week says Devin bills extra usage, not that its runs stop.

0.1.162:
- The model picker no longer shrinks to a strip without rows when a long draft leaves no room above or below the message
  box: it then opens from its button, over the box's text, at full height.

0.1.161 (with tazuna 0.1.253):
- Devin's models show their catalog's prices per million tokens, "free until …" while a promotion runs, and "plan" only
  where no price is listed; the receipt shows a free model as $0.

0.1.160 (with tazuna 0.1.252):
- Devin signs in with the official Devin CLI (its stored key, read each time; `devin auth login` if there is none); the
  Windsurf browser sign-in is a separate row for Windsurf (Enterprise) accounts.
- Calls on a Mistral Vibe key are billed to the Vibe allowance again (since 2026-12-01 Mistral billed third-party calls to
  the free API allowance); Mistral Vibe's sign-in row says so.

0.1.159 (with tazuna 0.1.250):
- Models on Mistral keep thinking through a long run (their reasoning goes back with the history); GLM-5.3 Flash scored a
  judge point higher with a third fewer calls.

0.1.158 (with tazuna 0.1.249):
- A session Claude keeps in a worktree says so ("Worktree only" by the folder) and its menu has Leave isolation; the
  agent offers that instead of sending you to another session.
- Add folder… in the header's folder menu: a conversation can work in more folders (another repository), listed there
  with an × each; Claude gets them with --add-dir, tazuna's sandbox and the own loop treat them as part of the project.

0.1.157 (with tazuna 0.1.248):
- Devin in Settings › Providers: an opt-in sign-in behind its warning (it signs in as the Devin CLI; Cognition may
  suspend the account and its terms forbid using Devin to build competing products); its models in the picker.

0.1.156 (with tazuna 0.1.247):
- A compaction shows while it runs ("compacting the conversation" with its time, "Compacting…" in the composer strip),
  also when Claude compacts by itself; a conversation that once compacted mid-reply no longer hides later replies'
  working row. The receipt says what the cost went into ("Compacting the conversation").

0.1.155 (with tazuna 0.1.246):
- A reply a provider replays after writing it (Mortera's Claude) shows no time to first token or speed in its receipt;
  Stats says "arrived at once" with the overall rate.

0.1.154 (with tazuna 0.1.245):
- The note under Out goes by the reply's biggest call: a provider that sends a whole reply in one burst (Mortera's
  Claude: 4-6 s of nothing, then 400-800 tokens in 0.2 s) reads "arrived at once" with the rate over the whole time,
  the wait included ("54 t/s overall"), not "too short to time" because of a tiny hand-off call.

0.1.153 (with tazuna 0.1.245):
- A reply too short to time says so in Stats under Out ("too short to time", or "arrived at once" when it came in one
  piece) instead of leaving the writing speed blank.

0.1.152 (with tazuna 0.1.245):
- The model picker lists Claude's models under every provider that offers them (Mortera, OpenRouter, SubRouter and
  more); they run on that provider's key and price, apart from the subscription's rows.

0.1.151 (with tazuna 0.1.244), the subagent view (v15):
- A pill over the message box counts the subagents since your last message (running, newest step, done, failed); its
  popover lists them with Stop on the running ones.
- A Subagents tab beside Work and Terminal keeps every subagent of the conversation; a detail shows the prompt, its
  steps live, tokens and an estimated cost, Stop, and the full transcript.
- A reply's subagents show as rows with Watch under it.

0.1.150 (with tazuna 0.1.243):
- A chat that closes its reply with a hand-off now goes to the agent; a reply in several parts keeps its paragraphs.

0.1.149 (with tazuna 0.1.242):
- Asked what model it is, a chat on another provider says which model tazuna sent it to and that it cannot verify that.

0.1.148 (with tazuna 0.1.241):
- A chat on another provider's model names that model when asked, instead of guessing another vendor.

0.1.147 (with tazuna 0.1.240):
- The time to first token chart stays inside its card (a retried call's time came out negative).

0.1.146 (with tazuna 0.1.239):
- GPT on Mortera shows its answer as it comes, with speed and cache; a chat that says it has no live data hands the
  question to the agent.

0.1.145 (with tazuna 0.1.238):
- Switching the mode after a reply no longer leaves the conversation busy (the next message was queued behind nothing,
  with Stop on screen, until the next reply).
- The branch chip refreshes after quick commands in the terminal too (#67), and the first view without claude installed
  comes about 8 ms sooner (#68).

0.1.144 (with tazuna 0.1.237), design review 14's build (phases 1 and 2 of `mockups/v14.html`; the browser comes after):
- The header says where a project conversation works: its folder and branch (read from the repository, again after each
  reply, when the window comes back and when a command in its terminal ends), one menu with Open terminal here, the file
  manager, Copy path and the other apps (the header's "Open in" folded into it). A project row's tooltip is its path from ~.
- The work panel has tabs, Work and Terminal: a real terminal (xterm.js on a PTY, the login shell in the conversation's
  folder; PowerShell on Windows where installed), sessions per folder with + and × (the arrows and Delete on the keyboard;
  one running a command asks before it closes, every one on Windows), Stop while something runs (as a typed Ctrl-C: what was typed ahead is
  dropped; ssh and editors get Ctrl-C as input), a dot on the tab while it does out of sight. Its code loads when the tab
  first opens, and a shell starts only when asked for (the tab or Open terminal here pressed, +), never on a launch or a
  switch of conversation. Output waits for the window past a megabyte not drawn, so a flood never freezes it, and input
  never blocks it (past its queue it is refused and said). Keys are the shell's (F6 leaves the terminal; ⌘ shortcuts pass
  it on a Mac; ⌘W there closes the session, and in a console reader's window that window). A session lives on across
  conversations (another folder's empty terminal counts those open elsewhere), and a folder that vanished ends nothing; it
  ends when closed, with a reload of the page and with the app.
- An open work panel stays open over the conversation when the window narrows; the usage page with nothing to read says
  that no readable provider balance is set up.
- Footprint (macOS arm64, against the tree before it): app binary 6.77 MB to 6.99 MB; JS at launch 627 kB to 634 kB (202
  to 204 kB gzipped), the terminal's 338 kB loaded with its tab; idle memory (the app and WebKit's processes) 268 MB to
  272 MB over four runs each, near the noise; a terminal open about +14 MB in the window, its shell 7 MB of its own.

## Decided (2026-11-15)
- macOS, Windows and Linux together, as for the CLI (Linux renders through WebKitGTK: test it from week one).
- Tauri with a React frontend in this repo (`desktop/`); the Rust side links tazuna's core.
- Design: five directions as mockups in `desktop/mockups/` (index.html; `python3 build.py` rebuilds them). We each pick,
  then the first direction goes into DESIGN.md.
- User customization from the start (see below).
- No code signing for now (2026-11-16): the app is for the user's own use; Apple's Developer Program ($99 a year) and a
  Windows certificate (or SignPath's free open-source signing) wait until others use it. Updates are signed anyway, with
  the updater's own free key (0.1.20).

## What it is for

One app for both kinds of asks: work in a project (the coding agent) and everyday questions (a plain chat), picked by
itself, with the CLI's strengths kept: cheap, fast, small, cost visible. The CLI stays; both share one core and one
data folder, so a session started in one opens in the other.

Principles, from tazuna's two goals (ROADMAP.md):
- Small footprint is a feature. Installed today: Claude 865 MB, DeepSeek Harness 1.0 GB, T3 Code 319 MB (all
  Electron), Zed 177 MB (native), MonoCode 41 MB and Hermes 12 MB (Tauri). The Electron apps also draw the most memory
  complaints (Claude ~1.2 GB idle, Codex's server ~4.4 GB, T3 out of memory on long threads).
- Cost is shown, never hidden: dollars per message and per thread, plan headroom next to API spend. Cursor removed
  per-request cost and users noticed; nobody shows it live.
- tazuna decides what it can (chat or agent, later model and effort) and says what it decided, with one key to
  override. Every other app makes the user pick Chat, Cowork, Code or Work by hand.
- Calm and keyboard-first: a document-style transcript, few panes by default, a command palette.
- Local and private: no telemetry by default, keys in the keychain, the data policy (`/data`) shown.

## Architecture

- Tauri 2: Rust backend that links tazuna's core (live.rs drives the official `claude` CLI, engine.rs is the own
  loop, route.rs, models.rs, the session recordings), web frontend for the window. Target: under 40 MB installed,
  under 150 MB in use beside the `claude` CLI.
- The frontend renders the same event stream the terminal UI renders (session.rs), over Tauri events: one source of
  truth, and the CLI and the app cannot drift apart.
- Risk to test first: WebKit differs per OS (OpenCode left Tauri for Electron over slow, inconsistent WebKit rendering
  and a Windows sidecar that failed to start). Keep the frontend light, virtualize long transcripts, try macOS WebKit
  and Windows WebView2 in week one.
- A window nobody sees sleeps, and that is kept: from macOS 14 on, WebKit stops a page some seconds after its window is hidden, put into the Dock or covered, its timers too. It then costs no
  processor time; "throttle" in tauri.conf.json keeps the timers at one every two seconds for 0.03 to 0.07% of a core, and would take the usage readings every 15 minutes unseen. Only what the
  shell sends wakes the page, for a moment. So what must happen while nobody looks hangs on an event, never on a timer: a waiting message goes as the reply ends, and "Close when it is done"
  closes (tried in the app's own shell with the window hidden, 2026-12-25). The hidden windows that read a provider's page have "throttle": a reading waits 30 s for the page's numbers.
- What is over stays the same object. The core sends a view from the first part that changed, the window keeps the parts before it as they are, and what it works out of a part or a finished reply is
  kept with that object (`once` in lib/once.ts; `messages` in lib/fromView.ts goes on from the last finished reply, once everything before it is found to be the same). A running reply then costs
  what is new, not the whole conversation again. What runs on every view and walks all of it should keep its result the same way.
- Most of the window's memory on a Mac is pictures: what the engine gives a layer of its own costs its pixels times four, often twice (one as large as the window: 21 MB at 1440 by 900 on a Retina
  display). A fixed, animated or blurred element gets one, and then so does all that is drawn over it. `footprint PID` of the page's process counts them as "graphics"; Playwright's WebKit draws no
  layers, so look in the app or in a bare WKWebView. Three things keep them few (styles.css says how):
  - An area that scrolls and may get past 2,048 px has the class `tz-tiles`. Without it the engine keeps a picture of it for good each time it gets longer than that or shorter again: a fold opened
    and shut, a reply that ends, a search in the model picker.
  - An answer's code or table that is wider than the answer (`data-wide`, lib/wide.ts) is drawn in tiles too. Without that a picture of all of it is kept while the conversation is open, seen or
    not, and one more for good once it is longer than 2,048 px.
  - Nothing large is drawn over an area that scrolls. The sheet's shadow reaches 50 px into the sidebar: drawn over its list, it made pictures of their own of the sheet and of every level over it
    as soon as the list scrolled (the start page: 113 MB instead of 76). The sidebar's ground lies under that shadow and its rows over it.
  `review/tiles.cjs` looks at every area that scrolls, in every frame of all the window's checks but motion's, and fails the run where one gets past that length with neither.
- Dependency to confirm before building on it: how Anthropic counts headless `claude -p` use on a subscription
  (reports from June to October 2026 disagree on separate credits for it).

## Versions

Semantic versions, as for the CLI (its own number, in desktop/src-tauri/Cargo.toml and tauri.conf.json): each release
bumps the patch (0.1.1, 0.1.2, ...), a stage below starts the next minor, and 1.0.0 is the first public release. The CLI
keeps its own numbers; the app says which tazuna it needs.

Work order from 0.1.33 (2026-11-17, ranked by worth for daily use and the goals against effort): the per-turn call view
(done), the accessibility pass (done), MCP servers and hooks in Settings (done), best-of-N across models (done), first run with "choose later" (done),
the router learning from real use (held back: too few runs on cheap models yet), the approval reviewer (done), plugin sharing and a gallery (done), SSH and remote sessions, the
mobile companion and team settings. Code signing stays off by choice.

### 0.1: the MVP (usable every day by one person)
- Window: sidebar with Chats and Projects, the transcript, the composer. Simple by default.
- New chat = plain chat; Open folder = a project with the agent; inside a project, general questions go to chat by
  themselves (0.1.127's router), marked, with one key to send to the agent instead.
- Both engines: the Claude path and the own loop; model and effort picker grouped by provider, searchable.
- Transcript: streaming markdown and code, tool calls collapsed to one line each, expandable.
- Cost: per message, per thread, Claude plan usage (5-hour and weekly), SubRouter balance; context use as a ring.
- Permission mode always visible under the composer (auto, ask, edits, review, plan, full) with its shortcut; approvals inline.
- Changes: a read-only diff of each turn, and undo of the last turn (tazuna's rewind).
- Sessions shared with the CLI (open either way); settings for providers and keys (`/login`) and the data policy.
- Light and dark from one set of design tokens; Cmd-K palette; Cmd-/ shortcut sheet.
- Out: worktrees, parallel agents, PR panels, plugins, mobile.

### 0.2: better than the CLI for daily work
- Diff review: per turn, branch against base, uncommitted; stage or revert by hunk; line comments batched and sent to
  the agent with one key (Claude, Codex, T3).
- Checkpoints as hidden git refs and "edit from here" (rewind files, conversation, or both; T3).
- Background threads: send to background and open a fresh one in one key; steer or queue mid-turn, the queue kept
  across restarts; pending approvals as sidebar badges (T3).
- Side chat: reads the thread, writes nothing back (Claude, T3).
- Usage page: cost per model and day, cache savings, plan headroom and API spend; the real-use score
  (bench/realuse.py: stops, rewinds, corrections, discarded changes) per version and model.
- Global quick-entry hotkey for a chat from anywhere (Hermes); draft recovery and a prompt timeline (Hermes).

### 0.3 to 1.0.0: public release
- Worktree per thread with a setup script, gitignored files copied in, a port range each; archived when the PR
  merges (Conductor, Claude).
- PR panel through `gh`: checks, review comments, fix a failing check.
- Routing that explains itself: "DeepSeek high, est. $0.004" or "Opus, plan headroom 62%"; plan first, a cheap API
  model when the plan runs low; a warning and a cap before any paid call.
- Signed builds for macOS, Windows and Linux, auto-update; first run lets you "choose later" (Hermes). Auto-update done in
  0.1.20, the first run in 0.1.37; code signing off by choice.
- Accessibility pass, reduced motion honoured. Done in 0.1.34.

### 1.1
- Best-of-N across models in worktrees, each lane with its cost and checks: price to performance visible on the spot
  (Cursor's idea, with the number Cursor hides). Done in 0.1.36.
- An approval reviewer inside a fixed sandbox (Codex Auto-review, Claude Auto). Done in 0.1.38.
- Trajectory view per turn: each call, its tokens, time and cost (DeepSeek Harness). Done in 0.1.33.
- MCP and hooks in settings; hooks that run shell commands at no token cost (Kiro): done in 0.1.35. SSH and remote
  sessions.

### 1.2
- The router learns from real use: model and effort per kind of ask, from what was kept, reverted or corrected
  (ROADMAP "where tazuna can lead" 1).
- Mobile companion for watching and approving; shared team settings; plugins.

## Design

### Direction (proposal: A, with B's density in the code view and C's mono touches)
- A, warm paper: cream canvas (~#f6f4ef), warm ink (~#23221e), warm near-black for dark (~#171613), one accent:
  ai-iro (藍色; tazuna means reins; an indigo until design review 14). Hairline borders instead of shadows, medium density, a serif for chat prose.
  Family: Cursor's and Anthropic's styles on Refero.
- B, midnight instrument: Linear and Raycast; dense and polished, but the most cloned look in developer tools.
- C, quiet terminal: mono-led, monochrome with one status colour, carries the TUI over; tiring for long chats.

### Layout (0.1)

```
┌───────────────┬──────────────────────────────────────────────┬──────────┐
│ ⌕ search      │  project: api-gateway · Opus 5.5 high        │ context  │
│ + New chat    │──────────────────────────────────────────────│ ◔ 34%    │
│ Chats         │  you  why does the retry test fail?          │ plan 5h  │
│  · cat names  │  tazuna  The retry delay doubles … (prose)   │ ▮▮▮▯ 62% │
│ Projects      │   ▸ read src/retry.ts  ▸ ran 2 tests  ✓      │ thread   │
│  ▾ api-gateway│   diff  +12 −3  src/retry.ts      [view]     │ $0.042   │
│    · retry    │                                              │          │
│    · ci speed │  ┌──────────────────────────────────────────┐│          │
│               │  │ ask anything…                             ││          │
│               │  │ auto · Opus 5.5 high · $0.004 last  ⌘K    ││          │
│               │  └──────────────────────────────────────────┘│          │
└───────────────┴──────────────────────────────────────────────┴──────────┘
```

### Stack for the look
- shadcn/ui (Radix) with Tailwind v4, tokens generated from DESIGN.md; ReUI for grids, trees and filters (run
  history); EvilCharts or plain shadcn charts for cost and usage (check its licence first).
- Bencho and React Bits micro as references only: context meter, thinking indicator, hold-to-confirm, status mark,
  rebuilt in our own tokens. Transitions.dev for timing of panels, tabs and toasts.
- One icon set: Phosphor (light/regular) or Lucide at 1.5 stroke, 16 px. Vitrum only for the app icon.
- Fonts: the system's own face for the UI (Geist until design review 14, and again on Windows since 2026-12-21); bundled,
  Geist for Windows' UI, Geist Mono for code and tool calls and Source Serif 4 for chat prose.
- Motion: CSS transitions of 120-200 ms ease-out; Motion only for layout changes; no WebGL, particles or animated
  backgrounds (battery and frames in WebKit); streaming tokens are not animated.

### Keeping it consistent while agents write the UI
- One DESIGN.md in Google's format, linted (`npx @google/design.md lint`), seeded from a Refero or awesome-design-md
  system and rewritten so it is ours; the Tailwind theme generated from it; a short list of the components we own.
- Impeccable: `init` writes PRODUCT.md; `npx impeccable detect` in CI (no model, no key); `critique` and `polish` for
  review passes. Not stacked with other design skills (conflicting rules).
- Screenshots of the key screens in both themes on each UI change.

### What makes an app look AI-built (avoid)
Inter everywhere; purple-blue gradients, glass and glow; cards in cards; an icon tile over every heading; stock shadcn
zinc with rounded-xl and default Lucide; many accents or status colours as decoration; sparkle icons for "AI";
shimmer on everything; two-sided chat bubbles; web habits in a desktop app (selectable chrome, pointer cursors
everywhere, no keyboard flow); dark mode as an afterthought; numbers that are not real.

## Customization: users shape their own window

DeepSeek Harness's creator mode (studied 2026-11-16: memory and the research behind it) builds the whole app from
plugins and lets its agent write more, in-process and unsandboxed, in ~60 spots that can also replace built-in parts.
tazuna takes the reach and keeps a safe default:

- **Spots everywhere** (desktop/src/lib/slots.tsx, docs/PLUGINS.md): rail, header.actions, composer.dock,
  composer.pills, sidebar.top, sidebar.footer, message.user, message.text, message.after, tool.view, overlay.
  tazuna's own parts register there the same way (src/builtins.tsx), so a plugin can add, replace by id, or hide, and a
  part that works well can move into the app as it is.
- **Two kinds**, one folder each in ~/.config/tazuna/desktop/plugins/<id>/: a **panel** (index.html) is sandboxed and
  read-only (no permission needed); a **plugin** (plugin.js) runs in the window with its reach (spots, styling, Cmd-K
  actions, sending messages) and runs only once the user enables that exact code (Settings; a change outside creator
  mode asks again). Safe mode starts without plugins. Behaviour beyond the window (tools, commands) goes through what
  tazuna already has (MCP servers, skills, commands), not a plugin system in the core.
- **Creator mode** (`/create ...`, Cmd-K): a conversation in a new folder with the specification and a live map of the
  window; writes inside that folder need no question (the core decides on the real, resolved path); when the turn ends
  tazuna checks what was written without running it in the window (a plugin runs once in a sandboxed frame against a
  stand-in that records what it would register) and sends a failure or "shows nowhere" back into the conversation (two
  rounds), where DeepSeek's creator reports done for plugins that never loaded. A plugin that passes waits for the user:
  what it would do, its code, and Enable; nothing agent-written runs in the window before that (security review).
- Sharing and a gallery: done in 0.1.39. Next: more spots as needs show (settings sections, the sidebar's lists).
  (Behaviour plugins came in 0.1.28: /create.)

## Open questions
1. Which design direction first (mockups A-E)?
2. Accent colour, name and icon once the direction is chosen.
