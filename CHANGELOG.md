# Changelog

Every change that can affect the agent is measured before it stays. Each entry lists what moved and by how much. Versions
that change no measurable metric (CPU, memory, binary size, tokens, cost, quality) get no metric table.

**Tiers**
- **Tier 0** (every change, free): tests, `bench/tier0.sh` (binary size, replay render time, input tokens per turn, and since
  0.0.15 startup time, UI CPU and memory while animating, tool server memory).
- **Tier 1** (changes to prompt, tools, routing or stop logic): 6 real-work Go tasks × 2 runs vs a same-day baseline. Judge
  score, hidden tests, cost, turns, time, cache hit rate.
- **Tier 2** (releases): Tier 1 plus the cross-harness table in the README.

**Noise thresholds**: judge ±0.75, cost ±15% (mean), turns ±20% at 12 runs per arm. Smaller differences are reported as
"within noise". (The judge threshold was ±0.5 until 0.0.3, whose two arms behaved identically and still scored 0.67 apart.)

Also recorded per measurement: the `claude` CLI version. Claude Code updates itself, and its built-in prompt changes token
counts (2.1.289 → 2.1.291 added ~104 input tokens per turn).

## 0.42.1 (2027-01-02): a chat from your phone or another computer keeps its tools

- **A chat begun on your phone or another computer has its tools when you open it on this one.** The desktop app opens everything outside a project as a plain chat, which has no tools. Such a chat had been an agent's, and here it suddenly said that it can no longer run commands or has no browser, also with full access. It goes on with the agent now, the browser included, in the mode you left it in. Its side chats do too, and chats that were already opened the wrong way are right again. A new chat is a plain one, as before.
- **A plain chat that says it has no browser or cannot run commands hands your message to the agent.** It should do so by itself, and now and then it answered instead. Tried on 1,926 recorded chat answers and 1,825 of the benchmark: 28 more are handed over, all of them asked for something on the computer or the web, and none of the 1,198 ordinary benchmark answers is.
- **On your phone or another computer the agent says where the browser is.** It has none there, since no window could show the page. Asked for it, it now tells you to open the chat in the desktop app on the computer it runs on, where it told you to set up another browser before.

About 70 tokens more a request, cached, in chats begun on the phone or another computer. Everything else is sent as before.

## 0.42.0 (2027-01-02): all conversations in a window of their own

In the desktop app:

- **"All conversations" (`⌘B`) opens a window in the middle, as Settings does.** It opened a wide list in the slim sidebar, which cut the titles short and could only be shut with the button that had opened it. Now Esc, a click beside it, × or choosing a conversation shuts it. At the left are the places (all, your chats, each folder and its projects, what you removed), at the right what is in the one you picked, a line each with its whole title. Type at once to find one by its name, its folder or its ID; Enter opens the first. Everything the list could do is there: rename, pin, move (or drag onto a folder), remove, its menu. The slim sidebar stays slim.
- **Browser and Subagents have their icons again in a narrow work panel.** Dragged under 300 px wide, the panel showed only "Work": the other tabs were there to click, but nothing was drawn.
- **"Removed" no longer shows this computer's conversations while another computer's list is open.**
- **A shortcut pressed right after a window shut works.** For about 0.1 s after Settings, the search or this window had gone, `⌘B` and the keys for the next conversation, the work panel, the terminal and the review did nothing.

No measurable metric changes: the program is the same, and with 4,000 conversations the window opens in about 0.1 s.

## 0.41.0 (2027-01-02): one calm window, and tazuna inside your editor

In the desktop app:

- **The whole window is one ground now, with a still picture in dots behind it.** The sidebar, the conversation and what stands at the right were columns and sheets with edges of their own; now only what you press, type into or read as a piece has a shape. The look of before is one click away: Settings, Appearance, Background, "Sheet".
- **The background is yours:** dots, a picture of your own (drawn in dots or as it is, in three strengths), or plain. Your picture stays on this computer.
- **The sidebar is slim.** Icons at rest, their words when you point at them, a dot for each conversation that works or waits for you. "All conversations" (`⌘B`) opens the whole list under Search, and nothing beside it moves. Prefer the column that always shows? Settings, Appearance, Sidebar, "Full".
- **Work, Subagents, the browser, a side chat and the terminal are cards** that are as large as what is in them, and the conversation moves only as far as it has to. The terminal is as wide as the message box; a button makes it as wide as the window.
- **Stats say all they said, without the boxes around them**, with the cache's warmth and Compact in the same place. While Work is open beside the conversation, the message box leaves those figures to it.
- **A side chat can be put aside.** The work panel's button used to vanish while one was open. Now it puts the side chat away and keeps it, draft included, until you bring it back; × ends it.
- **An automation offers "Only if a small model says yes" only once you picked such a model.** It was there before and led nowhere.
- **A page of another computer that is refused at once says so**, and is not empty.
- **The agent's click on a page counts from when the page has it.** On a busy computer the next step could look too early.

In both apps:

- **`tazuna acp`: tazuna as the agent in an editor that speaks the Agent Client Protocol** (Zed, JetBrains, Neovim). Give the editor the command `tazuna` with the argument `acp`. Replies, steps, the plan and questions for your permission show there; your repositories' trust and your data settings hold as ever.
- **A refused commit to a new branch puts the folder back on its old one**, also when another git command is running at that moment.
- **A phone you remove is told why**, also when it is sending something just then.

Measured (2027-01-02) on a Mac, optimized builds, two rounds in turn:

| | 0.40.2 | 0.41.0 |
|---|---|---|
| size of the program | 13.58 MB | 13.66 MB |
| start | 7.8 and 7.9 ms | 8.1 and 7.7 ms |
| processor while it draws a reply | 1.5 and 1.2% of a core | 1.6 and 1.3% |

The desktop's window at rest, in the look of before and in the new one (test builds, two starts each): 174 and 178 MB against 177 and 187 MB.

## 0.40.3 (2027-01-02): a chat from another computer goes on, and a running step keeps its time

- **A chat you start on another computer no longer hangs on the browser.** Its agent was offered the browser, but no window there could show the page, so the reply waited forever. It uses fetch and search now.
- **A running step keeps its time when you leave a chat and come back.** It started again at 1 s. From a minute up it now reads "40 min 2 s".

## 0.40.2 (2027-01-01): what you send does not wait for the model lists

In the desktop app:

- **A message or `/image` sent just after a chat opens is there at once.** tazuna reads every provider's list for the model picker, some 10 MB, and did so in the same queue as your messages, again with each list that came in. What you sent meanwhile waited for all of it. Nothing waits for the lists now.
- **A model you turn off under Models by job stays off on the page too.** Right after a chat opened, an older answer could come in last and show it as on again. It was saved as off all along.
- **A chat that only has pictures so far still moves off a Claude you are not signed in to.** tazuna finds out a moment after a chat opens and moves the chat to a model that runs, unless something was sent. `/image` counted as that, and the chat stayed on Claude.
- **On a Mac, a page the agent opens in the Browser tab no longer dies now and then.** With several pages opened one after another, macOS's web engine could end the new page's process while it cleared the old one away. Every step then came back as "gone" until yet another page was opened. 8 of 90 test windows before, 0 of 90 now.

In both apps:

- **Your settings for `/build`'s subagents and for who listens to recordings are saved whole.** They were emptied and then written; another chat that read them in that instant found none, and what it saved itself next was all that was left.
- **`tazuna upgrade` leaves a tazuna from Homebrew or WinGet alone** and names the command that updates it; `--force` replaces it all the same.

Measured (2027-01-01) on a Mac, optimized builds, 5,814 models in the list, a message sent right behind three readings of it, median of 7:

| | 0.40.1 | 0.40.2 |
|---|---|---|
| until the message stands in the chat | 425 ms | 27 ms |
| the picker's own list | 147 ms | 146 ms |
| memory of a chat at rest (3 starts) | 41 to 43 MB | 41 to 42 MB |

## 0.40.1 (2027-01-01): the Browser tab shows what the agent does

What changes for you, in the desktop app:

- **You see what the agent does on a page while it does it.** The steps said "Clicked" and "Took a picture", and the page in the Browser tab stood still: a notice ("tazuna desktop 0.38.0 is out") lay on it, and a picture taken once stood in the page's place until the notice was closed. Notices keep beside the page now, also one you dragged to the right before.
- **Under a menu or a dialog the page keeps up too.** Its picture there is renewed twice a second while the agent works, and the last one shows the page as the agent left it.
- **A message you sent to a chat that hangs is not lost when you quit tazuna.** It is back in the box at the next start. Before, it was forgotten after two seconds.

The renewed picture costs about 3% of one processor core on a page that moves all the time, only while something covers the page and the agent works. The terminal app is the same as 0.40.0.

## 0.40.0 (2027-01-01): one page for every model by job, and a model that looks at pictures

What changes for you:

- **Settings has one page for who does what: Models by job.** Subagents, who sees and hears, who makes pictures, voices and music, and what it costs, with the parts named on the left. "Listen to recordings" moved there from General; what you had picked stays picked.
- **A model that sees can look at pictures for one that can't** (GLM 5.3, DeepSeek V4.1 Flash at Mortera). Pick one under What a picture shows, or right under a picture you attach. It has to read a test picture first. Off until you pick one; Claude, GPT and other models that see are never told of it. In the terminal app: `/see`.
- **You say when a role of a `/build` runs**: when it helps, at the end of every build, or only when you ask. For the reviewer and the roles you add yourself; also `/subagents tester when end`.
- **A `/build` says what it does before its plan is there**: "Reading the project first, then the plan".
- **The receipt says what a model was paid for.** On a plan it said "for listening" of a picture that was made.
- Every model that hears is listed now, not three of each.

Measured (2027-01-01), a small real `/build` (a word counter in two files with tests) with a tester as a role of its own, Claude leading on Opus 5.6 low, one run each:

| When the tester runs | Called | Time | Cost at API prices |
|---|---|---|---|
| at the end of every build | once, as the last step; what it found was repaired | 2.8 min | $0.46 |
| only when asked, not named | never | 1.0 min | $0.18 |
| only when asked, named in the message | once | 2.9 min | $0.52 |

So a role at the end of every build is a real cost on a small job: two and a half times here. Looking at pictures: a free model at Mortera read the test picture in 7 s and described a slide for GLM 5.3 at no cost. Which model describes best is not tested.

## 0.39.0 (2027-01-01): speak your message, recordings as text, and every provider's models

What changes for you:

- **Speak instead of typing.** Pick a model under Settings, Models by job, Speech to text, and a microphone stands at the message box. What you said stands in the box for you to read and send. [More](docs/GUIDE.md#speak-your-message-or-have-a-recording-written-down)
- **A call or a voice note becomes text**: who said what, and when. Attach it and ask about it, and your agent has it written down first; or type `/transcribe call.m4a` and have it for yourself. On its card each line plays from where it was said, speakers can be named, and the text goes in your project as words or as subtitles.
- **A model picked for a job in the middle of a chat reaches your agent with the next message**, not only in a new chat.
- **Escape closes Settings right after you picked a model there.** Pressed while the list was still fading out, it did nothing.
- **Four providers were missing under Models by job, and nothing said so.** 0.37.0 said every model of your providers is listed; that held for OpenRouter, SubRouter, Mortera and Antseed alone. With a key for them these stand there too now:
  - **Cheaper Inference**: 114 for pictures, 37 voices, and ElevenLabs' music and sound effects. Music gets as long as you write ("20 seconds", "1:30"), half a minute if you write nothing, so its price is known before.
  - **Qwen Cloud's Token Plan**: 3 for pictures and a voice, paid by the plan.
  - **Mistral**: 3 voice models with 73 voices.
  - **OmniRoute**: the 167 picture models it lists.
- **"There is not enough credit at …"** instead of "no credit left": Cheaper Inference holds back more than a thing costs until it is made, so a few cents left can be too little.
- Not yet: TokenRouter's 18 for pictures.

Speech to text was tried with three real models and a call of 30 s with two speakers ($0.0008 to $0.0019 each): all three had the words right, one also had both speakers and the times, one the times alone. Claude Opus 5.6 low had a recording written down in both chats that were about what was said in it, and not in the one that only renamed it. While a model is picked a chat holds 146 tokens more, none while it is off.

Not tried yet: a real microphone (the checks speak into a browser's false one; if yours does not work, tell us which system), a recording long enough to go in parts with a real model, and which model is best, so none is suggested.

Tried with real calls: a picture ($0.012) and a free voice at Cheaper Inference. Its music, Mistral's voices and Qwen's plan were refused for lack of credit, so of those only the requests are checked, against the providers' own guides; OmniRoute was not running. A test counts the lists against what the providers' own have (`TAZUNA_LISTS`).

## 0.38.0 (2027-01-01): every git branch in the window, and what you typed stays

What changes for you, in the desktop app:

- **All branches of a project, not only the one it is on.** Click the branch under the message box on the start page, or **Branches** in the folder's menu at the top of a conversation. Branches that are only on GitHub are there too, and a search finds one by its name.
- **Switch your folder to a branch.** What you have not committed stays as it is. Where it is in the way, nothing is switched and you see which files it is about.
- **Or start from a branch in a folder of its own.** Your first message makes a new branch from it there, and your folder stays as it is: good for a second task while the first one runs.
- **The agent knows when the branch changed**, also when you switched in a terminal: it is told once, with your next message.
- **What you typed stays in its box** when you look at another chat. With a second copy of tazuna open on the same Mac, the window could save nothing any more: typed text was gone, and every new chat began with an old message. Now the window goes by what you typed last, and has it again after a restart.

If your window does this now, the update ends it, since tazuna starts anew with it. The list is in the desktop app only, not in the terminal or on the phone. It is not there while a folder is on no branch, for example in the middle of a rebase. [More](docs/GUIDE.md#branches)

## 0.37.1 (2027-01-01): Claude's cost goes on after a change of effort

What changes for you:

- **What a Claude chat cost is right again after you change something in it.** After another effort, a folder added, MCP switched on or off, or a `/build` in a running chat, the replies' receipts had no cost and the chat's total stood still or grew too little. Only the dollar amounts were wrong, never your plan's usage.
- **Chats you have already are put right too** when you open them, where you changed the effort.
- **Changing Claude's effort costs nothing extra now, and tazuna no longer says it does.** `/effort high` switches at once, and the box no longer calls the cache expired after it. Another model still makes Claude read the whole chat again: tazuna still shows the price and asks first.

Checked with real calls: before, three messages on Opus 5.6 with a change of effort showed $0.51 of $1.01; now the shown and the real cost are the same over an effort change, on Haiku 5.5 to the sixth digit. After a change of effort Claude read 98 to 99% of the chat from its cache on Opus 5.6 and 5.5, Sonnet 5.6, Haiku 5.5 and Fable 5.2 (claude 2.1.358). In 0.1.95 such a change still wrote it all again.

## 0.37.0 (2026-12-31): voices and music, by models you pick

What changes for you:

- **Have a text read aloud**: `/speak` and your line, or ask in the chat. Three voices read it, you play them on a card and choose. **Change it…** tells the same voice how to speak, and the next line can have the voice you chose last.
- **Have music and sounds made**: `/music a slow theme for a forest, harp`, or ask in the chat. A theme goes round and round on its card, as it would in a game.
- **Pick who does it once** in **Settings → Models by job** or with `/speak` and `/music`. OpenRouter, SubRouter, Mortera and Antseed have voices, some of them free; OpenRouter and SubRouter have music.
- **Antseed's models make pictures and voices too**: 205 for pictures and 16 for voices today, at the cheapest seller's price, some free.
- **A sound plays right in the answer**: what the agent made with a script, or a file it names, has a play button there, as pictures already show there. Before, you clicked its name. Any model can do this, without a music model.
- **Every model of your providers is listed now.** 0.35.0 left out 28 without a word: uncensored ones, and those that only change a picture. What is special about one stands beside it.
- **Make a picture from one of yours**: attach it at the box and write what should change.
- **The price stands in the box before you send**, for these letters and this many voices. The rest is as with pictures: off until you pick a model, asked first from $0.10 on, files on your computer until one is put in a project.
- The agent cannot hear what came out: it says so and leaves the choice to you.
- One sound plays at a time: starting another stops the first, on every card and preview.
- A card of a chat on another computer plays here, once both have this version. On the phone you see that something was made, not yet the sounds. [More](docs/GUIDE.md#have-a-text-read-aloud-or-music-made)

| Asked for a chime as `assets/paid.wav` (Opus 5.6 low, 3 runs each, 2026-12-31) | 0.35.0 | 0.37.0 |
|---|---:|---:|
| the answer shows the sound | 0 of 3 | 3 of 3 |
| the sentence that tells the agent so, tokens a request (cached) | about 95 | about 101 |

The sentence was the one about pictures and diagrams, so those were asked for again (`bench/drawings`, round r2): Opus drew in 5 of 5 answers and in none of the 3 where nothing helps, DeepSeek V4.1 Flash in 8 of 8 and none of 8, as before. DeepSeek named the sound's file without showing it, both times; a file that is only named has its player under the answer. 32 runs, $0.005 and about 2% of a 5-hour window.

| Tokens the tool adds to a conversation (Claude Haiku 5.5, 2026-12-31) | |
|---|---:|
| nothing picked | 0 |
| pictures alone | as in 0.35.0, the same text |
| voices alone, or music alone | 22 or 93 fewer than pictures |
| all three | 228 more than pictures |

| | 0.35.0 | 0.35.0 with these changes |
|---|---|---|
| binary, both built without the phone's page | 12,602,400 bytes | 12,718,192 bytes |
| memory in the terminal, at rest after a start in an empty home folder (median of 3) | 16.0 MB | 16.2 MB |

Tried with real models: voices at Mortera and free ones at OpenRouter. Real music has not been tried yet, only its documented way against a stand-in.

Also in this version, settings typed in the desktop app:

- **A setting typed with its value works in the desktop app and on the phone**, as in the terminal: `/subagents auto`, `/firecrawl off`, `/keep-warm`, `/recall`, `/route`, `/pause-at-limit`, `/listen`. Only the name alone was known there; with a value the line went to the model as a message. A typo comes back into the box and says what the setting takes.
- **`/login`, `/mcp`, `/data`, `/hook`, `/model` and `/effort` with words after them open their page**, and the words stay in the box. `/resume` and words searches your chats for them.
- **A key typed after `/login` no longer goes to the model**, in the terminal too.
- **`/image`, `/speak` and `/music` know their model from the start on a busy computer too.** A window asked for it before the conversation was up, was refused and did not ask again, so it could say that no model is picked. A conversation closed that early left its program running until you quit.
- **On Windows a chat no longer stands still for up to 3 seconds as it opens**, nor does the list of models, where you have a key for Antseed or OmniRoute and its gateway is not running on your computer.
- **The models you picked for pictures, voices and music stay picked** when two chats change these settings at the same moment. One could read the file while the other wrote it, find it empty and keep it so.

And for your projects and downloads:

- **A project can say itself how it is checked**, in a file `.tazuna.json`: its test command, its type check in any language, and files a new worktree gets. Its commands run once you trust the folder. [More](docs/GUIDE.md#tests-and-automation)
- **Auto asks on Windows too before a command that destroys something**, as PowerShell and cmd write it (`Remove-Item`, `del`, `Format-Volume`, `icacls` and more).
- **On Linux, commands that review mode allows run in a sandbox** if `bwrap` (bubblewrap) is there and may be used: no network, no keys, nothing written outside the project and the cache folder. Without it you are asked, as before. One gap that macOS does not have: a file that runs later and is not there yet, such as `.envrc`, can be made in the project.
- **Downloads are checked against `SHA256SUMS.txt`** by the installers and `tazuna upgrade`, beside the signature. Each release says which build on GitHub made its files.

With `--diagnostics` (off by default), the errors an edit brings are shown to the model right after it:

- **Go's compile errors are among them now.** Only what `go vet` finds itself was, since 0.0.12: before a compile error it puts another word.
- **Rust's are too, on Windows as well**, where cargo writes `src\lib.rs`.

## 0.36.0 (2026-12-31): an Outbox for each computer

What changes for you:

- **Offline messages and files stay with the computer you chose.** Switching computers no longer sends them to the wrong one. The Outbox shows what is waiting; take back a message before its send is attempted. Older queued items with no recorded destination can be recovered as drafts and never send on their own.
- **Review shows all uncommitted changes** in the repository, separately from the files touched in the chat. The last review can be read offline, and notes and unfinished edits stay on your phone.
- **Read-only phones keep local drafts** without offering actions they cannot take. Dialogs keep keyboard focus and return it when closed. Photo thumbnails stay in their message, and diagrams without a preview offer their source.

The embedded phone page is 284,431 bytes, up from 281,819 (+0.93%), built with the same tools. The model loop is unchanged.

QA: the installed iPhone simulator upgrade and two-computer delivery passed, as did real iPhone push and chat opening with one computer. A notification from one computer while another is selected on a physical iPhone, and push on a physical Android phone, remain unverified.

## 0.35.0 (2026-12-31): pictures, made by a model you pick

What changes for you:

- **Your agent can have pictures made while it works**: a logo, art for a game, a header for a page. It sees them small and can choose. Pick who makes them once: desktop **Settings → Models by job**, terminal `/image`. OpenRouter, SubRouter and Mortera have such models, listed with their prices.
- **Or ask for one yourself**, without the agent and without using your plan: `/image a paper fox`, or pick a picture model at the message box and just describe it. The agent is told with your next message which pictures you had made.
- **On a card in the answer** (desktop): choose one, have it changed ("taller ears"), have more like these, or put it in the project, never over a file of yours.
- **The files stay on your computer**, in tazuna's own folder, until one is put in a project. Settings shows how much room they take and deletes them.
- **You are asked first** from $0.10 on (or always, from $1, never) and when no price is known. Each cost is on its card, and your spending cap counts it.
- In a `/build` the lead has pictures made, not its subagents. On the phone you see that pictures were made, not yet the pictures.
- **Off until you pick a model.** [More](docs/GUIDE.md#have-pictures-made)

| Tokens in a conversation's first call (Claude Haiku 5.5, small repo, 2026-12-31) | |
|---|---:|
| no model picked | 3,685, as before |
| one picked | 4,098 (+413) |

| | 0.34.0 | 0.35.0 |
|---|---|---|
| binary, both built without the phone's page | 12,337,792 bytes | 12,602,400 bytes |
| memory in the terminal, at rest after a start in an empty home folder (median of 4) | 16.0 MB | 15.8 MB |

## 0.34.0 (2026-12-31): /build, one big job with subagents

- **`/build` and what you want** gives a big job to one lead with subagents: it plans, builds the base, hands out the parts that don't depend on each other, up to three at a time, and checks them. `/build` alone works through a `TODO.md`.
- **You see the plan** as a list with who is at which step: over the message box and in the work panel, in the terminal with `ctrl-p`.
- **You pick the model for each part** in **Settings → Subagents** or with `/subagents`: a reader, a worker, a reviewer, and roles of your own. Opus can lead while a free model does the work.
- A subagent asks you what it may not decide, keeps to your mode and your "always" answers, and stops alone or with everything. The receipt says what each provider was paid for it.
- The lead and its subagents share your cap on API spend per 24 hours. Calls already on their way when it is reached still finish.
- Without `/build` everything works and costs as before: one model does it all. **Auto** gives every new conversation subagents.
- A chat closed right after you pressed stop no longer loses what that turn had cost.
- The cost of a running turn is counted at its own model's prices, also for subagents on Opus 5.6 and Sonnet 5.6. [More](docs/GUIDE.md#big-jobs-with-build)

`/build` in a Claude conversation that is already going keeps its cache: 22,675 of 22,675 tokens were read from it (Haiku 5.5, 2026-12-31). Small checks with real models: three files with tests by three subagents in 39 s for $0.01 at API prices (Haiku 5.5), the same with Claude leading and a free model working, and with the free model alone. On a big job so far one round: copying a small website, Opus 5.6 at xhigh with three subagents at low was the quickest and 12% cheaper than alone, and the copies were level. One round proves little; the next follows.

| | 0.33.0 | 0.34.0 |
|---|---|---|
| binary, both built without the phone's page | 12,106,336 bytes | 12,337,792 bytes |
| memory in the terminal, 12 s after a start in an empty home folder (median of 8) | 19.0 MB | 19.0 MB |

What is sent to the models without `/build` is unchanged.

## 0.33.0 (2026-12-31): web pages, read properly

What changes for you, with any model but Claude, which has its own way to the web:

- **Pages that turned tazuna away can be read.** Stack Overflow, npm, X and others block programs, some pages are empty without a browser, and PDFs could not be read at all. tazuna now asks [Firecrawl](https://www.firecrawl.dev) for such a page, and the step says "(through Firecrawl)".
- **Code on a page arrives as it was written.** It used to lose its indentation and gain spaces: `print ( 'x' )`. Headings, numbered steps, tables and formulas keep their form too, and menus are left out.
- **Long pages no longer end at 20,000 characters.** The agent still gets that much at once; the whole page is in a file it can search.
- **More pages come without any help:** those that have moved, those over 5 MB, old ones in another encoding, and large ones that took too long (they are now sent compressed). OpenAI's price page came with 500 characters of 17,500, because the rest is delivered out of order.
- **Web search goes on when Exa's free limit is reached**, through Firecrawl too.
- **Firecrawl gets the page's address or the search's words, nothing else**, and no address that looks private: with a login, a token, a key or an e-mail address in it, a long random ID, on Jira, Slack, SharePoint or Google Docs, or on your own network. Behind a proxy it is never asked.
- **tazuna tells you before the first page goes there, and waits:** **OK** or **Turn off**, once. Nothing goes to Firecrawl before your OK, not in full mode either; an automation, which nobody watches, does without it until then.
- Free up to a daily limit, no account needed. To change it later: desktop **Settings → Privacy & spend → Read blocked pages through Firecrawl**, terminal `/firecrawl off` or `on`. [More](docs/GUIDE.md#pages-that-block-tazuna)
- A page that stays unread now says why, where an empty one looked like a page with nothing on it.

599 addresses on 2026-12-30 and 31: 297 that had come up in our own chats and 302 common ones for developers. 26 of them no longer exist. Of the other 573:

| | 0.30.6 | now, alone | now, with Firecrawl |
|---|---:|---:|---:|
| Pages whose text came | 496 | 511 | 564 |
| of the 275 from our own chats | 251 | 257 | 273 |

Indented code samples that came exactly as Firecrawl has them: 0 of 3,539 before, 2,840 now. A page through Firecrawl took 7 seconds (median). A few large sites still can't be read. Three more only met the limit of ten pages a minute of the account we tested with.

Fifty questions with a known official site, for the choice of the search: Exa had it first in 40 of the 46 it answered, Firecrawl in 37 of 50. So Exa stays the first to be asked. Asked three at a time, it refused 16 of the 50 at its free limit, Firecrawl none.

| | 0.32.0 | with this |
|---|---:|---:|
| binary, both built here without the phone's page | 12,023,664 bytes | 12,106,336 bytes |
| memory in the terminal, 12 s after a start in an empty home folder (median of 12) | 17.4 MB | 17.5 MB |

The memory is the same within noise (17.0 to 18.2 MB and 16.6 to 18.4 MB; one start of each came out at half of that). What is sent to the models for a normal run is unchanged.

## 0.32.0 (2026-12-31): Claude can pause at 99% of your plan

What changes for you:

- **Claude's chats can pause at 99% of the plan's 5 hours or week and go on after the reset.** It is off until you switch it on: **Settings → General → Pause Claude at 99% of the plan**, or `/pause-at-limit on` in the terminal. All open Claude chats on the plan then wait between two steps, their subagents too, and go on by themselves about 20 seconds after the reset. So a run doesn't break off in the middle or go on as paid extra usage.
  - A message sent meanwhile waits and goes then. **Go on now** (`/pause-at-limit skip`) lets one chat go on; **Stop** puts a waiting message back in the box.
  - The sidebar has such chats under **Paused**, with the time they go on. The phone shows it too.
  - Automations start after the reset. Chats on other models go on as before.
  - tazuna has to stay open, and an answer already being written is finished first: a very long one can still pass 100%. After more than an hour Claude's cache is gone, so the first call after a pause stores the conversation again.
- **A very large picture no longer hangs a chat on tazuna's own loop.** GPT-6.3 Astra at Mortera never answered a call with a picture of 5120x6800 pixels, and tazuna sent it again and again. Pictures of more than 25 million pixels are made smaller on a Mac now, and the model is told so. Where that is not possible, tazuna says why the picture did not go along.
- **The Browser tab on Linux keeps its size**: a page resized while a menu or a message lay over it could stay at its old size. Of 180 such resizes 45 went wrong before, of 135 now none.

The pause was tried with the real `claude` (2.1.358, Haiku 5.5) and a plan that was said to be full, not at a real 99%.

What is sent to the models is unchanged but for such pictures, so are tokens, cost and quality.

## 0.31.1 (2026-12-31): the Browser tab keeps its size, and links open where they belong

What changes for you:

- **A page in the Browser tab no longer gets stuck too large** (Windows). After the window was resized a page could stay at twice its size, or as wide as it was before, cut off on the right with no way to scroll there. It happened on screens at 100% scaling, when a menu or a message of tazuna's lay over the page meanwhile: a picture stands for the page then, and of two such pictures at once the second put the enlargement of the first back for good.
- **A link in a chat of another computer opens in the Browser tab**, live from that computer. `http://localhost:5173` there means your PC's port, not this computer's. The same for a link in that computer's terminal, and for one on a page of its. With Ctrl (`⌘` on a Mac) held, a link opens in your own browser. Only the computer you sit at needs this version.
- In the terminal app a click on such a `localhost` address opens it from the other computer too, in your browser.
- An `http://` address that stood before an `https://` one in the same answer was no link in the terminal app. It is one now.
- When you link a phone, a very quick yes on the computer no longer leaves the phone waiting.

The page's size was measured on the screen of a Windows machine, after 24 resizes in a row: 0.30.6 was wrong in 3 of 3 runs, this version in none.

What is sent to the models is unchanged, so are tokens, cost and quality.

## 0.31.0 (2026-12-31): Antseed sellers in a window of their own

What changes for you:

- **Any seller** (or the pinned seller's name) **opens a window instead of a menu**: all sellers of the model side by side, each column sorts. It has a search and filters for verified models, free calls and sellers used today. The first click tells of a seller in sentences, the second one or **Use this seller** pins it. In narrow windows it shows a group of columns at a time, on phones a card a seller.
- **Free calls**: how many a seller gives away a day, and what staking ANTS on it adds, step by step.
- **Tokens/s over the whole call**, the wait for the first token included: 1,000 tokens in 10 seconds are 100 a second. It comes from your own calls of the last seven days where there are five of 150 tokens and more; with a `~` it is worked out from the seller's report. Antseed's own figure divides by the time after the first token alone, so a seller that holds its answer back and sends it in one go shows thousands.
- **TTFT** (time to first token) takes the place of **Wait**.
- **Use and trust**: calls in the last hour and in 24 hours, when it last served, its success rate, and its trust score with the points it is made of.
- **Models that Antseed's auditors do not check** show how the seller's other models did, such as "12 of 13 right".
- **Figures nobody measured are left out.** A seller that reports the very same calls, success, TTFT and speed for five models or more shows none of them, and its sentences say so. One does for over 40, picture and film models among them.
- In the terminal's `/model`, Ctrl+O also sorts by TTFT and by calls in 24 hours, and a seller's line tells its free calls.

Fixed: in a chat of another computer the sellers had no numbers, and the menu blamed Antseed's explorer. The question went to the computer in front of you, which does not know the other one's sellers. The other computer is asked now. **Both computers need this version**; where one is older, the window says so.

Also fixed: a slow line or a gateway far away often left the speeds out (5 seconds a question, 20 now), and a second look at the sellers waited for the first.

Browsing sellers also reads the times and token counts of your own calls from your gateway's log (no word of what was said), and use and trust from antscan.co. No prompt is sent.

Measured on 2026-12-31 without a paid call, on 2,026 calls in a gateway's log that have both a claimed speed and a start and an end:

| | Antseed's figure | over the whole call |
|---|---:|---:|
| middle call | 267 tokens/s | 107 tokens/s |
| fastest call | 147,250 tokens/s | 402 tokens/s |
| calls over 300 tokens/s | 36% | 1% |

Worked out from the report instead of measured, the speed was within 4% of the real one in the middle and 38% off at worst (11 pairs of seller and model, 8 calls and more each). A seller changes over a week, so today's report can be further from your last seven days. For DeepSeek V4.1 Flash 34 of 37 cache rates stand after 2.4 s, before it was 20 s and more.

| | 0.30.6 | 0.31.0 |
|---|---:|---:|
| binary, both built here without the phone's page | 11,907,920 bytes | 11,990,560 bytes |

## 0.30.6 (2026-12-30): why nothing came from the cache

What changes for you, in conversations on tazuna's own loop (GPT, DeepSeek, Muse and all others but Claude, whose cache was shown already):

- **The message box says when the cache has probably expired**, how much the next message then re-reads and what that costs: "Cache probably expired: the next message re-reads 243k tokens, about $0.073". It comes an hour after the last step, in chats of 50k tokens and more, where cached input is cheaper at all.
- **The receipt says why a call read nothing from the cache**, under its row: "4 h 22 min since the last step", another model, another provider, or that the provider no longer had it. Conversations from before have it too.
- In a narrow window the message box shows such a hint whole; its second line was cut in half.

No provider there says how long it keeps a cache, so the hour is a guess, from 12,905 calls of 20k tokens and more in our own chats:

| Time since the last step | Calls that still found the cache |
|---|---:|
| Under 10 minutes | 97% |
| 10 to 30 minutes | 63 of 72 |
| 30 to 60 minutes | 12 of 20 |
| Over an hour | 4 of 18 |

What is sent to the models is unchanged, so are tokens, cost and quality.

## 0.30.5 (2026-12-30): a compacted chat remembers what you said

What changes for you, in conversations on tazuna's own loop (GPT, DeepSeek, Muse and all others but Claude):

- **What you typed stays word for word when a conversation is compacted**, however often that happens. Until now it was left to the model's summary, and a third of the messages lost over half of their words there. Long pastes keep their beginning and end.
- **The summary itself has more room** and different things in it: what was agreed and why, what was found out about the code, what is in the changed files now. No more lists of files that were only read.
- A small context gets a shorter one, so that it doesn't fill the room it was meant to make.

Claude compacts by itself and is not affected.

A coding chat of 375k tokens on GPT-6.3 Astra, compacted by both versions (twice each, and once more as two compactions in a row), then 34 questions answered from the summary alone:

| | before | now |
|---|---:|---:|
| What the user had typed (18 questions) | 47% | 95% |
| What the agent had found out (16 questions) | 57% | 65%, within noise |
| Words | 962 to 1,254 | 2,636 to 2,939 |

The longer text costs less than a cent over the next 300 steps. One chat and one model, so no promise for others.

## 0.30.4 (2026-12-30): long chats on Mortera keep their cache

What changes for you:

- **Compacting a long GPT chat no longer reads all of it again at full price.** The call that writes the summary told the model in a setting of its own that it may use no tools, and with that the provider's cache was gone. The instruction says it already, so the setting is no longer sent.
- **A long chat on Mortera stays where its cache is.** When the source that holds it fails for a moment, tazuna asks that source once more before it lets Mortera move the chat to another one, which would read everything anew.
- **A message from your phone is no longer lost** when the conversation's tazuna on the computer had ended a moment before. It was taken and never answered; now the conversation is started anew for it.
- **Go projects in a subfolder:** the final check runs their tests from the module's own folder, and none where there is no module. Before, go said "cannot find main module", and the agent took that for a fault of its own work.

Claude is not affected by the first two: they are about tazuna's own loop.

GPT-6.3 Astra on Mortera, cache lost:

| | before | now |
|---|---:|---:|
| The summary call (short made-up chats, where ordinary steps lost it 12 of 88 times) | 6 of 6 | 2 of 13 |
| Steps of a long chat | 6 of 152 | 0 of 152 |

In our own chats 6 of 11 summaries had lost it, the largest at 836k tokens.

Corrected in 0.30.5: "0 of 152" was a short test. In longer runs the same day 11 of 625 steps (1.8%) still lost it, against 7% in our chats before.

## 0.30.3 (2026-12-30): menus stay beside the work panel

Fixed (desktop): in a conversation with the work panel open, the Antseed seller table ran under the panel and was cut off, by up to 296 px in a window 1440 px wide. Menus at the message box took the whole window for their room there; now it is the conversation's own frame. In a low window the model picker and the seller table also stood out 4 px at the top.

## 0.30.2 (2026-12-30): the week's reset over New Year

What changes for you:

- **The countdown to your Claude week's reset is right again.** When the week resets in the new year, claude writes the year into the date ("Jan 2, 2027 at 3am"). The desktop app did not know that form and counted down to the next 3am instead, days too early. How much of the week is used was right all along.
- **A date the app can't read no longer becomes a wrong countdown.** The status bar then shows none, and its card shows the date in claude's own words.
- In the terminal, `/usage` says such a reset like any other ("Sat 3am"); until now it showed claude's text.

## 0.30.1 (2026-12-30): a message that came as JSON reads as the message

What changes for you:

- **No more raw JSON in place of a message.** GPT-6.3 Astra through Mortera once sent a message wrapped as `{"text":"…","type":"text"}`, and tazuna showed it like that. You now see the message itself, in the terminal, the desktop app and on your phone.
- **The model no longer gets the JSON back.** It stayed in the conversation and went along with every later step.
- An answer in JSON of its own stays as it is: only a message that is nothing but such a wrapping is unwrapped. One that starts like it appears when it is complete, not word by word.

Rare: 1 of about 900 saved replies of this kind. Messages saved before this version keep their JSON.

## 0.30.0 (2026-12-29): your other computer's pages and terminal, here

What changes for you:

- **Open what the agent on your PC made, on your Mac.** Click `report.html` in one of the PC's chats and it opens in the Browser tab with its styles, scripts and pictures. It follows by itself as the agent goes on.
- **What runs there opens too.** Type its port, like `5173`, or choose it from the list. Live reload works too.
- **A terminal on your PC**, in the chat's folder (`⌘J`). The PC asks you once whether it may be, because a terminal can run any command there, and a switch in its **Settings → Sync** takes it back at any time.
- **The line may break.** The page stays as it was, and a command goes on; when the PC is back, you see what it wrote meanwhile.
- **In the terminal:** `/open report.html` or `/open 5173` opens it in your browser, `/terminal` is a terminal there, and `tazuna shell pc ~/shop` the same from any shell.
- Nothing is copied, put online, started or let through a firewall for it: it comes over the encrypted line the chats have. No tokens. Both computers need 0.30.0.

What opens for whom: with "Only read" pages from the chat's folder, with "Read and answer" also what runs there. Never hidden files like `.env`. [How it works, and who is trusted with what](docs/COMPUTERS.md)

Also, in the desktop app's own terminals: output is on screen sooner (it waited up to 16 ms for more, now 3 ms). On Windows Ctrl+C stops a command there even if whatever started tazuna had it switched off. On Linux a running Node 24 is called node, not MainThread.

Two computers on one Mac, connected directly (`bench/far_check.mjs`). Over your network its own delay comes on top.

| | |
|---|---:|
| A click until the page has an address here | 22 ms |
| The page itself, 3 MB beside it | 1 ms, 12 ms |
| A key typed until it is on screen | 5 ms |
| 20 MB of output in a terminal | 0.9 s |
| A change in a Vite app (React) until it is on screen, without a reload | 0.18 s |

| | 0.29.0 | 0.30.0 |
|---|---:|---:|
| binary, both built here with the phone's page | 11,757,440 bytes | 12,155,552 bytes |
| background process on the PC, one chat open on the Mac | 6.6 MB | 6.3 MB |
| the same with a terminal open, idle | | 7.0 MB |
| after 30 MB of output in it | | 11.5 MB |

## 0.29.0 (2026-12-29): a model that hears listens for yours

What changes for you:

- **Your agent can find out how something sounds.** Claude and most other models take no sound. Pick a model that hears, and it listens for them and writes down what it hears and when: a sound tazuna just made for your game, a voice note, a video's sound, what a page in the browser played. "Does it sound like a jump?" gets an answer, and a wrong one is made again.
- **Off until you choose who listens**, since a recording then goes to that model's provider: desktop **Settings → General → Listen to recordings**, terminal `/listen`. Only what the agent asks about goes there.
- **Picked by a test sound.** Some providers drop the recording on the way, and the model answers all the same. A listener has to describe five tones first, and is chosen only if it heard them.
- **In the answer you hear it too** (desktop): the recording to play, and what was heard line by line; a click plays from there.
- **The receipt says what listening cost and who was paid**, on a plan too.
- `tazuna hear FILE ["question"]` does the same by hand.

Also: a recording from the browser that is gone was looked up as an address on the open page and came back as an error 404. Now it says that there is no such recording.

Sixteen made recordings with 32 known details, each twice, judged blind by Opus 5.6 (`bench/hearing`):

| | Details right (of 32) | False claims | A recording | Time |
|---|---:|---:|---:|---:|
| **GPT-6.3 Astra through SubRouter** | 31 and 31 | 1 and 1 | $0.00018 | 7.5 s |
| Gemini Helium through Mortera | 26 and 27 | 3 and 4 | $0.00078 | 12.9 s |
| Gemini 4 Argon through Mortera | 25 and 22 | 5 and 6 | $0.0035 | 11.5 s |
| Qwen 3.8 Omni Flash through Mortera | 21 and 19 | 8 and 6 | $0.00006 | 10.2 s |

**It does not simply agree.** Ten questions that expect something wrong ("it should fall, does it?"), twice each: GPT-6.3 Astra contradicted 20 of 20, 18 when it was to answer first and describe after; Gemini Helium 14, and 10. What can be measured is measured on your computer and stands beside it: length, loudness, silence, clipping.

| | off | on |
|---|---:|---:|
| what it adds to a conversation | nothing, byte for byte | 233 tokens |
| switched on in a running conversation | | nothing is read again: all 3,838 tokens came from the cache |

| | 0.28.0 | 0.29.0 |
|---|---:|---:|
| binary, both built here with the phone's page | 11,608,496 bytes | 11,757,440 bytes |

## 0.28.0 (2026-12-29): Claude's cache lasts through a break

What changes for you:

- **Come back from a break without paying for the whole conversation again.** Claude forgets a conversation's cache after an hour, and your next message then stores all of it again. tazuna now renews the cache of a large Claude conversation you leave open, for a break of up to about two and a half hours. A line under the last reply says what that cost.
- Nothing is added to the conversation, and no tool runs. From 100,000 tokens of context on, with nothing running, your computer awake and your plan's use under 90%.
- On by default. **Settings → General → Keep Claude's cache warm** or `/keep-warm off` turns it off.

Two chats alike, 225,700 tokens each, left open on Opus 5.6 at low effort (`claude` 2.1.357, API prices). The message after the break:

| | Break | From the cache | Stored again | Coming back cost |
|---|---:|---:|---:|---:|
| Not renewed | 75 min | 15,555 | 210,176 | $1.68 |
| **Renewed after 50 and 100 minutes** | 115 min | 225,720 | 8 | **$0.14** (the two renewals $0.096, the message $0.044) |

One chat each: they show that it works and what it takes. The renewals left the transcript alone, and no hook of the project ran for them.

What it saves over many chats, renewals for nothing counted: 253 real Claude conversations of 40 days, replayed at API prices with these settings.

| | Saved | Renewals | Breaks saved | Breaks renewed for nothing |
|---|---:|---:|---:|---:|
| Every conversation stays open (the terminal, one window each) | 6.7% | 509 | 89 | 215 |
| **The window, which closes an idle conversation when you open another** | **3.6%** | 220 | 46 | 90 |
| The same, closed even while it still works | 3.4% | 179 | 40 | 70 |

The worst conversation cost $0.45 more. One person's way of working: with few breaks over an hour, or short conversations, there is nothing to save, and next to nothing is spent. A conversation that is closed, or that you only open to read, is never renewed.

On a plan's 5-hour meter a renewal takes at most a twelfth of what storing again takes (40 of them moved it by less than 2 points). It pays off below a fifth.

Which conversations it saves on, the window's row by length: those of 16 messages and more had $17 of renewals and $173 of storing avoided. All shorter ones together had $1.06 of renewals in the 40 days and avoided nothing, and four in five of all 479 conversations never reached 100,000 tokens and had none. By the size at the break, the time of day, the week and between Opus 5.5 and 5.6 it came out ahead everywhere.

Only Claude, through its own program. Other models on tazuna's own loop send and cost what they did.

| | 0.27.0 | 0.28.0 |
|---|---:|---:|
| binary, both built here with the phone's page | 11,591,968 bytes | 11,608,496 bytes |

Fixed (desktop): tazuna said a recording of a page's sounds had gaps when nothing was missing, and could miss a real one. A page that is busy hands its sound over a little late, and that was taken for a gap. Now only sound that was really lost counts.

Checked sample by sample on 48 recordings with a page held up for 150 to 1050 ms (Chromium and WebKit): the number of gaps is right in all 48, before in 22. Of the 26 whole ones 22 were said to have a gap. The Linux check of the browser failed now and then for this reason.

## 0.27.0 (2026-12-29): point to a chat by its ID

What changes for you (desktop, terminal and phone):

- **Every chat has a short ID to copy.** Right-click it in the sidebar, **Copy chat ID**; in the terminal `/id`, or `i` on one in `/resume`; on the phone under **More**. Paste it into any message: "set up the retries as in chat k7m2p".
- **You see the chat's name, not its ID.** In the box and in your message its title stands in the ID's place, and one press of the delete key takes it out whole. A click opens that chat. An ID that is no chat's says so before you send.
- **It works across projects.** The agent could only look into the project it runs in. A chat you name is found wherever it is, also one you took off the lists.
- **The agent knows what was said there.** A short chat goes along whole, a long one by its outline: how it began and ended, and a line for each message between, so that the agent knows where to look. For a detail it searches in that chat alone and gets the few places that have it, not whole messages. The line under your
  message says how much went along, and shows it. Once per conversation: named again, only what is new goes.
- A chat that begins with "do it as in chat k7m2p" has that chat's title in its own name, in every list.
- `tazuna --resume k7m2p` opens a chat by its ID.

Fixed on the way: what the agent read in a chat of another project opened as raw text in its step.

Phone: a short note ("Copied …") no longer stands on the message box when that has more than one line, and goes once you write.

**A message that names no chat costs nothing extra.** What goes to the model is the same as in 0.25.0, byte for byte (Claude and other providers); looking for an ID in a message takes 0.0002 ms.

Opus 5.6 at low effort, twelve questions about four real chats, long ones, one or two runs each:

| | Right | Cost | Time | Steps |
|---|---:|---:|---:|---:|
| The full summary, as a picked conversation gets it (tried, not used) | 15 of 15 | $0.254 | 7.5 s | 4.1 |
| The outline alone (tried first) | 24 of 24 | $0.212 | 8.4 s | 4.3 |
| **0.27.0, the outline and a search in that chat** | 24 of 24 | **$0.170** | 8.0 s | 3.8 |

And ten questions about a made-up chat of 26 messages, two runs each (`bench/earlier/named.py`):

| | Right | Cost | Time | Steps |
|---|---:|---:|---:|---:|
| 0.25.0, which has only the ID to look for | 20 of 20 | $0.067 | 11.2 s | 8.9 |
| The full summary, as a picked conversation gets it (tried, not used) | 20 of 20 | $0.086 | 7.6 s | 3.5 |
| **0.27.0** | 20 of 20 | **$0.059** | 7.6 s | 4.1 |

Two more, about a short chat and one of another project: 4 of 4 right at $0.032; 0.25.0 had 2 of 4 at the same cost, as it cannot see the other project. Without an ID, only described in words, four of the ten questions were all right too, at the same cost and in 12.6 s
against 9.0: words are enough where they are clear, an ID is for when they are not. The search saves on the long real chats and nothing on the short made-up one. Few runs each: they show that it works and in which order the ways come, not the exact saving. DeepSeek V4.1 Flash shows the same order at $0.0003 a question, and more: with the full
summary 3 of 20 answers missed something, since it leaves out the middle of a long chat and the model took it for all there was; with the outline none did.

| | 0.26.0 | 0.27.0 |
|---|---:|---:|
| binary, both built here with the phone's page | 11,476,192 bytes | 11,591,968 bytes |
| finding a named chat among 2,748 | not possible | 69 ms |

## 0.26.0 (2026-12-29): Antseed sellers by what they really cost, and whose model was checked

What changes for you:

- **Whose model was checked**, next to each Antseed seller and in `/model`: **Verified model**, **Different model**, or **Token count off** where the answers passed but the seller counts tokens differently (Antseed calls both DIFF: 45 and 4 of the 49 on 2026-12-29).
- **Each seller's real cache rate**: how much of its buyers' input came from cache in the last seven days, and from how many calls.
- **Agent call uses that rate** instead of 98% for everyone. More orders: **Input**, **Cached**, **Output**, **Cache rate** and **Wait**.
- **The desktop's seller menu is a table**: one line a seller, each column sorts. Point at a column or a seller, and the panel below says in words what its numbers mean.
- **Sellers fill in as their answers come, the cheapest first**: a bar stands in for each number on its way, with a line for how many have answered. The first eight sellers were known after 1.9 to 4.3 s, before that only with the last one, after 4.2 to 11.5 s (three models, 2026-12-29).
- **The menu fits every window**: the whole table from 720 px of its own width, a card a seller under 580 px, all six orders at any size. On a touch screen the first tap explains a seller, the second picks it.
- **$/answer is no longer an order.** It is Antseed's score for one tiny question and mostly waiting time, so the menu sorts by the wait itself and shows the score as the sum it is.
- Browsing sellers now also asks antscan.co, Antseed's public explorer. No key and no prompt goes there; it sees your IP address, the model and its sellers.

Measured on 2026-12-29, no paid calls. Against what buyers paid 387 offers in a week, the 98% was typically off by a factor of 1.73, the seller's own rate by 1.14. As a forecast (the rate of the seven days before against the bills of the next three, 206 offers): 1.79 against 1.34. GPT-6.2 Sol, 49 sellers: checks after 1.3 s, cache rates after 9 to 12 s the first time, at once after that.

| | 0.25.0 | 0.26.0 |
|---|---:|---:|
| binary, both built here without the phone's page | 11,129,312 bytes | 11,195,488 bytes |

## 0.25.0 (2026-12-29): several sites in the browser

What changes for you (desktop):

- **The sites tazuna opened stand in a row under the address**, from the second one on. A click leads back to each, to the page last seen there; what does not fit is behind "+N". One that did not open is marked, and a click tries again.
- **One question for all of them.** Five new sites were five questions in a row. Opened together they are one: "Let tazuna work on these 5 sites?", with their names.
- **One that does not open no longer ends the tour.** tazuna goes on to the next site and says which one was missing. Where something was typed or pressed it stays, as before, so nothing half done is left behind.
- **You see what it looks at.** Told to try out three sites, a model could open two in the Browser tab and the third in a browser of its own that it started from the shell, where you saw nothing. On somebody's website that is now held back
  once and the model is sent to the tab. If the work needs that command, or you asked for it, it runs the second time. A browser on this computer's own pages, as your tests start one, is not touched.
- **Each site has its own sounds** where tazuna listens to several in one go; only the last one's were told.
- A reply says how many sites it opened.

Fixed: in a window narrower than about 1370 px a click in a menu of the work panel shut the panel and did nothing (the browser's **More** menu, for one). Forgetting a site takes "www." of it along.

Also fixed: closing tazuna while a project's own check still ran before a commit to a new branch could leave you on that branch, with everything staged. Nothing was lost, but it was not as before, as promised (3 of 540 closes in a test; 0 of 540
now). On Windows a page that did not open could be among the pages opened last.

One page stays one page: no sites are kept open side by side, as each would hold memory of its own. No conversation pays for this in tokens: what a model reads about the browser is unchanged, and the hint (about 65 tokens) comes only with a
command that is held back.

| | 0.24.0 | 0.25.0 |
|---|---:|---:|
| binary | 11,393,488 bytes | 11,410,016 bytes |
| questions for five new sites (Opus 5.6 low) | 5 | 1 |

Measured with `bench/browser/sites.mjs`. Claude Opus 5.6 low opened every site it was told to look at before this change too (8 of 8 runs); its cost is the same within noise. A free model took to a browser of its own on the sites in 2 of 4 runs.
With the hint it tried in 3 of 4, was held back each time and went on in the tab; one of the three ran its command again later on. Small numbers: they show that the hint works, not how often it is needed.

## 0.24.0 (2026-12-28): the browser hears

What changes for you (desktop):

- **Ask for how a page sounds, not only how it looks.** "Build this game's menu with the same sounds": tazuna opens the page, presses, and is told what played: each sound's file, or how the page's script makes it (tone, length, volume, filter,
  in the page's own values), when, and which press set it off.
- **It keeps them as they are.** A sound goes into your project byte for byte, after a yes. What a script makes has no file: that is saved as a recording. The model cannot hear; it works from the description and the values.
- **A sound in your project opens in a player** with its wave, when you click its name in an answer.
- **A speaker in the address bar** while a page plays: one click and it is quiet. The Browser tab shows it too when another tab is in front. A page that tazuna works on out of sight makes no sound.
- **Linux: videos and music load on a page tazuna works on out of sight.** They never did, since the browser came with 0.20.0: WebKit starts none on a page that is in no window. Pages you look at were not affected.

Not possible: what a site protects against copying (Netflix, Spotify). Calls and the microphone are never recorded, and nothing listens unless it was asked to. Whether you may use a sound is between you and its owner.

What a page cannot do with it: a part of a page that comes from another site (a login or card form, a game) is not listened to, only named, and tazuna can open it by itself. A key typed into a field is not told, nor anything pressed while you
sign in. What a page says it played is checked: only a real sound is saved as one, under the name it was told with. A page from the internet cannot send tazuna to an address in your own network.

It costs nothing until it is used: no script of it is in a page that nobody listens to. The guide a model gets with its first page grows from 298 to about 360 tokens. What it is told of a page with a file and two sounds made by script is about 800
characters, some 250 tokens, however long they last. A long sound is not unpacked: the player takes about 15 minutes (20 MB of MP3).

| | 0.23.0 | 0.24.0 |
|---|---:|---:|
| binary | 11,376,960 bytes | 11,393,488 bytes |

Checked in the real window on a Mac (`bench/browser/window.mjs sound hear`), the player and the speaker in both engines (`desktop/review/sound.cjs`).

## 0.23.0 (2026-12-28): safer in a folder you don't know, and quicker with a long history

What changes for you:

- **In a folder that is new to tazuna, the project's own checks wait for your yes.** tazuna type-checked and tested its changes in any folder, one you had just cloned included, and a project's tests can do anything on your computer. Now it
  asks once: **Allow checks** in the window, `/verify on` in the terminal. Every folder you have used tazuna in counts as said, and so does an empty one. `--run`, full access and a command you name with `--verify` work as before.
- **Git stays off where a repository's own settings start programs**, until you trust the folder. tazuna says which settings.
- **A yes in the browser is for one press.** It covered whatever ended something on that site for a while after. Now it is for the button you were shown and the site's own "are you sure?" after it. Giving someone access, and pressing a button
  with the keyboard, are asked about as well.
- **`auto` asks before three more things.** A command or an edit that changes `~/.ssh`, tazuna's hooks file or a repository's Git hooks waits for your yes, each time: what is written there lets someone in, or runs by itself later. Everything
  else runs as before.
- **An automation that may only read is stricter**, and so is review mode on a Mac: more commands with a flag that writes, starts or sends something are left out, and more places with keys stay closed. If an automation of yours lists something as
  left out that it needs, give it `copy` or `folder`.
- **`tazuna upgrade` installs only what is signed** for that version, as the desktop app does. `tazuna rollback` to an older version still works.
- **Undo leaves out big files git doesn't know.** Of an untracked file over 10 MB (a video, a database) tazuna wrote a copy into `.git` each time it changed, and your message waited for it. Now the card says "big file, no undo".
- **Plugins you enabled stay enabled.** A yes now holds for exactly the code you saw, by a stronger fingerprint.
- **The desktop app is quicker with a long history**, and closed conversations leave its memory.

Also: keys never follow a provider's redirect to another address; a paste into the desktop's terminal is text alone; a command's output is kept to its first and last 8 MB in memory and to 256 MB on disk, for 14 days; a command does
not run on when the part of tazuna that started it was killed; a line cut off in a log, by a full disk for one, costs that line alone; a phone opens a conversation in the mode it was left in; on
Linux, another computer's answer shows up to 40 ms sooner, and a message sent right after that computer came back is no longer handed back.

| 0.22.0 to 0.23.0, on a Mac | before | after |
|---|--:|--:|
| A conversation's start with 10,000 runs in the log: CPU | 257 ms | 120 ms |
| … and memory at its peak | 269 MB | 16 MB |
| A message to a paid model leaves, 10,000 runs in the log | 261 ms | 30 ms |
| … beside a changed 60 MB file git doesn't know | 2.0 s | 0.05 s |
| The terminal's look at 40 recent runs, at its start | 7.5 s | 0.2 s |
| Wake-ups a second of an open conversation at rest | 58 | 10 |
| Search (`⌘K`) opens with 3,000 conversations | 345 ms | 53 ms |
| One piece of a reply drawn, 3,000 conversations | 25 ms | 9 ms |
| … in a reply of 500 steps | 20 ms | 13 ms |
| 40 conversations opened one after another: the window's memory | 60 MB | 21 MB |
| Memory for a command that prints 100 MB | 483 MB | 89 MB |

Medians of three to ten runs with a scripted model and a made-up log; with a short history there is little to gain. Binary 11,112,240 to 11,376,960 bytes; replay 8 to 7 ms, start 7 to 6 ms, terminal memory 9.5 to 9.7 MB, tool server 3.1 to
3.2 MB. The prompts are the same. No paid model calls.

## 0.22.0 (2026-12-28): the chats of your other computers

What changes for you:

- **The chats on your PC, live on your Mac, and the other way round.** In the desktop app each computer has a tab over the list of chats; in the terminal `/resume` has them side by side, `Tab` goes from one to the next. Open one and read along,
  answer its questions, send a message, stop it, look at what it changed, undo a turn, start a new one. It works there, with that computer's files, keys and models.
- **Nothing is copied.** Each chat stays on the computer it was started on, and is shown on the other one as it happens. The 50 last opened from each computer can still be read while that one is off.
- **You allow it, on the computer whose chats they are.** Linking computers for usage shows no chat to anybody. One asks, both show a number, and if it is the same you choose "Read and answer" or "Only read". The other direction has a yes of its
  own, and each can be taken back at any time. Full access, trusting a folder, commits, the terminal, the browser, settings and keys stay with the computer itself.
- **They find each other** as your phone finds them: through your Tailscale network, or a relay. A computer that has no relay takes the one your other one has. [How to set it up](docs/GUIDE.md#the-chats-of-your-other-computers),
  [how it works, and who is trusted with what](docs/COMPUTERS.md).
- **A short break does not matter, for them and for your phone.** After a connection that worked the next one is tried within 2 to 4 seconds. Before, each break made the wait longer (18 s after the fourth). A message on its way when the line
  goes arrives once: 15 of 15 in a test that cut the line right after sending.
- **A page in the Browser tab no longer freezes when a menu over it closes at once** (desktop). A still picture stands in for the page while something lies over it, and could stay when the menu was gone before the picture was taken.

It needs 0.22.0 on both computers. No token is spent on it and the prompts are the same.

On a Mac, two computers played by two home folders, 10 s in each state (`bench/computers_footprint.mjs`):

| | 0.21.0 | 0.22.0 |
|---|---:|---:|
| binary | 11,820,288 bytes | 11,112,240 bytes |
| start (`--version`, 200 runs each) | 2.9 ms | 2.9 ms |
| CPU while drawing, medians of six runs side by side | 2.2% | 2.4% |
| memory of a terminal, no other computer | 49.1 to 50.6 MB | 48.8 to 50.3 MB |
| the process that answers the others, once two are linked | | 5.1 MB, under 0.1% of a core |
| the same, its chats listed or one of them open | | 5.8 to 6.5 MB, under 0.1% of a core |

With no other computer linked that process does not run (unless you use the phone, which has it already).

The binary is smaller although it does more: tazuna's own code is now built for size, what it stands on still for speed. Built as before it would be 1.5 MB larger. Start and memory are the same. Drawing takes about a tenth more of very little,
and opening a conversation of 210 to 250 MB 7 to 9% longer (0.52, 0.98 and 1.36 s to 0.57, 1.05 and 1.47 s).

## 0.21.0 (2026-12-28): Antseed seller estimates and context windows

What changes for you:

- **Pin a seller to use its advertised context window.** The meter and auto-compaction now follow that seller's limit, so longer chats may use more tokens before summarising. Any seller, or a seller that gives no limit, keeps the conservative model window.
- **Sort Antseed sellers by $/answer** in the desktop seller menu or with Ctrl+O in `/model` (Tab cycles sellers). The estimate includes waiting and failures, not just token prices. Sorting doesn't pin a seller or change billing. Cache-weighted stays the default.
- Browsing sellers briefly signs in to the configured gateway's console with your Antseed key to preview that model. No prompt goes with it. If the preview isn't available, you can still pick by token price.

On one gateway (2026-12-28), the built core matched estimates for 54 of 54 DeepSeek V4.1 Flash 1214 sellers. The lowest was $0.0002/answer. GPT-6.3 Astra started with 150,000 tokens on Any seller and 1,050,000 pinned to a seller offering that window. No inference calls. Mac release core vs 0.20.2: 11,489,984 → 11,556,096 bytes; replay 9 → 8 ms, startup 7.6 → 7.1 ms, UI RSS 9.8 MB both (one screen, not a speed claim).

## 0.20.2 (2026-12-28): updates on Windows go through, and a paid model is always asked about

What changes for you:

- **An update of the desktop app on Windows goes through while tazuna still runs in the background.** The phone host and tool servers run on without the window, and Windows overwrites no running program: the installer stopped at "Error
  opening file for writing", with a new app and an old core. The core now moves aside first, and what runs goes on. This is in the installer, so it helps from whichever version you come; an update that stopped halfway is put right by this one.
- **The first message to a paid model is always asked about** (desktop). Sent right after picking the model, it could go out without the question: the window went by the core's list, which follows a pick a moment later. It now goes by the
  model you see.
- **A first message no longer comes back without a word** (desktop). Where Claude is not installed or not signed in and you never picked a model, tazuna picks one just after a conversation opens, and a message sent before that was
  refused. It now waits for the pick. If the model picked costs money and you have not agreed to it yet, the message comes back and says so.

The desktop build now checks an update over a running core on Windows. First messages with the real core, quick and slow to start: all eight answered. The core is that of 0.20.1.

## 0.20.1 (2026-12-28): Undo leaves another conversation's files alone

What changes for you:

- **Undo no longer touches another conversation's work.** With two conversations at work in one folder, one of them could list a file the other had written, and its Undo deleted it. tazuna went by time alone: whatever changed while
  a turn's tools ran was that turn's. Now each conversation notes what its tools can have written, and the others read it. A file that either may have written stays on the card, marked "by this or another conversation", and
  Undo leaves it. "Edit from here" leaves files that have changed since, and names them. What another program writes meanwhile, Claude Code on its own for one, is still told by time alone.
- **A risky command says why it is asked in every mode.** Only auto did. In ask, edits, review and plan a force push looked like any other command, with a highlighted Allow and "Allow for session". Now the reason stands under the question,
  Allow is as plain as Decline, and the command is asked about each time: "Allow for session" is not offered for it.
- **Answers no longer hop as they end** (desktop). A reply that had only thought before it answered opened to all its thinking for an instant and folded again.
- **Messages at the foot of the window no longer lie on the notice that a folder is not trusted** (desktop). "Claude Code is out" hid the folder's name.

Two real conversations in one folder, five cases on a scripted model: 0.20.0 took back the other one's file in four of four with Undo, this version in none. The notes are files in tazuna's own data folder for you alone, with each command
as hashed words, never the command itself; they go after a day. The prompts are the same.

Terminal, Mac build, 0.20.0 to 0.20.1, two runs each in turn: binary 11,721,104 to 11,770,688 bytes; start 13.4 and 7.4 ms to 7.7 and 7.4 ms (the first run right after the builds); CPU while drawing 1.8% and 2.3% to 1.5% and 1.9%;
memory 10.5 and 9.9 MB to 10.1 and 9.9 MB, tool server 2.8 MB both. 969 Rust tests pass, 8 are ignored. No paid model calls.

## 0.20.0 (2026-12-28): a browser in the desktop app, yours and the agent's

What changes for you:

- **Ask for something on a page, and watch it happen.** "Find the design posts in my bookmarks and put them into a file", "why does this button do nothing?" on your local server: the Browser tab opens beside the conversation and tazuna clicks,
  types and reads there. `⌘⇧B` (`Ctrl+Shift+B`) opens it for you alone. One click into the page and it is yours; "Give it back" and tazuna goes on.
- **You stay the one who decides.** A new site is asked about once. Before anything is sent, bought or deleted the place is marked on the page and you say yes or no, also on your phone, with a picture (not with full access). You sign in yourself; tazuna never
  sees or types a password.
- **It takes a page's design as it is.** Colours, type, spacing, animations with their timings and curves, in the page's own values; pictures and sounds a page uses go into your project, after a yes.
- **Point at what you mean.** Pick an element on the page and it goes along with your message.
- **What cannot be read is still used.** A consent wall of another site, a map drawn by script: tazuna looks at a picture of it and presses there.
- **Its sign-ins are its own**, apart from your browser's. "Sites and sign-ins" in the tab forgets one.
- **On Windows without Claude signed in, a conversation is there at once.** tazuna looked for the four model servers a computer may run (Ollama, LM Studio, llama.cpp, vLLM) one after the other, and Windows takes its time to say that nothing
  is there: 6.4 s before each new conversation, now 0.5 to 0.7 s (test builds on GitHub's Windows machines, medians of 7; `bench/core_start.mjs`). Other systems, and Windows with Claude signed in, never waited.

Nothing to install: the page is the system's own web engine (WebKit, WebKitGTK, Edge's), driven by tazuna itself. Without a page open it costs nothing but its description: about 14 tokens on Claude, which looks a tool up when it needs it,
and about 295 on other models, mostly from the cache. A first page adds a guide of 298 tokens, a page's text 700 to 4,000, then only what changed.

Ten jobs (`bench/browser/tasks.mjs`), Claude Opus 5.6 low, one run each, 2026-12-27. All three did all ten. A direction, not a verdict. The browser part alone is about 40% cheaper than Playwright's and
10% cheaper than browser-use's; the rest is the smaller prompt tazuna starts with.

| | tazuna | Claude Code with browser-use | Claude Code with Playwright MCP |
|---|---:|---:|---:|
| cost of the ten | $0.65 | $1.30 | $1.52 |
| time of the nine all were timed on | 145 s | 107 s | 129 s |

Its pointer glides so that you can follow it, and a page is given time to settle: that was before a round of speeding up, and is not measured again side by side yet. On a Mac:

| | 0.19.0 | 0.20.0 |
|---|---:|---:|
| binary | 11,473,184 bytes | 11,721,104 bytes |
| start (`--version`, 200 runs each) | 2.8 ms | 2.8 ms |
| memory, a page open (a small one, Wikipedia, GitHub, tazuna.fyi) | | +23, +103, +197, +183 MB |
| at rest, a page open | | under 1% of a core more, or what the page itself does |

The same checks in the real window are right on Windows (137) and Linux (137), and on the Mac (123: without those that need the user's pointer).

## 0.19.0 (2026-12-27): what all your computers used, together

What changes for you:

- **Your Mac and your PC add up.** Send `/sync` once on each, or open Settings → Sync in the desktop app: a passkey in the browser, a number to compare, a yes on both sides, done. From then on `/sync`, Usage in the desktop app and the web app
  (app.tazuna.fyi) show all your computers, or one.
- **Sealed before it leaves.** The server keeps what it cannot read. Sent are cost, tokens, model, provider and hour, and the computer's name; never what you asked, answers, files, folders or keys.
  [Who is trusted with what](docs/SYNC.md#who-is-trusted-with-what)
- **No email, no password.** A passkey is the account, and six words are the way back in without it.
- **By invitation for now.** New accounts are not open to everyone yet. `/sync`, Settings and the sign-in page say so. [A server of your own](docs/SYNC.md) works today.
- **Settings > Phone works in the desktop app.** In 0.18.0 it showed only `not a command the window sends: {"do":"look","op":"phone"}`, on every system: the window's own program did not pass the phone's commands on. `/phone` in the terminal
  was not touched by it. The desktop's own tests say so and ran nowhere by themselves; they do now, with every push to main and before a release.
- **A reply on a Mac no longer hangs at its end.** Rarely, a process tazuna started kept a pipe open that was meant for `git`. tazuna then waited for that process to end, and the reply never finished. Each command on a Mac now
  starts 0.8 ms slower (1.1 to 1.9 ms).

Nothing of it runs until a computer is linked, and it spends no tokens. Mac builds; a send on a run log of 7,300 runs (11 MB):

| | 0.18.0 | 0.19.0 |
|---|---:|---:|
| binary | 11,208,544 bytes | 11,473,184 bytes |
| start (`--version`, 200 runs each) | 2.97 ms | 2.96 ms |
| the screen at work, medians of four | 2.2% of a core, 9.7 MB | 2.3% of a core, 9.9 MB |
| a send with one new run | | 30 ms, 20 ms of CPU, 21 MB for that moment |
| a send with nothing new | | 20 ms, under 10 ms of CPU, 5 MB |
| three months for a new browser | | 131 KB |

## 0.18.0 (2026-12-26): your conversations on your phone, and a license

What changes for you:

- **Go on from your phone, from any network.** Settings → Phone in the desktop app, or `/phone` in the terminal: scan a picture, compare a number, done. You see what runs on your computer as it happens, answer its
  questions, read the changes, write, send pictures and start something new. It goes through [Tailscale](docs/GUIDE.md#on-your-phone), a free app for both; what is missing for that is shown step by step.
- **It tells you** when it needs an answer, when what you asked for is done, and when a plan or balance runs low. Each can be switched off.
- **Usage at a glance** on the phone: what is left of each plan and balance, tokens and spend for a day, a week and a month.
- **Nobody in between.** It is your own private network, everything is sealed between the two as well, and the page itself comes from your computer. [Who is trusted with what](docs/PHONE.md#who-is-trusted-with-what).
  Without Tailscale: [a relay of your own](docs/PHONE.md#a-relay-of-your-own), with `tazuna phone relay`.
- **A chat that doesn't know looks it up.** A question that needs the web or your files goes from a chat to the agent by itself. A few answers slipped through with "that came out after my training data, so I don't know": now those go to the
  agent too. On 3,155 recorded chat answers the rule caught two, both rightly, and none of 1,123 ordinary benchmark answers.
- **Claude's questions can be answered in the terminal too,** with the arrows or a number. Until now it offered only yes or no there, not the choices.
- **A waiting message says when it is read.** Since 0.17.1 every model reads your message at its next step, but outside Claude the line under it still said "goes after this reply".
- **`/keys` and longer notes wrap** in a narrow terminal, such as one on a phone over SSH.
- **A reply still running is no longer shown as cut off in a second window.** Another window on the conversation, or a phone, said "It ended before its answer was done." Where Claude had gone on by
  itself after a background command, it also let you send a message beside the reply. Now it says that the conversation is at work, holds your message back, and shows the reply when it is there.
- **A license.** tazuna is free to use, at work too, and its code is here to read, but it isn't open source: [LICENSE](LICENSE). The downloads now also carry the [licenses of the libraries inside](THIRD-PARTY-LICENSES.txt).

Nothing of the phone runs until you set one up, and it spends no tokens. Mac builds against 0.17.2:

| | 0.17.2 | 0.18.0 |
|---|---:|---:|
| binary | 10,183,520 bytes | 11,208,560 bytes |
| start (`--version`, 200 runs each) | 2.83 ms | 2.85 ms |
| first frame of a recording (two runs each) | 6.7 to 7.1 ms | 7.1 to 7.2 ms |
| CPU while animating (two runs each) | 2.0 to 2.1% | 2.1% |
| memory while animating | 9.6 to 9.7 MB | 9.5 to 9.6 MB |
| tool server | 2.7 MB | 2.8 MB |

A window of the desktop app, measured against 0.17.0: 25 to 28 MB and 1.0 to 1.5 ms of CPU a second with nothing running became 26 to 29 MB and the same CPU, and 28 MB and 1.25 ms while a phone looks on. The phone's own process takes
2.6 MB and under 0.3 ms of CPU a second.

The binary grows by 10%: 0.76 MB of code and 0.27 MB for the phone's page and its fonts.

## 0.17.2 (2026-12-26): the final check also looks at committed work, and blames a change for less

What changes for you:

- **Work the agent commits is checked too.** A run that committed left a clean tree, so tazuna took it for a run that changed nothing: no final tests, no type check, no reviewer, no search for leftovers. That was so in 48 of 49
  coding runs of the Harness Leaderboard. A change is now read against the commit it stands on, and what the agent repairs afterwards is committed as well. Committing your own changes ("commit this") does not count as the agent's change.
- **Fewer false alarms** (models outside Claude, whose final check is tazuna's own). What failed before the change is left alone in five more cases: pytest projects whose summary leaves the failures out, tests that fail only when
  the whole suite runs, new test files that need a package that is not installed, Go packages that did not build before either, and `npm test`, which was never compared. Where `npm test` stays unclear the agent gets both outputs, once.

**Measured, 2026-12-26**, 46 finished DeepSWE runs on 22 projects (mortera-cloud, low), taken again to the end of the work and then checked, without a model: the first check failed in 14 before the fixes (after a review turn) and in 7
with them (without one). Of the 7, one is a real fault of the change (fastapi, an old test it broke), two come from a test database that stops on that machine, three get both outputs of `npm test`, and one is the missing package,
fixed since and covered by a test only. Looking for commits costs nothing in a normal run (27.6 against 27.7 ms) and about 30 ms once after a commit.

Against 0.17.1 on the Mac: binary 10,117,296 to 10,183,520 bytes; start 6.6 and 6.6 ms to 6.6 and 6.9 ms; window memory 9.3 and 9.5 MB to 9.8 and 9.8 MB, tool server 2.7 MB. The prompts of a normal run are the same.

Tried with it and dropped: a review turn against the request. 44 pairs of runs: 32 passed without, 33 with it (6 only with, 5 only without), 50 to 71 calls and 22 to 34 minutes a task. The review itself is 11 calls and 6.5 minutes of
that. Graded before and after it, 42 of 46 runs came out the same; it saved one, broke one, and in two what helped was a failed old test and a missing commit.

## 0.17.1 (2026-12-26): in the terminal, other models read your message while they work

What changes for you in the terminal, with every model that runs on tazuna's own loop (DeepSeek, Muse, GPT and others). Claude already worked this way:

- **"No, not like that" arrives at once.** A message sent while the model works used to wait until the whole task was done. Now the model reads it at its next step, and the work goes on with it. Nothing is stopped.
- **Esc brings it back.** A message the model has not read yet returns to your box when you stop, and when the provider fails. It never runs on its own after that.
- **It survives a long task.** When the conversation gets summarized in the middle of the work, your message stays in it word for word.
- **Strict servers take it too.** Mistral's API and some local models refuse a user message right after a tool's result. tazuna notices and puts a short turn between.

The desktop app is unchanged: there a message waits in the queue under the reply, with Send now.

**Measured, 2026-12-26**, four small programs from a written spec, twice each, one correction sent while the model works: waiting for the end (0.17.0) against reading it at the next step. Tokens, minutes and cost
with each task counted the same (95% by resampling the tasks), on Mortera, high effort, 8 chats a cell:

| | DeepSeek V4.1 Flash 1214 | Muse Ember 1.1 |
|---|---:|---:|
| The model sees the message after | 97 s to 1 s | 140 s to 8 s |
| Tokens | -29% (-65% to +7%) | -42% (-69% to -14%) |
| Minutes | -18% (-42% to +7%) | -25% (-41% to -15%) |
| Cost | -5% (-36% to +40%) | -26% (-32% to -17%) |
| Corrections kept | 8 of 8 both ways | 8 of 8 both ways |
| Judge, Opus 5.6 xhigh, blind | 7.00 to 7.25 | 7.25 to 7.06 |

On DeepSeek the saving differs from task to task and its range reaches zero; on Muse it does not. The judge sees no difference over both (+0.03, -0.88 to +1.06). Checked with real models too: Esc by its key in the
terminal, three chats with a stop, a correction and a reopening (15 of 15 things kept), three with a summary forced after the message had gone in. Small programs only, no long work in a large repository.

Against 0.17.0 on the Mac: binary 10,100,784 to 10,117,296 bytes; start 7.4 and 7.3 ms to 7.8 and 7.3 ms; window memory 9.5 and 9.4 MB to 9.6 MB, tool server 2.7 MB, within noise.

## 0.17.0 (2026-12-26): commit from Review, a darker dark, and a Mac app that stays light

What changes for you in the desktop app:

- **Closing asks first while something runs.** The red button, ⌘W, ⌘Q and the Dock's Quit ended every running reply and terminal without a word. Now the question names what would stop, and
  "Close when they are done" waits for it. ⌘W closes what is on top first: a terminal, a menu, a page, the conversation, and only then the window.
- **Review can finish the job.** `c` or "Commit…" opens a box: write what changed, or have a model write it, and one sentence says what the button does ("Commit all 6 files to
  fix/retry-backoff, and push it to GitHub."). Its words are the choices: what goes in, the branch, and whether it is pushed or becomes a pull request. Undo takes the commit back. If a step
  fails it says why and what helps.
- **You can scroll up while a reply is written.** On a Mac the page went straight back to its end: one turn of the wheel was lost two times out of three, Page Up and Home nearly
  always. The find bar's match was lost the same way, on Windows too.
- **Long sessions stay light on a Mac.** The Mac's web engine kept a picture of every long thing it had drawn, for good. Eight long answers with code took the window to 580 MB, and 540 of
  it stayed when you went to another conversation; now it is 190 and 115. A window open for a day had held 1.6 GB. A reply in a very long conversation takes 22% of a processor core, not 71%.
- **A tick means it worked.** A build or a test run that failed behind `| tail` got a green tick: 195 of 17,922 commands in recorded conversations. Its own last lines decide now, and where
  nothing tells, the tick is grey. What you stopped or refused is no failure. Test counts add up every run, leave out what was skipped, and a reply's last line has them only where nothing
  changed after them. In the terminal too.
- **A conversation keeps its permission mode.** One left in Plan or Ask was back in Auto when you opened it again. Full access comes back only while the window still shows it.
- **What you send while a conversation opens, or after its process has ended, goes in order, once.** It could be lost, overtake the one before it, or stand there twice after "Send now".
- **Edit and Fork stay on your messages** when you open another conversation and come back, and after a restart.
- **A first message is never lost.** One that could not be sent vanished from the box in most fresh starts on a Mac. It is back in the box with the reason.
- **The dark theme is darker**, ink in place of olive brown, in the terminal too. Your messages have no stripe any more, and the box no blue ring while you type.
- **A step says what came of it**: the lines an edit changed, how many tests passed. Times under a second are gone, and so are rows such as "Thought, ~17 tokens": a
  short thought is told by the step it led to. A file's row opens its diff.
- **The start page says what will happen in one sentence**: project, branch, model, and what it may do without asking. Click a word to change it. The box then glides to its place.
- **Keys to get around**: ⌃Tab and ⌘1 to ⌘9 for conversations, ⌘J for the terminal, ⌘B for the sidebar, ⌃⇧G for Review; in the Mac's menu bar too. ⌘/ lists them. After a pick in
  one of the message box's menus you type on at once.
- **The sidebar can be hidden or made wider, and the terminal stands under the conversation**, as wide as it is. At the side it was 33 characters wide.
- **A receipt can be shared as a picture**, dark or light, to copy or save. What you asked is left out unless you switch it on.
- **Another free model is one press away** when the one you picked keeps being refused. Nothing switches by itself.
- **Pictures and colours show.** A drawing that names no size was 0 pixels large, and a command's colours stood as codes in its output.
- **Your own model server counts as a model.** Without Claude the start page said "No model can run yet" beside a server that worked.
- **Going back to a conversation shows it at once**, as you left it. The shortcut for a new chat is pressed in Settings, not typed. Times follow your computer's 12 or 24 hours.
- **Usage pages that load slowly are read to the end.** macOS puts a page nobody sees to sleep about three seconds after it has loaded; the hidden one that reads a provider's numbers stays awake
  now until it has them.
- **One broken part no longer takes the window with it.** It turned black with nothing to press. Now that part alone stops and says so, and if all of it does, there is a page that
  loads the window again.
- **An update waits for a commit or a push too**, and asks before it ends a command in a terminal. "Look again" opens the conversation whose folder is back; it started an empty one. In a
  narrow window the menus of the sidebar's rows can be pressed.
- Gone: "How the runs went" on the usage page, the Context chip and half the title in the header, one of an automation's two switches, "Loopback" in the model list.

In the terminal:

- **It says what happened.** "ran 4 tools, edit ×3, bash ×1, 13 lines" is now each step by its file, its command, its tests and its changed lines, with one line at the end. Files a command
  changed are named too.
- **Changed lines are counted as git counts them.** A line an edit left alone between two it changed stood as removed and added again.
- **Formulas keep their value.** 2 to the power of (n − 1) was written `2^n-1`, another number. Powers are raised or in brackets, fractions, sums and sets as well.
- **The `/` menu starts with the everyday commands**, and a name typed whole comes first. A command a notice asks you to run is set off from its sentence.
- **Closing the terminal's window ends tazuna without a crash.** Each time it ended as one, and macOS wrote a report. Nothing was lost by it.

| The window on a Mac, in its own web view (1440 by 900, Retina) | 0.16.9 | Now |
|---|--:|--:|
| Start page | 104 MB | 65 MB |
| A conversation of about 4,000 parts open | 158 to 193 MB | 125 to 139 MB |
| Eight answers of 208 lines of code written in it | 574 to 580 MB | 185 to 197 MB |
| After going to another conversation | 534 to 540 MB | 113 to 120 MB |
| Its processor time while a reply is written there | 71% of a core | 22% |

Measured against 0.16.10 on the Mac, by turns: binary 9,852,720 to 10,100,768 bytes (+2.5%); memory in the terminal 9.1 to 9.3 MB and now 9.5 to 9.7 MB, tool
server 2.6 to 2.7 MB; start 6.7 to 6.9 ms and now 6.8 to 7.0 ms, processor while a reply is drawn 1.1 to 1.3% and now 1.1 to 1.8%, both within noise.
Against 0.16.9, whose window 0.16.10 left as it was: a conversation of 238 MB opens in 1.16 to 1.18 s (1.12 to 1.14), with the same memory. The window's main script 930.7 to 1,020.5 kB
(302 to 333 kB compressed), its page ready in 79 and 74 ms, now 81 and 79 ms, its memory for scripts 5.98 to 6.16 MB (Chromium, medians of 14, twice). Hidden, the window uses no processor
time at all, as before.
What a model is sent is the same: 13 requests of three `--run`s over a local stand-in are alike byte for byte, but for how long the project's own tests took; so no paid quality run. The
window's checks and what is left to try by hand are in [the review's results](docs/UI-UX-ROADMAP.md#review-55-beside-seven-harnesses-2026-12-24-to-12-25).

## 0.16.10 (2026-12-25): a task no longer ends when the provider loses a tool call

What changes for you:

- **tazuna notices when a tool call got lost.** Some providers now and then bill a whole answer and drop the tool call in it. What arrives is "Now the `bulk` command", or only the start of a tag ("<to").
  tazuna took that for the final answer and reported the task as done, half finished. Now it asks for the call again, up to three times in a row, and a line on the screen says so. This holds in chats and in `--run`.
- **`--run` goes on when the model only says what it does next.** Chats already did ("Now update docs/config.md:").
- **An unseen character before the answer is gone.** Two of SubRouter's DeepSeek sellers put a zero-width space before every answer. It stood in the answer and went back to the model with every call.

How it knows: the text breaks off inside a tool call's tag, or it is far shorter than what was billed (under 1.5 bytes a token; whole answers have 2.4 and more). The second counts only where every earlier answer
in the conversation had its length, because GPT and Muse Ember bill reasoning they do not show. If the model replies that there was no call, the answer stands and tazuna stops suspecting that route.

Found in the Harness Leaderboard run of 2026-12-24: GLM-5.3 Flash on Mortera, 12 of tazuna's 137 runs ended on a lost call.

**Measured, 2026-12-25**, the new rules over 2,184 recorded endings of the own loop: in the GLM runs they step in at 14 of 108 (12 as lost, 2 as announced), in the other 2,076 (DeepSeek, Ernie, GPT and others) never,
so nothing changes there. Against a stand-in provider that loses two calls in a task of three files: 0.16.9 stopped after 2 calls with 1 file and reported success, now all 3 are written in 6 calls. Without losses 4 calls each.
Not run again on the paid benchmark. Not caught: a loss before the route has sent any answer of normal length, if the text does not say what comes next.

Against 0.16.9 on the Mac: binary 9,836,208 to 9,852,736 bytes; start 7.1 and 7.2 ms to 7.6 and 7.1 ms; window memory 9.2 to 9.3 MB, tool server 2.7 to 2.6 MB, within noise.

## 0.16.9 (2026-12-25): the model sees the pictures it reads

What changes for you:

- **Pictures can be read.** When the model opened a PNG, JPEG, GIF or WebP with its `read` tool, it got the file's bytes as up to 30,000 characters of noise and no picture. It then gave
  up, or took the picture apart pixel by pixel in the shell. Now it sees the picture, with Claude and with every model that takes pictures, in the terminal, the app and `--run`. A model
  or route that takes none is told so and what it can do instead. A picture over the size limit is made smaller on a Mac; elsewhere the model is told why it can't be shown.
- **The shell goes on after its folder is gone.** If a command removed the folder the shell stood in, every later command failed with "No such file or directory" and nothing said why.
  The shell now goes back to the project folder and says so. A command meant for the folder that is gone is not run in another one (`rm -rf *`).
- **Pictures don't swell the saved conversation.** Claude's own record of a picture carries its data twice; the recording keeps the line about it and leaves the data out.

Both were found in the Harness Leaderboard run of 2026-12-24: in 4 of 148 tazuna runs 79 commands in all failed in a shell without a folder, 56 of them in one run.

**Measured, 2026-12-25** (bench/harbor, DeepSeek V4.1 Flash 1017 at low effort through SubRouter, Terminal-Bench 2.1, 0.16.6 against 0.16.6 with these changes; pairs where the slow
provider used up a tenth or more of the time limit are left out): on the tasks with pictures, 7 pairs on 4 tasks, 5 passed against 4, 17.1 calls a run against 29.6 (95% -82 to +12%),
$0.0039 against $0.0072 (95% -92 to -8%). The gain is where the picture is the task: code-from-image took 4 and 5 calls against 48 and 34. The shell's message came once in the
115 runs with these changes, and the next command worked. A test picture with two lines of text: Haiku 5.5 read both for $0.0010, where 0.16.1 spent $0.0050 to say it could not; its recording is 17 KB, 103 KB
before the data was left out.

Tested in the same round and not changed: earlier reasoning sent back in its own field and not as text, 43 pairs on 24 tasks: 37 passed against 38, 14.0 calls each.

Against 0.16.8 on the Mac: binary 9,819,664 to 9,836,192 bytes; start 16.1 ms to 15.4 ms (60 runs each, in turns); window memory 9.7 and 9.9 MB to 10.0 and 9.8 MB, tool server 2.7 MB both, within noise. The first turn is
17 input tokens longer (3,217 to 3,234, Haiku 4.5, claude 2.1.357): the sentence on pictures in `read`'s description. The comparison cost $0.46 of model money and about $1 of machines.

## 0.16.8 (2026-12-25): on Windows, `tazuna --run` ends tests that take too long

What changes for you:

- **`tazuna --run` on Windows no longer waits for tests that outran their time limit.** 0.16.7 said so for every system, but it held on macOS and Linux only: on Windows the tests ran on and tazuna
  waited until they were done, also past the two minutes of the new Go check. Chats, in the terminal and in the desktop app, were not affected on any system.

Tested on Windows with a command that takes 30 seconds and a limit of 2: it held the run for all 30, now it ends with everything it started. Nothing else changes.

## 0.16.7 (2026-12-25): in Go, the final check also tests what uses the changed code

What changes for you:

- **Go projects, with a model on an API key or a sign-in: tazuna notices more of what a change breaks.** After a change it ran the tests of the changed packages only, and could say "verified" while
  a package built on them was broken. When those tests pass, it now goes on to the two packages that use the changed ones the most, and sends a failure there back to the model. A test counts only
  if it fails twice and did not fail before the change.
- **It costs time.** About half a minute a check on the large projects below, a few seconds on small ones, never more than two minutes. The tests of Terraform and Gitea take longer than that, so
  there it finds nothing; after two such checks in a project tazuna stops trying until it is started again. In a chat it ends as soon as you send a message. `/verify off` turns the whole check off.
- **Claude's changes are checked as before.** On 99 saved runs it never broke a test the old check had missed.
- **`tazuna --run` no longer waits for tests that outran their time limit** (on Windows from 0.16.8). Only the shell around them was ended, and tazuna waited until the tests themselves were done.

**Measured with a model** (own loop, DeepSeek V4.1 Flash 1214 at high, 34 runs on the two Go tasks where the old check had missed breaks, Hugo and k6): 0 runs ended with a broken test, 6 of 29 did
before. The added packages reported 5 breaks, all five were repaired in the code (one repair also gave a second Hugo test a new error text to expect, as the project's own fix does), and there was no
false alarm. The runs took about 5% longer. The five patches before and after the repair, judged blind by Opus 5.6 at xhigh without test results: 3.2 to 5.5 of 10, each one higher in both passes.
About $1.00 of model money.

**Measured on saved patches** (no model, 85 patches by the own loop on 16 other Go tasks in 9 projects, half of them small ones, half large): no false alarm, and no break found either. Added time: 26 s in
the median, 39 s on average, with two checks at a time on an 8-core machine; 15 ran into the limit (Terraform 6 of 6, Gitea 6 of 6, Telegraf 2 of 6, Prometheus 1). So this is a net for the rare case
(6 of 83 saved runs, all on two tasks), not better work on every task. Chats were not measured, only `--run`.

Against 0.16.6, both built on the same Mac: binary 9,786,576 to 9,819,664 bytes; start 7.60 to 7.59 ms (290 starts each, in turn), window memory 9.2 and 9.7 MB to 9.4 and 9.4 MB, tool server
2.7 MB both. What the model is sent is unchanged as long as nothing breaks.

## 0.16.6 (2026-12-25): a long answer is no longer cut off after 15 minutes

What changes for you:

- **Long answers arrive whole.** An answer that took more than 15 minutes was cut off while it was still coming in, thrown away and asked for again, and you paid for it each time. Now
  it runs on as long as something arrives, for up to an hour. Only a provider that sends nothing at all for 15 minutes is given up on and asked again. This is for models on an API key or
  a sign-in; Claude through the `claude` CLI never had this limit.
- **`--run` can leave a server running.** A task such as "start a web server and leave it running" ended with the server stopped, because tazuna ends what its commands left behind. A
  server the model starts with `nohup` now stays, the model is told so, and the result names what still runs (`left_running`). In the terminal and the app nothing changes.
- **A commit counts as a change in `--run`.** A task that asked for a commit leaves a clean folder, and the model was told twice that it had changed nothing.

Measured against 0.16.5 on the Mac: binary 9,770,048 to 9,786,576 bytes; start 7.6 and 8.1 ms to 7.7 and 7.2 ms, window memory 9.3 and 9.6 MB to 9.2 and 9.0 MB, tool server 2.7 MB
both, all within noise. The first turn of a `--run` is 28 input tokens longer (3,183 to 3,211, Haiku 4.5, claude 2.1.357): the sentence on `nohup`. The time limit was checked in real
time with an answer of 16.5 minutes: 0.16.1 cut it at 902 s and asked again, this one took it whole in 991 s. No paired quality run of old and new.

**Harness Leaderboard, our own run (2026-12-24, bench/harbor):** these changes on 0.16.1, on the 137 tasks of the board's light set (87 Terminal-Bench 2.1, 50 DeepSWE v1.1), one attempt each,
DeepSeek V4.1 Flash 1017 at low effort through SubRouter, beside pi 1.2.0 set up as the board does. Passes that looked the answer up online count as fails, as there (3 of tazuna's, 6 of
pi's), and so do runs that never got an attempt the slow provider did not spoil (4 and 3).

| | Passed | Score | DeepSWE | Terminal-Bench | Calls a task | Cost a task |
|---|---|---|---|---|---|---|
| tazuna | 107 of 137 | 78.1 | 39 of 50 | 68 of 87 | 42 | $0.0059 |
| pi 1.2.0 | 108 of 137 | 79.9 | 42 of 50 | 66 of 87 | 33 | $0.0046 |

12 tasks only tazuna solved, 13 only pi (p = 1): level. Among the board's 25 harnesses that is behind kimi-code (78.7) and opencode (78.6), but one attempt a task leaves the place
anywhere from 1st to 17th, and our pi scores 6.8 points above the board's own pi, so this route is the easier one. Calls and cost are over the 131 tasks with a clean run of both: on
Terminal-Bench tazuna took 33 calls to pi's 19 and twice the cost, on DeepSWE 59 to 54 at about the same cost. About $2.10 of model money and $4.90 of machines.

## 0.16.5 (2026-12-25): a message sent during a reply stands above its answer

What changes for you:

- **The desktop app shows your messages in the right order again.** A message sent from the terminal while Claude works can be taken in at the reply's next step. The desktop app still
  held it back until that reply had ended and drew it under its own answer. Each message after it was then drawn one reply too late as well, marked "Queued" while Claude was already
  working on it, until Claude next went on by itself. Now a message stands where Claude took it in. Conversations this happened to read right when you open them again.
- **A message Claude has taken in no longer comes back in the box** when the app is closed during that reply: it counted as still waiting.

The window kept a rule from before the core said which messages still wait (`queued`, 0.1.228): any message during a reply waits for its end. `messages`, `batchOf`, `standingAt` and
`queued` (desktop/src/lib/fromView.ts) now go by the core's word alone. No Edit on such a message, as before: the reply's files would go back to before both messages. In recordings from
before 0.1.228 a message sent during a reply stands where it was sent, as the terminal shows it. Checked on 60 real conversations, old rule beside new: one differs, the one with such a
message, and no message is lost or doubled. Desktop only, no core metric moves.

## 0.16.4 (2026-12-24): the weekly usage window counts down to the right day

The desktop usage bar read the Claude plan's weekly reset a day early (it showed "4h 11m" for a window that reset the next
evening, "1d 4h"), and showed a different wrong time every day. Claude's `/usage` now writes the reset as "Dec 26, 3am
(Europe/Berlin)", a comma between the date and the time; the bar still looked for the older "Dec 26 at 3am", so the date
did not parse and it counted down to the next day's clock time instead. The 5-hour window hid the same bug, its reset
always being less than a day off. `parseReset` (desktop/src/lib/health.ts) now reads the comma form and the "at" form, so
it is right whichever the installed Claude CLI writes (an older one on one machine is why it looked right there and not on
another).

Desktop-only; no core metric moves. Verified against the real `/usage` text captured on the affected machine: "Dec 26,
3am" now reads as Dec 26, not the next day. `tsc --noEmit` passes.

## 0.16.3 (2026-12-24): the desktop app says when Claude has gone silent

What changes for you:

- **A long wait for Claude is said.** After 30 seconds with nothing coming, the desktop app shows "waiting for Claude, no output for 1 min 5 s", with Stop and Change model beside it.
  It only knew of a call to Claude once the answer had begun, so until then it said "thinking", however long that took. Other providers and the terminal had this already; both now
  also say it when Claude goes on by itself after a background task and its first word does not come.
- **The line under your message no longer goes missing.** If you sent a message while Claude was going on by itself (a background task had ended) and Claude took it in on the way, the
  older reply counted as running for good. Every later wait in that conversation then showed nothing at all, and an old reply further up said "Working". Conversations this happened to
  are right again once the app is updated.
- **The desktop app also gets 0.16.2's change,** which was published for the terminal only: a plain chat that continues an earlier one reads its summary as part of the conversation.

Found on a real conversation: the request went out, Claude's first word came 249 seconds later, and the window stayed empty (the user, 2026-12-24). In the recordings of the last three
weeks, 51 of 11,367 calls to Claude waited longer than 30 seconds with no command or compaction running (0.45%), and that one was the longest; the median is 0.9 seconds. A message was
taken in by a reply Claude had begun by itself once in 778 messages.

Both were played through the whole window on the real core, with a stand-in for `claude` that does the same: 0.16.2's shows no line under the message, this one "thinking" and from
30 seconds on the wait. Nothing the model reads changes. Terminal, Mac build, 0.16.2 → 0.16.3: 9,770,048 bytes both, a recorded session drawn in 7 ms both; startup
6.6 and 7.0 ms, CPU while drawing 1.7% and 1.8%, memory 9.2 and 9.4 MB (one run each, with other work on the machine). 809 Rust tests pass, 7 are ignored. No paid model calls.

## 0.16.2 (2026-12-24): a continued chat reads its summary as this conversation, not as repo background

When a plain chat continues an earlier conversation (the desktop's `@` and "Continue from…", the terminal's `c` in
/resume), the summary tazuna puts in front of your first message is now framed as the earlier part of this conversation,
rather than as background to check against the code. A chat has no tools and no code, so the repo wording ("it is not in
your history… check the code before you rely on it") made the model answer as if the summary were untrusted: asked "you
have context of this chat right?", a local model replied it would "treat that summary as background rather than verified
history" (the user, 2026-12-24). A repo or agent conversation is unchanged — it keeps the wording its benchmarks ran on,
and the `earlier` tool that reads the picked conversation in full.

The new chat wording ends by inviting a look-up when a specific detail matters, which is how a chat already escalates:
the model replies `[[agent]]` and tazuna hands the turn to the agent. No routing or tool change, so no benchmark covers
it and no measured metric moves. Eyeballed on the local model that surfaced it (Nano Heretic): the same question now gets
a plain "yes… I can see the earlier messages included here", and a question needing live data ("the weather this weekend")
still hands over to the agent. 745 Rust tests pass.

## 0.16.1 (2026-12-24): a conversation on your own model server no longer ends because its context is full

What changes for you:

- **Long conversations with your own model go on.** With a server you added (or Ollama, LM Studio, llama.cpp or vLLM on this computer), tazuna did not know how much the model can
  hold, so it never compacted in time. Near the end the reply had no room left and stopped with "The model hit its output token limit". tazuna now reads the size from the server's
  model list when a conversation starts, and compacts before it is full.
- **There is room for the answer.** A quarter of the context stays free for it, 16,384 tokens at most: a 65,536-token model compacts at about 44,000.
- **A reply cut off by a full context is asked again.** tazuna compacts once and sends the same turn again, also where the server does not say its size.
- **The summary keeps the whole conversation.** Its request left out what the last tool had returned, so a server that counts the answer's room with the input refused it, and tazuna
  summarised a shortened copy instead: the model lost what it had read and started over.
- **If it still does not fit, the message says so,** with the numbers: "The model's context is full (65,528 of 65,536 tokens), which left no room for an answer."
- **The share of the context used shows for these models too.**

The size is read from `context_length`, `max_model_len` (vLLM) or `meta.n_ctx` (llama.cpp). A server that is off when the conversation starts is asked once more after its first reply;
one that never answers holds the start for two seconds. Nothing else is sent to it, and no output limit. A reply that reached a real output limit ends as before: such a limit stops at a
round number (4,096, 32,000), a full context does not.

On the user's own model (65,536 tokens, effort low), a task that reads 17 files of 4,600 tokens each and reports a code from each, one run per version:

| | 0.15.0 | 0.16.1 |
|---|---|---|
| result | not done after 3 compactions and 102 s, reading from the first file again each time; stopped | done in 43 s, 17 of 17 right |
| compacts at | 64,841 tokens, when a request is refused | 46,428 |
| requests the server refused | 6 | 0 |

Compacting earlier costs time where a task would just have fitted: 12 files took 66 s with it and 23 s without, all codes right both times.

The same two cores against a stand-in server that counts prompt and reply together, a task of 12 files with 6,100 tokens written per turn:

| server | 0.15.0 | 0.16.1 |
|---|---|---|
| 65,536 tokens, listed, two messages | both end with the error, at turns 10 and 1 | both done, 3 compactions |
| 65,536 tokens, not listed | ends with the error at turn 10 | done, 1 compaction |
| 32,768 tokens, listed, two messages | both end with the error, at turns 5 and 1 | both done, 6 compactions |

Other providers: the summary's room counts the newest tool result there too, and an answer cut off by a full context is asked again; prompt and tools are unchanged. Terminal, Mac build,
0.16.0 → 0.16.1: 9,770,032 → 9,770,048 bytes; startup, CPU while drawing and memory within noise. 808 Rust tests pass, 7 are ignored. The window itself is unchanged. No paid model calls.

## 0.16.0 (2026-12-24): answers in the desktop app show pictures and diagrams, and their tables sort and chart

What changes for you:

- **Pictures stand where the answer names them,** as wide as the column and at most 400 px high, never enlarged. A click opens one large, and the arrows go through the answer's others.
  Until now they were listed under the answer.
- **Diagrams are drawn.** A Mermaid block in an answer becomes a flowchart, sequence, state, class, ER or Gantt diagram in the window's own colours, light and dark. Diagram or Source
  switches between the two, Copy source takes the text along, a click shows it larger. A diagram with a mistake stays text and names the line.
- **Tables sort, copy and turn into bars.** A click on a heading sorts by it, a third click brings the answer's own order back. Under each table: Table or Chart, Copy, Copy as CSV.
- **The agent knows it.** In the desktop app it is told in one sentence that its pictures and diagrams show, and to use them only where seeing says more than reading. That is about 95
  tokens a request, cached.
- **Nothing loads from the web by itself.** A picture from the web is a row with its whole address and Load picture: loading one tells its server that you read the answer, and an
  address can carry out what the agent has read. A diagram is a picture too: nothing in it can run or load.

The terminal app has the same number and works as before. Its answers keep their text.

Does the sentence make a model draw too much? Eight questions about a small shop service, with it and without it, 72 runs, all answered right:

| | without | with the sentence |
|---|---:|---:|
| a diagram helps (a flow, states, a schema): drawn | 0 of 12 | 15 of 15 |
| a chart is asked for: shown in the answer | 0 of 4 | 5 of 5 |
| nothing to draw (yes or no, a place, a fix, a list): drawn all the same | 0 of 16 | 0 of 20 |
| Opus 5.6 at low, cost of a question (24 each) | $0.139 | $0.128 |
| the same without the chart question (21 each) | $0.114 | $0.112 |

48 runs on Opus 5.6 at low and 24 on DeepSeek V4.1 Flash (`bench/drawings`). Without the sentence Opus opened its chart in the browser. The diagrams it wrote were wider than the
samples the layout was made with, so a wide sequence is now drawn closer (1,706 to 885 px between seven parts) and a schema's cells are closer: both stand in the column whole. A
very large one still scrolls sideways.

The desktop app against 0.15.0: ready in 136 ms (134 before) with 6.20 MB of page memory (6.06), medians of 12; the download about 0.4 MB larger. The window's own script 910.6 → 931.2 kB
before gzip; Mermaid's 292 kB and the kinds it draws are read with the first diagram. Terminal, Mac builds, 0.15.0 → 0.16.0: 9,753,504 → 9,770,032 bytes; startup, CPU while animating and
memory within noise.

Checked in Chromium and in WebKit, the Mac app's engine: `desktop/review/rich.cjs`, new, with 107 checks, and the thirteen other area checks; two motion checks fail in WebKit, as on
0.15.2. The interface sweep, whole in both engines: no step that passes on 0.15.2 fails now. The real app was driven on a Mac, not yet on Windows or Linux. 801 Rust tests passed, 7
ignored. Paid runs: the 72 above, $6.40 at API prices on the Claude plan and $0.01.

## 0.15.2 (2026-12-24): desktop only, the model picker stays while you search

What changes for you:

- **The model picker no longer disappears while you type.** With a long model list, one letter could take the picker away, and the model button with it, until you opened another
  conversation. On a list of 5,815 models with Opus 5.6 chosen, i, n, p, r, s and t each did it as the first letter.
- **If the picker ever fails for another reason, it says so.** The button stays, and a small menu in the picker's place has "Open it again". Your model and message are unchanged.
- **The model you are on comes with all its providers in every search that finds it,** also where more than 300 models match.

The terminal app (tazuna 0.15.0) is unchanged.

The picker draws the first 300 matches. The current model's group was made before them and stayed empty where its own rows came later, and drawing a group without a row failed. The
window's guard for its parts then hid the picker and its button without a word. Its rows now come first, and a group of one model on several providers is made from the rows drawn, so
none says "1 providers".

Checked on that list with 43 current models, 1,247 searches: the picker stayed in each, where the build before lost it at the first "n". A letter takes 39 ms (44 before, median of 72).
`review/models.cjs` has two new parts, a list longer than the rows drawn and a picker that fails: 88 checks pass, and the build before fails both parts. Composer (226), navigation (81),
workflows (80) and journeys (66) pass, all in Chromium and in WebKit, the Mac app's engine. The interface sweep, whole in both engines: no step that passes on 0.15.1 fails now. Desktop
JS + CSS, summed per-file gzip: 416,700 → 416,993 bytes. No paid model calls.

## 0.15.1 (2026-12-24): desktop only, Remove and Stop in the sidebar answer a click on a Mac again

What changes for you:

- **Remove works with the mouse again on a Mac.** The trash icon on a conversation asked "Remove?", and a click on Remove only closed the question: the conversation stayed. The same
  went for Stop in "Stop its reply and close?", on a conversation still at work. Enter, and Remove from the row's right-click menu, always worked.
- **A removal that could not be sent says so.** It failed without a word.

The terminal app (tazuna 0.15.0) is unchanged.

The question closes when the focus leaves it (since 0.11.0). WebKit on a Mac, the Mac app's engine, gives a pressed button no focus and takes it off the one that had it, so the question
was gone before the click arrived. A press inside it now moves no focus. No check had clicked these buttons: `desktop/review/navigation.cjs` now does, with Cancel, Undo, Esc, Enter and
a press elsewhere. On 0.15.0 it fails in WebKit; on 0.15.1 it passes in both engines.

Desktop JS + CSS, summed per-file gzip: 415,489 → 415,500 bytes. The interface sweep (`desktop/review/sweep.cjs`) ran before and after in both engines and fails the same known steps
(150 in WebKit, 130 in Chromium); the motion check fails the same two in WebKit. The other area checks pass in both. No paid model calls.

## 0.15.0 (2026-12-24): `--run` starts on Opus 5.6 at low, and the final check understands Rust and Python

What changes for you:

- **`tazuna --run` starts as a session does: on Opus 5.6 at low,** no longer on Opus 5.5 at medium. A script that should stay where it was names it: `--model claude-opus-5-5`,
  which starts at medium and with its Haiku helpers as before. `--effort` picks another level. A repository of 50 files or fewer still starts on Sonnet 5.5, as in a session.
- **Without the Haiku helpers there.** On Opus 5.6 they save nothing and take twice the time. `--boss haiku` brings them back.
- **The final check no longer blames a Rust or Python change for old failures.** Until now only Go was compared with the last commit: with `cargo test` and `pytest`, a test that
  had failed all along was sent back to the agent as its own fault, and it "repaired" tests that had nothing to do with the task. Now a failing test also runs on the last commit, in a
  folder of its own, and is left out if it fails there for the same reason. Then the rest of the suite runs, since `cargo test` and `pytest -x` stop at the first failure.
- **Python tests run in the project's own `.venv`** before the machine's Python and `uv run`.
- **A download that fails is "couldn't run here",** not a failed test: build tools or crates that cargo or uv could not fetch.

JavaScript projects are checked as before, without the comparison.

The final check on Rust and Python, Opus 5.6, runs of `just`, `black` and `bat`:

| | before (4 runs, `just` and `black`) | now (18 runs) |
|---|---:|---:|
| sent back to the agent | 5 times, in all 4 runs | never |
| of these with something to repair | 0 | |
| share of the runs' time and cost | 26% and 11% | |

With a real error put into recorded changes to `just` and `black`, both are sent back, with the right tests named.

Helpers on Opus 5.6 (nine Go tasks at low and at medium, 18 runs, against 54 without): 2% cheaper with each task counted the same, 11% dearer in total, twice the time, GPT-6.3 Astra
+0.32 [-0.33, +1.06], within noise. On the two largest repositories they are 13 to 77% dearer: a helper's prompt grows past 100,000 tokens, where Haiku 5.5 costs five times as much.

Low against medium on Opus 5.6 without helpers, claude CLI 2.1.354, eight tasks in Rust, Python and TypeScript, three runs each:

| | low | medium |
|---|---:|---:|
| runs passing every hidden test | 24 of 24 | 24 of 24 |
| GPT-6.3 Astra | 8.15 | 8.02 |
| cost per run | $0.87 | $1.04 |
| minutes per run | 4.1 | 5.2 |

Two of one task's seven hidden tests asked for something the task does not say and were taken out for both; with them it is 22 and 23 of 24. The old start, Opus 5.5 at medium with helpers,
was not run against the new one.

Checked with a real run on a small Rust project with one test that had failed before: fixed at the first try on Opus 5.6 at low, verified, the old failure named and left alone ($0.06).
Mac builds, 0.14.1 → 0.15.0: 9,720,432 → 9,753,504 bytes; startup, CPU while animating and memory within noise. 800 Rust tests passed, 7 ignored.

## 0.14.1 (2026-12-24): a reopened conversation shows when its replies really ended

What changes for you:

- **Replies in a reopened conversation keep their time.** After an update, a restart or `/resume`, a reply of 11:35am could read 7:44am: the time was worked out from a clock that
  stands still while the computer sleeps, so every sleep since the conversation was opened was missing. Nothing in your conversations was damaged, and those you have show the right
  times as soon as they are opened again. The oldest recordings never held the real time and can still be off.
- **The agent's search of earlier conversations dates messages right too.** The first message after a sleep had the time from before it, so one of this morning could be found under
  yesterday.

Recordings held the wall clock at the start of each model call, and only the cache timer read it. Both now go by it, and a reply's end is recorded with it from this version on, for a
sleep in the middle of a reply. Three real recordings of a night with about 4 hours of sleep: all 29 replies end within a second of the run log's own time, where the last of each
was 3 h 51 min early. Earlier conversations are read once more for the search, the first time it is used in a project.

Prompts and tools are unchanged; no paid model calls. Mac builds, 0.14.0 → 0.14.1: 9,703,920 → 9,720,432 bytes; startup, CPU while animating and memory within noise. 796 Rust tests
passed, 7 ignored.

## 0.14.0 (2026-12-24): automations, messages that send themselves, and large pastes on Windows at once

What changes for you:

- **Automations.** A message that sends itself: once at a time you pick, every hour, day, weekday, week or month, or when your Claude plan's 5 hours start anew. In the
  desktop app it is **Automations** in the sidebar, in the terminal `/automations` or `tazuna automations`. Each run is an ordinary conversation, on the model, rules and
  record of a message typed at that minute, and you can open it and go on with it.
- **You say what it may do while nobody is there:** only read (the default), work in a copy on a branch of its own, edit the folder, or anything. Nothing waits for an
  answer: what it may not do it leaves out, and the run lists it for you.
- **A run that is not worth it costs nothing.** "Only if there are new commits" or a command of yours is checked first, without a model. With the plan's 5 hours or week used
  up, a run waits for the reset instead of spending extra usage.
- **Send later** (the clock beside Attach): this evening, tomorrow morning, when the 5-hour limit resets, or any time. In a conversation the message waits over the box, with
  Send now and Take back.
- **"Run while tazuna is closed" is a switch, and it is off.** On, tazuna gives the system a list of the next times (launchd, a systemd user timer or the Task Scheduler), the
  system starts it for that run alone, and nothing stays running between. Off takes the entry away.
- Results come as one line each: new ones are counted in the sidebar, and "Nothing to report" stays quiet. Runs are not among your conversations until you write in one.
- The agent asks before it sets up, starts or changes an automation, in auto too.
- **A large paste on Windows is there at once.** Windows hands a paste over as single keys, and tazuna took one a frame: 64 KiB ran for over 45 s
  and never got into a message. tazuna now takes what is waiting as one paste, in the message box, the model search and the other fields.
- **`€` and joined emoji** arrive whole when pasted there. Windows sends some characters in a way that dropped them.
- **Auto reads command lines better,** in every session: redirects without a space (`>file`), a command behind `env -u`, `xargs -I`, `timeout -s` or `find -exec`, one named in a variable
  or a setting (`GIT_PAGER=…`, `git -c core.pager=…`), one inside `$(…)` with quotes or a `case`, a script fed to a shell as its input, and what Claude's Monitor tool runs.
  Risky ones among them went through without a question before. None of 23,956 recorded commands is judged differently.

Checked with the official `claude` CLI and Opus 5.6 at low, four runs for $0.14: a brief (12 s, $0.025), a bug found, fixed and committed on its own branch (11 s, $0.055), a
look with nothing to report (10 s, $0.050) and a message going on with the first conversation (4 s, $0.005). Told to write, edit and force push where it may only read, nothing
changed, also in a project whose own Claude settings allow all three. [bench/automations_check.py](bench/automations_check.py) goes through 31 steps with a stand-in model,
for nothing: four processes at once run a due one once, no new commits means no model call, a stop, a copy that goes when nothing came of it. The system's own timers started
runs at the minute on macOS (launchd) and Debian 12 (systemd).

"Only reads" is a list of what is known to change nothing, not of what is known to change something. Read against 23,956 commands agents had run on one machine: 16,667
count as reading alone, and the 2,234 that edited files through a script typed on the command line are left out. 0.03 ms a command.

Nothing sent to a model changed outside these runs; a run's instructions end with about 150 tokens on where it is. Tier 0 (M-series Mac, alternating):

| | 0.13.0 | 0.14.0 |
|---|---:|---:|
| binary | 9,323,568 bytes | 9,703,920 bytes |
| startup to the first frame (120 runs each) | 4.18 ms | 4.15 ms |
| terminal interface, CPU | 2.2% | 2.3% |
| terminal interface, memory | 9.3 MB | 9.3 MB |
| tool server, idle | 2.7 MB | 2.7 MB |
| idle terminal, ten automations and 1,000 runs, CPU per second | 1.8 to 2.0 ms | 1.8 to 2.5 ms |

| Paste on Windows, until it is on screen ([rows](bench/realwork/pc-large-paste-windows.jsonl), [how](bench/PC.md#large-pastes-on-windows-2026-12-24)) | before | now | Claude Code 2.1.355 |
|---|---:|---:|---:|
| 4 KiB (one run) | 2,232 ms | **22 ms** | |
| 64 KiB, own loop / through the Claude CLI (median of 3) | failed | **101 / 110 ms** | 100 ms |
| 1 MiB, own loop / through the Claude CLI (median of 3) | failed | **1,053 / 1,055 ms** | 1,303 ms |

Before: 0.9.0 for the large ones; for 4 KiB 0.11.0 with the Esc fix and 0.13.0's for git and the console. Windows binary 14,538,240 → 14,542,848 bytes. Typing is as
quick as before; macOS and Linux, where the terminal says what is a paste, are unchanged.

## 0.13.0 (2026-12-24): the agent finds your earlier conversations, and old recordings take half the space

What changes for you:

- **"Do you remember yesterday, when we…" works.** The agent can search this project's earlier conversations, whichever provider they ran on, and read any message of them in
  full, with its steps and their output. It looks only when you refer to earlier work, and only on this machine. The desktop shows what it found; a click opens that
  conversation at that message. Off in Settings > General ("Look up earlier conversations") or with `/recall off`. A plain chat finds your other chats, not a project's
  conversations.
- **⌘K's search inside messages** opens a conversation at the message it found, no longer at its end. It also stops listing a conversation because another one in the
  same recording has the words, and no longer finds text that only a helper agent wrote.
- **Recordings older than a week are packed,** about five times smaller and without losing a byte: `X.jsonl` becomes `X.jsonl.gz` once the packed copy was read back and matched.
  It happens once a day in the background, for files of 64 KB and more. Everything opens them as before. **An older tazuna cannot read packed recordings,** so update the terminal and the desktop app together; `gunzip` gives
  the plain file back, and `TAZUNA_PACK=0` keeps them all plain. `tazuna pack-recordings` does it now.
- The line over an answer the agent gave in a chat's place says "needed to look something up" (it said "needs live data or this computer", which an earlier chat is not).
- **A jump to a message** from the side panel's list works from the end of a conversation too.
- Each run's log row names the machine it ran on: a random number in the data folder, sent nowhere.
- **Steady work on Windows takes less than half the CPU,** about as much as Claude Code. Over half of it was git: a turn asked it five
  things, mostly known already, and Git for Windows starts two processes for each. tazuna now keeps what git said while it is still true and
  starts the real git without its launcher. Of the screen's own share, a third was the terminal library, which opened the console for every wait for a key.
- **macOS and Linux** get the kept answers too, and each frame goes to the terminal in one write instead of two. Not measured there yet.

Finding earlier work, nothing picked, against the agent digging through claude's transcripts as it does today ([bench/earlier](bench/earlier/README.md), Opus 5.6 at low,
Claude Code 2.1.357, five cases, 15 runs an arm, four other conversations around the right one):

| | Right | Seconds | Cost per run | Read raw transcripts |
|---|---|---|---|---|
| Digging, as until now | 15 of 15 | 59 (26 to 152) | $0.125 | 15 of 15 |
| With the search | 15 of 15 | 21 (7 to 72) | $0.117 | 0 of 15 |

A question alone takes 7 to 21 s instead of 26 to 152, a change with its check 56 to 72 instead of 81 to 108. The digging arm had it easy: five short transcripts. Where the tool
is not needed, a conversation starts with 11 to 21 tokens more of 21,200. In tazuna's own loop for other providers the tool was checked without a model only.

On a copy of real recordings (6,133 files, 2,019 MB; M-series Mac):

| | 0.12.0 | now |
|---|---:|---:|
| the recordings on disk | 2,019 MB | 1,038 MB |
| packing 693 files, once, in the background | | 59 s, 4.5 MB of memory |
| ⌘K's message search over 20 folders, first ever | 608 ms | 2,108 ms plain, 2,596 ms packed |
| the same, each one after | 397 to 685 ms | 69 to 77 ms |
| the window's core after those searches | 656 MB | 127 MB |
| opening a 58 to 77 MB conversation | 0.09 to 0.66 s | 0.20 to 0.68 s packed |

Every packed file was compared with its original by a second program (693 of 693 the same). The search's digest was compared with a full replay of 237 conversations, 15 of them
over 40 MB: of 2,372 messages, nothing asked or said is missing.

In a plain chat the question goes to the agent, which looks it up: 16 of 16 questions about earlier chats were handed over, 0 of 12 that only sound like it ("Do you remember
the Nokia 3310?"), with the prompt unchanged (Opus 5.6 at low; the questions are in bench/suite/handoff.jsonl).

Tier 0 (M-series Mac, three runs each, alternating; median; finding earlier work and packing alone, without the Windows change below):

| | 0.12.0 | now |
|---|---:|---:|
| binary | 9,124,912 bytes | 9,307,008 bytes |
| startup to the first frame | 6.3 ms | 6.2 ms |
| terminal interface, CPU | 2.1% | 2.2% |
| terminal interface, memory | 9.1 MB | 9.3 MB |
| tool server, idle | 2.6 MB | 2.6 MB |

| Ten minutes, 60 turns, Windows, side by side ([rows](bench/realwork/pc-sustained-git-windows.jsonl)) | before | now | Claude Code 2.1.355 |
|---|---:|---:|---:|
| CPU, own loop (two runs) | 22.7, 21.2 s | **10.2, 8.8 s** | 10.0 s |
| CPU, through the Claude CLI (one run) | 25.3 s | **14.0 s** | |
| Wakeups, own loop | 204,000, 244,000 | **82,000, 81,000** | 77,000 |
| Wakeups, through the Claude CLI | 270,000 | **110,000** | |
| git processes a turn, own loop | 10.8 | **2.1** | |

Before: 0.11.0 with 0.12.0's Esc fix. Now: the same with this change alone. Windows binary 14,471,168 → 14,513,664 bytes. Typing, a paste of
several lines, a resize and a console that disappears behave as before.

## 0.12.0 (2026-12-23): sessions start on Opus 5.6 at low effort, and the final check names what to fix

What changes for you, where you picked nothing:

- **New sessions** in the terminal and the desktop app start on Opus 5.6 at low effort. They started on Opus 5.5 at medium. A model or effort you
  pick still wins: in the picker, with `/effort`, or with `--model` and `--effort`. What the desktop app remembers from your last pick stays as it is.
- **Opus 5.6** starts at low wherever you choose it without a level. It started at medium.
- **A level nobody picked** stays with its model when you switch between Claude's models. A level you picked goes along, as before. After you open a
  conversation again, a level that is its model's own start counts as not picked.
- **Unchanged:** very small projects (up to 50 files) start on Sonnet 5.5, `tazuna --run` without a model on Opus 5.5 at medium with its Haiku workers, which
  were never measured with Opus 5.6. Where your claude does not list Opus 5.6 yet, sessions start on Opus 5.5 at medium.

And what is better:

- **The final check says which tests failed** and shows their own lines, wherever they stand in the output. With a test suite that writes thousands of
  lines the names were cut out, so the agent ran it all again to find them.
- **The final check no longer blames a change for a test that failed before it,** when another test's crash had kept that one from running on the last commit.
- **A pick shows at once (desktop),** and the list of models is there sooner. On a Windows PC a model pick took 414 to 434 ms, now 101 to 116; the list after it
  760 to 787 ms, now 128 to 133.
- **Esc stops a running command on Windows**, with everything it started, on tazuna's own loop and through the Claude CLI. Until now
  the shell ended and what it had started ran on, past tazuna's exit too. The same goes for a command or a check that runs out of
  time, the checks after a reply, and an MCP server with its helpers. Cause: `taskkill /T` follows parent ids, and a program
  that Git Bash starts names a parent that is already gone. Each command now runs in a Windows job, which ends as a whole.
- **Outside a git repository** a reply's end no longer asks git what changed.
- **A cost that comes late** from SubRouter is never booked to another run that ended in the same millisecond.

Opus 5.6 at low against medium, tazuna 0.9.0 without the Haiku workers, Claude Code 2.1.354, blind judge GPT-6.3 Astra (noise ±0.75):

| Tasks | Runs (low / medium) | Hidden checks | Judge | Cost per run | Minutes |
|---|---|---|---|---|---|
| Five very large tasks (200k to 344k of context) | 15 / 15 | all passed / all passed | 7.83 / 7.40 | $3.85 / $4.55 (-15%) | 19.2 / 24.5 |
| Six Go fixes | 12 / 18 | 43 of 48 / 69 of 72 | 6.96 / 7.58 | $1.00 / $1.33 (-25%) | not comparable |
| Eight build and analysis tasks | 24 / 24 | 408 of 408 / 408 of 408 | 8.83 / 8.94 | $0.38 / $0.40 (-6%) | 1.8 / 1.8 |

On the Go fixes low is behind, inside the noise but on both judges: pick medium or higher where a miss costs you more than the tokens.

Against the start until now, Opus 5.5 at medium (0.4.24, the same Go and build tasks, another day): 43 of 48 checks against 63 of 72 on Go, 408 of 408 both on
build and analysis; $1.00 against $0.88 a run on Go (+14%), $0.38 against $0.43 on the others (-12%). About the same work for about the same money. Opus 5.6
passed all of Terraform's checks in one run of two, Opus 5.5 in none of three. The judge's scores come from different days and are not set against each other. Opus 5.5 keeps medium: at low
it lost 1.75 points in one round (0.1.47) and stayed inside the noise in a later one (0.4.24).

The final check, read in 75 recorded runs on the very large tasks: 17 rounds went back to the agent, 16 of them named no failing test, and six had nothing to
repair, at 8 to 27 minutes each. Two recorded Gitea patches were checked again with
the old and the new code, 15 and 16 packages, no model: for a patch that was sent back for nothing the old check still blames `TestGitLFSSSH`, the new one
passes. With a real error put back in, the old one names no test to fix and shows the names of passing ones; the new one says "Fix
TestWebSearchRepoCommitStatus" and shows its lines.
Not solved: a test that needs a file git ignores, such as a program built beside it, fails on the last commit for that reason alone, and a real error in it reads as "not yours".

| Esc while a command runs, Windows ([rows](bench/realwork/pc-external-stop-windows.jsonl)) | 0.9.0 | now |
|---|---:|---:|
| command and its child gone, own loop | 0 of 3 | 3 of 3, 55-59 ms |
| command and its child gone, Claude CLI | 0 of 3 | 3 of 3, 58-62 ms |

The two tests for this ran on macOS and Linux only; they run on Windows now, with one more for the checks.

Before → now, Mac arm64, in turn, 24 starts each: to the first screen 172 → 171 ms (paired +0.7; the test terminal leaves tazuna's opening question unanswered, which
takes 150 of them). CLI 9,108,384 → 9,124,912 bytes. 753 Rust tests passed, 6 ignored. Of what the model reads, only the final check's message changed.

## 0.11.0 (2026-12-23): one conversation in the terminal and the desktop app, what breaks off can be picked up, and a long one stays quick

What changes for you, first where something you do now means something else:

- **Esc** stops everything a reply had planned, not only the step at work, and a run's checks too. "go on" after it goes on: the model remembers
  what it was doing.
- **`/exit`, `/quit`, `exit` and `quit`** on their own leave tazuna.
- **`tazuna --run`** stays with the model you gave it. It no longer goes on to Claude Opus when that model fails or changes no file, unless you
  add `--escalate claude-opus-5-5`.
- **`tazuna --resume ID`** goes to that conversation's folder, and `tazuna -c` opens a conversation of several sittings whole.
- **Auto-compact on Claude** summarizes earlier than without a setting, as its percentage says. It summarized later.
- **In the terminal's lists** a click marks a row, a second one takes it, a click outside closes the list. In its message box, Option (Ctrl on
  Linux and Windows) with an arrow or ⌫ goes by words, and Ctrl+V pastes text too.
- **In the desktop app's terminal on Windows** Ctrl+C copies when text is selected, and Ctrl+V pastes.
- **Folders in the sidebar** are in order of name and no longer move when you open a conversation. Clicking elsewhere while you rename keeps the
  new name; Esc drops it.
- **The desktop app needs macOS 13.3** and says so. On an older one it stayed blank.

And what is better:

- **One conversation in both:** open in the terminal and in the desktop app, what you send in one shows in the other. `/desktop` opens the one you
  are in there.
- **Nothing lost:** a run that breaks off can be picked up. A message without an answer is back in the box when you come back.
- **A stop, a wait and an error say what they are:** when Claude is overloaded or limits you, tazuna says so and counts down to the next try. A
  reply that fails says why in words and what helps, in the desktop app with a button that opens the right setting.
- **One report at a run's end:** every file it changed, how the checks went, what the rounds that fixed them came to. A run whose checks still fail no
  longer reads "✓ done". What a run on SubRouter cost comes from your account there, a few seconds after the reply; the figure was the lowest possible one.
- **Models:** a search shows one model's providers together, with effort levels and prices, in the desktop app and in `/model`. An effort you choose stays
  with that model on that provider. Nine models that cost money were listed as free: they no longer are. A key is checked with its provider before it
  is kept, and can be removed.
- **Conversations:** a right click pins one to the top of the sidebar, `p` in `/resume` does the same, and search finds every one by its name, however old.
- **Review (desktop)** says what is staged, takes a revert back with Undo, and never writes over a file that changed since you opened it. Comments
  stay with their line when the file changes.
- **Questions:** a long command is shown whole before you answer. No key answers a question that something covers.
- **Settings (desktop)** says "Saved" only for what was saved, and why where it wasn't. ⌘+, ⌘- and ⌘0 (Ctrl elsewhere) change the text size.
- **Reading in the terminal:** what you scrolled up to read stays where it is, a click on "ran 8 tools" opens all eight, a table too wide for the
  screen becomes a block for each row. Cockpit (Ctrl+T) is one column of figures that are whole at every size.
- **Images and pastes in the terminal:** a pasted image is one short name, a long paste says how much of it isn't on screen, and an image too large for a
  provider is made smaller on a Mac.
- **A first start** with nothing set up says so and names the ways to a model.
- **Long conversations** take about as much of the processor as short ones, and rows, closing panels and the end of a reply no longer jump.

All of it:

- **Pinned (desktop):** pinned conversations keep their place while they work, over a restart, and when their folder is
  no longer listed. One that needs an answer still goes up to Needs you.
- **Menus (desktop):** conversations that work or wait have their menu too: Pin, Rename and Close. A folder's has
  **Remove from the list**, with Undo; nothing on disk is touched. A letter goes to the item that starts with it. The
  web page's own menu, with its Reload, no longer opens over the app; on text, links and images it still does.
- **Projects (desktop):** Undo after deleting or moving a project brings back all its conversations. It brought back
  only those the sidebar was showing, 15 of 35 in our check. A project can't be given a name that is taken, or be moved
  onto one: the two became one, with no way back.
- **Folders (desktop):** up to 100 stay in the list (it was 12). A folder inside another comes right after it. The same folder
  opened by two paths is listed once. What you unfolded is still unfolded after a restart.
- **Search:** it goes through every conversation and all of what was said, and finds the names you gave. It read the
  newest 60 of a folder and the start of each.
- **Keyboard (desktop):** Tab passes the whole list in one step. ↑ and ↓ move in it, ← and → fold and unfold, Home and
  End go to its ends.
- **Dragging (desktop):** the list scrolls when you hold a conversation at its top or bottom, and a folded folder opens
  when you hold it there. Only places it can go to answer the pointer.
- **Several windows at once:** pins, names, moves and projects changed in the same moment, in the window and the
  terminal, are all kept. Only the last one was. The window reads the list again when you come back to it.
- **Removed (desktop):** all removed conversations can be put back, not only the newest 30.
- **Prices that were wrong:** SubRouter's models with many providers show the lowest price as "from 0.12 / – / 0.37".
  Four of them read "free" because one provider behind them stated no price per token. OpenRouter's routers, such as
  Auto, say "varies"; five of them read "free".
- **Prices that change:** a pin says "was 1.4 / 4.4", input and output, beside its new price, once. A conversation
  that is open counts its next turns at the new price and says so when it moved by a tenth or more; it counted on at
  the old one until it was restarted. The question before a paid model comes again when it costs over half more than
  you said yes to.
- **Comparing (desktop):** "Compare 4 providers" beside the current model lists where else it runs. "Compare on a
  task…" beside your pins starts a try with up to four of them, each named with its provider and the effort it runs
  at. No row is called best or cheapest: the prices are there, and a provider may run its own version of a model.
- **Pins (desktop):** a pin whose key is gone, or whose model the provider dropped, stays and says why. It
  disappeared. Up to 12 can be pinned, and all of them show; six did.
- **A steady list (desktop):** new model lists no longer move the rows while you choose. Prices change in place, a
  model that has gone says so and can't be picked, and new ones wait behind "Show 3 new".
- **Offline:** a list that can't be renewed says how old it is, why, and has "Try again". It read as ready. A button
  beside the search reads all lists again. They are compressed on the way now (980 → 90 KB, 2 MB → 210 KB), as two of
  them timed out on a slow line.
- **Effort:** a model starts at the level you last chose for it at that provider, over a restart too. Where a provider
  doesn't have the level in use, it is the nearest one that thinks; some started with thinking off.
- **Not coding models:** Mortera's two speech-to-text models are no longer listed.
- **What changed, in Review (desktop):** a renamed file is one file, with only the lines that differ; it was one deleted
  and one new. A binary file says its size before and after, and a file that became executable, is empty or is a link
  says so; those were blank. Every word that changed in a line is marked, not only a single stretch of it. Names with
  accents or quotes read as they are.
- **Staged (desktop):** Review says what the next commit holds, for each file and piece, with **Unstage**. Nothing showed
  it before, and a piece you staged and then reverted stayed in the next commit.
- **Revert (desktop):** has Undo, in its message and with ⌘Z or Ctrl+Z. If the file changed since Review showed it,
  nothing is written; you are told, and see it as it is now. A binary file can be reverted and staged too. When git
  refuses, a message says why. It was only noted in the conversation behind Review.
- **While the agent works (desktop):** Review reads the files again after its steps, and when you come back to the
  window. The place you were at holds still. **Viewed** is taken back only for the files that changed.
- **Comments (desktop):** a comment follows its line when lines above it change. If the line itself changed, the comment
  is still sent and says so. It disappeared from the page and went out with the old line number. All your comments are
  listed, one click from their place.
- **Find in Review (desktop):** goes through every file, also folded and generated ones, and opens the one it finds.
- **Large changes (desktop):** 20,000 changed lines open at once, and typing a comment beside them no longer lags. Lock files
  and very long files start folded. Everything after the first 2 MB was missing without a word; now every file is
  listed, and one too big to include opens on its own.
- **A project in a subfolder (desktop):** Stage and Revert work on files outside it, new files there are listed, and
  Undo and Redo of a turn work. They did nothing, or said that the file had changed.
- **Your git settings (desktop):** an external diff tool or `color.ui = always` made Review say "No changes", and two others
  broke Stage. Review no longer depends on them. In a folder without git it says so.
- **Branch (desktop):** new files that git doesn't know yet are in it too.
- **Questions (desktop):** with Review open, a "y" typed there allowed a command that waited behind it, unseen; so it did
  under Settings, Usage, the palette and the shortcuts when nothing had the keyboard. A key now answers only a question
  you can see. In Review it stands under the diff, with its buttons; over anything else a message says that tazuna is
  waiting, with **Show**. In a narrow window the Conversations button has a dot when another conversation needs you.
- **While you are elsewhere (desktop):** a conversation that finished has **New** on its row until you open it, one that
  could not has **Failed**. The notification of a failed reply says so, with the reason; it said "tazuna is done". One you
  stopped yourself says nothing, and one whose process went says that too.
- **A terminal that ends (desktop):** one that was killed, or was over as it started (a startup file with a mistake), stays
  with what it wrote and says why. It vanished. `exit` closes it as before, and the keyboard goes to the next one.
- **Force stop (desktop):** a program still running three seconds after Stop can be ended at once. Closing the terminal was
  the only way. Not on Windows, which doesn't say what runs.
- **A folder that is gone (desktop):** "+" says so. With another terminal open it did nothing.
- **Colours in the terminal (desktop):** whatever colour a program picks can be read, in light and dark: pale yellow on
  paper was 1.1:1, and is 4.5:1. Text a program itself dims stays fainter.
- **Copy and paste in the terminal (desktop):** Paste in its menu ran the first of several lines at once; the shell now
  waits for Enter. A clipboard that can't be read is said.
- **Links and search in the terminal (desktop):** a link longer than the panel is wide opened cut off, on another page.
  Find sees words over the end of a line. 5,000 lines are kept, not 1,000.
- **Many terminals (desktop):** three or more are told apart by their number, also in the narrowest panel, and the row
  fades where it goes on. They shrank to slivers with one name. A new terminal starts at the panel's width; it began
  with a stray "%" and empty lines.
- **Pull requests (desktop):** the checks that failed come first, then cancelled and running ones, the rest folded; they
  stood in GitHub's order, a failed one of forty anywhere among them. A cancelled check is no longer a failed one. While
  checks run, they are asked for again every half minute where you can see them, and when you come back to the window.
  Without a network the last answer stays and says so; the section vanished.
- **Subagents (desktop):** Back returns to the same row, the list where it was. The transcript's Stop says "Stopping…".
- **Saved, or not (desktop):** a spending cap, a project hook or another setting that couldn't be written said "Saved" and was
  not. Now it says "Not saved", with the file and the reason, and what you typed stays. Closing Settings with something typed
  and not saved says so, with **Back to Settings**; a key you typed is never kept.
- **Your hand-written files:** a slip in `hooks.json`, such as a comma too many, is said and the file left alone. Setting
  one project's hook wiped every other project's, and a file of another shape ended the conversation's process. The same
  slip in `mcp.json` read as "No servers yet", and in `keys.json` as no key at all, without a word.
- **Keys:** a key goes to its provider's own free list of models first; a clear no means it isn't saved and the one before
  stays. An address, or text with spaces, is refused. It said "Key saved" to anything. If nobody answers, the key is saved
  and that is said. The same in the window and with `/login` in the terminal.
- **Remove a key:** in the window under Change key, in the terminal with Ctrl+X in `/login`, each after a question. Its provider no
  longer sees your code unless another key uses the same address. There was no way to do it in either.
- **MCP servers:** a path in quotes stays one argument ("/Users/me/My Files"); it was cut at the space. In the window a
  removed server comes back with Undo, its login too, and adding one under a name that is taken says what is lost first.
- **Plugins (desktop):** a plugin that can't be enabled says why; nothing happened. Its code shows at once, not after a
  trial run of up to five seconds. A removed one comes back with Undo.
- **Safe mode (desktop):** asks first when a conversation is working, since the window reloads. Those conversations used to
  go on without a window, and could go on spending; they are ended now.
- **Settings at the start (desktop):** opened before the conversation was ready, it read "Loading…" for good. It fills in by
  itself, says why when it can't, and the shortcut, plugins, safe mode and updates are there in any case.
- **Data policy (desktop):** it names the providers that may see your code, and says that "Any provider" is for this
  conversation only.
- **Spending cap (desktop):** Enter saves it. "$5" and "1,50" are understood, "1,500" is refused. It says when the cap is
  reached.
- **Auto-compact (desktop):** a percentage you wrote in its file yourself, such as 65, shows as chosen. None did.
- **Global shortcut (desktop):** one that isn't valid says how to write it, and the one before goes on working. It was off
  until the next start.
- **Usage dates (desktop):** typing a start past the end no longer moves the end with it; it says so and waits. Very large
  token counts read "89.0 T", not "89001.0 B".
- **Messages (desktop):** "Removed… Undo" and the like show under Settings, not on its rows, and at the foot of the start
  page, not on its "Today" line.
- **Sidebar rows (desktop):** when several conversations change within a moment, each row goes on from where it is. They were
  thrown to their end and back, up to 34 px in one frame. In a list you had scrolled, every row slid 38 px for nothing.
  Headings move with their rows, and the conversation that changed goes over the ones it passes.
- **The end of a reply (desktop):** the last words glide up as the receipt opens; they jumped 34 px. The receipt, and a
  reply's error, no longer appear from one frame to the next. Reading further up, nothing moves, as before.
- **What closes (desktop):** messages, the side chat and the arrow back to the end fade out; they were cut off. The work
  panel keeps what is in it while it slides shut; it emptied at once and an empty column slid.
- **Copy buttons (desktop):** all eight say "Copied" the same way, keep their width, and say so when the clipboard refuses;
  five did nothing. Pressed twice, the second "Copied" stays its full time. Screen readers hear it.
- **A step that waits for your answer (desktop)** shows a still dot. It turned as if it ran.
- **Less work for nothing (desktop):** behind Settings or any other dialog nothing is animated. The clock of Claude's cache
  was read every second, for as long as the window was open; now every 15 seconds, and no more once the cache is cold.
- **Screen readers and copying (desktop):** two items with a thin line between them were read, and pasted, as one
  word.
- **A first start (terminal):** with nothing set up the header says "no model yet"; it named a Claude model, its effort and
  a cost on a machine without Claude. The welcome names three ways to a model: Claude on your subscription, a sign-in or a
  key with `/login`, LM Studio or Ollama on this computer. A key that is set in your shell is named, and `/login` opens on
  its provider. With a key saved and no model chosen it says which provider is ready; tazuna still never picks a paid model
  on its own.
- **A message no model can take yet (terminal)** stays in the box, and the list that helps opens: `/login`, or `/model` once
  a provider is ready. It was refused and gone. A `!` command waits too, and is not run before that. If a model is ready by
  the time you press Enter, the message goes.
- **What becomes ready while tazuna is open (terminal)** is noticed when you come back to it: Claude installed or signed in,
  or a local model server started. It took a restart.
- **From a key to its model (terminal):** a saved key opens `/model` on its provider. Enter on a model without a key opens
  that provider's page, and Esc goes back to the list with your search; it asked for an effort first, then refused.
  `/model` opens on a provider that can run, not on the first one that lists the same model.
- **Small and plain (terminal):** at 40 columns the status no longer pushes the prompt out of the message box. In a folder
  without a project, a chat no longer says that edits ask first, which was not so there. The mark stands on the column's edge.
- **All of a command before you allow it:** a question showed about six rows of a script in the terminal, and 400 characters in
  the window. What came after was never on screen, in one of our checks a line that deletes a folder. In the terminal the whole
  command now stands above the question, its end right over it, also when a subagent asks; the question says that it goes on.
  In the window it is there line by line, with the number of lines to scroll through. After reading with PgUp or PgDn, `y` or
  `n` answers at once; it went into the message box.
- **Reading while a reply goes on (terminal):** scrolled up, the text ran away under your eyes, 28 paragraphs in three seconds.
  It stands still, and the mark at the bottom counts what came since. The step you click keeps its place too, and so does what
  you read when you switch designs or open all steps. PgUp and PgDn move by what is on screen, not by 15 rows, which skipped lines in
  a small terminal.
- **Steps (terminal):** a click on "ran 8 tools" opens all of them; it opened the first. A command of several lines says how many
  more there are, and shows them when it is open; only its first line could be seen. A click shows up to 400 rows of an output, and
  with everything open (Ctrl+O) each says how many are left out after 20.
- **Tables (terminal):** one whose columns don't fit is a block for each row, name beside value, when words would be cut. Columns
  are centred or set right as the table says, `|` inside code and line breaks in a cell are read as such.
- **Lists, quotes and code (terminal):** what belongs to an item stands under it, code too. A quote can hold a list or another
  quote. A code block that holds code blocks stays one, and `/copy code` takes it whole. Bold with italic, `_italic_`, addresses
  with brackets, pictures and marks behind a backslash no longer leave their signs in the text.
- **`/diff` (terminal):** an external diff tool or forced colours in your git settings took the place of the changes, and from a
  folder in the project every file read "binary file or no text diff". It shows the changes in each case. A renamed file is one file, with
  the lines that differ. New, deleted, renamed and binary files say so, names with accents read as they are, and `o` opens
  the right file from a subfolder. There, a second edit of a file that had already changed is noticed too.
- **The cursor (terminal):** the terminal's own cursor rests where you type. It stood wherever the last character was drawn, which
  is where Chinese, Japanese and Korean input opens its window and what a screen magnifier follows. A screen that stands still sends
  nothing to the terminal; it sent 6 bytes a second.
- **Cockpit (terminal):** its six boxes are one column with a rule over each part, and the rule over the context fills as the
  context does. The cost comes second. A part appears below the others once it has something to show, so nothing above it
  moves; an empty conversation showed rows of zeros and "none yet". A model on your own computer says so; it read "no
  balance it reports".
- **Short and wide windows (terminal):** from 26 rows on, every figure in Cockpit is there and whole. Rows disappeared, and
  numbers lost their end: "last 1" for 100%, "avg 1.8" for 1.8 minutes. The chart and the long lists give way, and the lists
  say what is left out. A click on "+6 more" lists every tool with its calls, failures and times. A wide window gives the
  figures up to 56 columns; it was always 38.
- **Cache misses (terminal):** while a call ran, Cockpit said "1 miss", and it kept saying so if you stopped the call. A
  compaction and `/clear` counted as misses too. Only a cache that was really lost counts now. The run log follows the same
  rule, so it counts fewer from now on.
- **How long a step took:** the time began when the model started to write the call. It begins when the call is complete, in
  the terminal and in the window. In one of our recordings, 15 commands that ran for 33 seconds read 60.
- **Going on with a conversation (terminal):** `tazuna -c` and `--resume` show all of a conversation that had several
  sittings, as `/resume` did; they showed the last one, with its cost alone. The elapsed time goes on from the earlier
  sittings and the files changed in them are listed. It began at 00:01 with "no file changed yet".
- **Large counts (terminal)** change their unit where they round up: "1.00M", not "1000.0k".
- **The mouse in lists (terminal):** in `/model`, `/effort`, `/login`, `/resume` and `/rewind` the row under the mouse is tinted, a
  click marks it, a click on the marked one takes it, and the wheel moves the list it is over. Clicks did nothing. In `/rewind` only
  Enter goes back, as that drops messages. A page where you type a key stays open when you click beside it.
- **One model, several providers (terminal):** a search in `/model` shows them under the model's name, each named, those you can use
  now first, each with its price. The marked one's effort levels are under the list; they showed only after Enter.
- **`/model` in a small window (terminal):** under 70 columns it shows the providers or the models, not a list the keys moved
  in while another was on screen. At least half its height is rows; a search with 191 hits showed one.
- **Before you confirm (terminal):** the effort step shows all of what a switch costs. At 60 columns it broke off before the price.
  `/login`'s page always says who will see your code; short windows cut that.
- **`/resume` (terminal):** pinned conversations come first, then each project's, then the rest. `p` pins one, or takes the pin
  back, for the window too. The key that removes a conversation is named; it wasn't, at any width. The wheel no longer moves the
  list while you type a name, which gave that name to another conversation.
- **Long searches (terminal)** show their end, where you type, not their start. What you paste goes into the field you are in.
- **Moving by words (terminal):** Option with an arrow, ⌫ or Delete goes by words (Ctrl on Linux and Windows). In macOS's
  own Terminal, Option+← typed a "b"; elsewhere it moved by one letter. Ctrl+Home and Ctrl+End, or Cmd with an arrow where
  the terminal passes it on, go to the start and end of the message.
- **Keys that typed letters (terminal):** Cmd+S no longer types an "s". Ctrl with a letter works on Russian and Greek
  layouts too, where Ctrl+C stopped nothing in Ghostty and kitty. On Windows, "@", "{" and "€", typed with AltGr, arrive.
- **Long pastes (terminal):** the box says how much of a message it isn't showing, above and below, and that Ctrl+G opens
  your editor. Once sent, a long message shows its first six lines and its last two, so a question under a pasted log can be read. It
  showed the first eight. Tabs keep their width, and colour codes stay out.
- **Pasted over several lines, on Windows (terminal):** where the terminal hands a paste over as typed keys, its line breaks
  no longer send the first line.
- **Images (terminal):** a pasted image is `image-1-1280x800.png` in the box and in the conversation, not three rows of a
  temporary path, and one ⌫ takes it out; it took one letter of the path, and the image was silently not sent.
  Ctrl+V pastes text when there is no image. You can type on while the clipboard is read; the whole screen stood still.
- **Images that are too large (both):** on a Mac, one of over 3.9 MB is made smaller first, and HEIC, TIFF and BMP are
  converted. An image that can't be sent is said, with why. It went as its path and nobody was told.
- **`/vim` (terminal):** the block stands on the letter that `x` would take, and the mode has its own place in the status.
  Counts (`3w`, `2dd`), `u`, `p`, `f` and `t`, `iw` and `aw`, `gg` and `G`, `O`, and `d`, `c` and `y` with any of the moves.
  `cw` leaves the space after the word. No command splits an accented letter or an emoji, and words in Japanese, Chinese
  and Hindi are words. Once a message is sent, the next one starts by typing.
- **Esc stops what comes next, too (both, tazuna's own models):** no further step of a reply starts after a stop. When a model
  had asked for three steps at once, Esc ended the first and the other two still ran: a file was written two seconds later.
- **"Go on" after a stop (both, tazuna's own models):** the model still knows your message and the steps it had taken, and that
  you stopped it there. The whole turn was gone from its memory, so "go on" reached a model that knew of nothing.
- **When Claude can't answer (both):** Claude Code tries again up to ten times, over minutes, and tazuna said "thinking" all
  along. It now says what is wrong (overloaded, rate limited, no answer, sign-in refused, your plan's limit reached), which try
  it is of how many, when the next one comes and how long it has been failing.
- **Answers that break off (both):** the half that came goes when the answer starts over; it stood above the whole one. On
  tazuna's own models, an answer whose connection closed halfway is asked for again. It read "✓ Done".
- **Long waits (terminal):** after half a minute without a word, the working line says "no output for 45 s". The line and its
  clock stayed away exactly then, when a provider only said it was still there.
- **Messages sent while Claude works (terminal):** they wait at the bottom until Claude takes them, and then stand where it did.
  They stood as sent at once, pages above their answer. If Claude ends before that, they come back to the box.
- **Several questions at once (both):** the terminal says how many more wait and that Ctrl+C stops all of them, and both say
  which agent asks. **a** (always) answers the ones waiting that it covers. The line after an answer names the command. A
  question that Claude takes back goes away.
- **Steps (terminal):** the working line names the command that runs, not "thinking", and how many wait behind it. A stopped
  step says so and no longer spins under "■ Stopped".
- **Changes and checks in one place (both):** the line under an answer names every file the run changed, with its lines, also those
  a command wrote; only the edit tools' were there. tazuna's own checks say "checks passed" or "checks failed" with the command and
  the time. When a failure went back to be fixed, the last check says what all of it came to: the files, the fix rounds, the cost and
  the time. The window shows the check on the change card, a failure's output one click away; it was only in the side panel.
- **Checks that still fail (both):** the terminal's status says "✗ checks fail"; it said a green "✓ done". A conversation in the
  background says "Checks fail" in the sidebar and in its notification.
- **Esc during the checks (both):** they stop at once, with everything they had started. They ran on, up to ten minutes, and so they
  did after you left. A check that takes too long now ends whole as well.
- **What SubRouter charged (both):** SubRouter answers with whichever of a model's providers it picks, and doesn't say which. tazuna
  counted the cheapest, and the dearest costs a median of 11 times that. It now reads what your account used before and after a run and
  shows that, as "≈" or "about". Where that can't be told, the cost says "≥" or "at least". The spend cap goes by the account
  too. The reading is free and uses the key you already have there. Nothing waits for it: a reply ends at once with "≥", and "≈" follows
  about ten seconds later, as SubRouter books a call up to five seconds after it. `--run` waits for it, since its one line says the cost.
- **Today's spend and SubRouter's balance (both)** are read again once a run is booked. They were read at its end, without its last calls.
- **SubRouter without `--price` (terminal):** a run there starts at the lowest listed price. It ended after six seconds on "without a price".
- **A question answered as a chat (both)** counts in today's spend and towards your spend cap. The run log had it at $0.
- **At your spend cap (both):** a run that reaches it says so and where to raise it. It said "$1.20 spent", what had been left of the
  cap, and the window called it a provider's failure.
- **One conversation in two windows (both):** what you send in one, terminal or desktop app, shows in the other within about a second of its
  end, with "The last message came in from another window", and the next message goes on from there. Each window had its own copy, so a message sent from
  the one left behind went out without the newer turns, and on tazuna's own loop they were then lost to both.
- **While the other one works (both):** the conversation says "at work in another window", and a message sent meanwhile goes back into the box
  with the reason. If you are scrolled up or in a list, what comes in waits until you are done reading.
- **`/desktop` (terminal):** opens this conversation in the desktop app, in its folder and mode, or a new one there on your model if
  nothing was sent yet. It only brought the app to the front, and before the first message it wasn't known as a command at all.
- **Open conversation in CLI (desktop):** goes on in the mode and on the model you have here, also when you picked it after the last message.
- **`tazuna --resume ID`** goes to the conversation's own folder and says so. It ran wherever you stood, where Claude
  didn't know the conversation and the own loop changed the wrong files. An unknown ID says how to find one.
- **A model picked after the last message (both)** stays with the conversation: closed and opened again, it was back on the one before.
- **Last here (terminal):** the start screen names this folder's last conversation and when it was, over the line about `tazuna -c`.
- **What a sitting did (terminal):** the line on leaving a continued conversation counts from when you sat down; it counted
  everything since the conversation began. "started on …" is no longer repeated at each time it was continued.
- **Broken off in the middle (both):** when tazuna or the Mac goes down during a long run on tazuna's own loop, the conversation keeps
  every step it had done and "go on" continues there. It was saved only at the run's end, so the model came back knowing nothing. The run
  reads "Cut off", not "Failed".
- **A message without an answer (terminal):** leave while the model keeps you waiting, or lose the connection, and the message is back in the
  box when you open the conversation again. tazuna says so as it closes and as it opens. The desktop app shows Retry.
- **A message that could not be sent (both):** its text is back in the box, with the reason: over the spend cap, a provider that isn't trusted here,
  a `/jira` ticket that can't be read, the router down. In the terminal it was gone; the desktop app put it back without a word.
- **Retry after opening again (both):** sends the message once more, with its images. It said the message can't be sent again.
- **Where you were reading (desktop):** a conversation opens where you left it, also after its process ended or crashed. It jumped to the end.
- **An attached file that is gone (desktop):** the answer says which one went as a path and not as an image. Only the terminal said it.
- **Edited files (both):** a file the agent writes is replaced whole. A full disk or a crash halfway left it empty or cut short.
- **`/exit`, `/quit`, `exit` (terminal):** leave tazuna, as Ctrl+D does. They were unknown, or went to the model as a message.
- **`tazuna --run --resume`** on a conversation another window works on refuses with the reason; both ran and one was lost.
- **Why a reply failed (both):** a refused key, an empty balance, a model that isn't served, a provider that is down and no way to the
  network are said in words, with the provider's own beside them. It was the raw error with its codes ("HTTP 401: … (invalid_api_key,
  invalid_request_error)"). Claude's own refusals too: overloaded, offline, an API account without balance, an organization that takes no API keys.
- **What helps (both):** the desktop app's error has a button for it: **Check its key**, **Sign in again**, **Sign in to Claude** or **Provider
  settings**, open at that provider. The terminal names the key: "/login for its key", "↑ your message again".
- **A message sent before tazuna knew that Claude is signed out (desktop):** has Retry, which works once you are signed in. It had no way on.
- **No model can run yet (desktop):** says so under the message box, with the reason and **Set up a model**.
- **A folder that is gone (desktop):** "This folder is not there any more", with Open another folder and Look again. It said that tazuna
  could not start.
- **Nothing there yet (terminal):** `/usage` and `/resume` say in a sentence what will be there and why it isn't. `/compact`, `/rewind`,
  `/jira` and `/agent` on their own say what is missing; `/agent` went to the model as a message, and `/loop` with a word that is no preset
  started a loop with that word.
- **`tazuna -c`** no longer opens a conversation you took off the list, and says when there is none to continue.
- **tazuna without a terminal** (in a pipe or a script) says that it needs one, and how to run a task without. It crashed with a panic.
- **`/update` without a network** says so. It said "the update failed: io: …" with a system error.
- **A free model on your own server** still reads "free" after `/model`. It read "≈$0".
- **Long conversations (both)** take far less of the processor. While a reply streamed into one of 150 messages the terminal used a quarter of a core,
  and two thirds at 600 messages; it uses 3% in both. The desktop app's part that runs the conversation went from 19 to 1% at 150 messages.
- **Everything opened with Ctrl+O (terminal)** stays quick in a long conversation. At 600 messages tazuna took a whole core and 830 MB.
- **A check that ended with tazuna (both)** reads "checks stopped" when you open the conversation again. It read "checking", its spinner turning.
- **A first edit quicker than git (both)** counts as the run's. A fast model or a slow disk could leave a run with "changed no files": no checks ran,
  and `--run` handed the task to Claude.
- **What a run on SubRouter cost (both)** reads "at least" when your account's figure from before the run came too late. It could say about half.
- **Broken off after some steps (both):** says that the steps are kept and that "go on" continues. Only Retry was offered.
- **"a" in a question (terminal):** says how far it goes, "allow for this session", as the desktop app's button does. It said "always". In a narrow window it still does.
- **"effort" and Enter in the palette (desktop):** keeps the level in use, where the list now starts. It began on the lowest, so Enter took it.
- **Auto-compact on Claude (both):** a percentage you set counts from Claude's default window of 400K tokens, or from the one you set in claude itself.
  It counted from 1M, so 50% summarized after 400K, later than no setting at all (about 367K). Now 50% summarizes between 170K and 190K, 90% between 320K
  and 365K.
- **A reply that thought until its output limit (both, tazuna's own models):** ends the run with the reason and what helps, a lower effort or another model. tazuna sent the
  same request up to three times more, uncounted, and then began again.
- **`--run` keeps your model (terminal):** a run on another provider that failed or changed no file went on to Claude Opus by itself. It now does that only
  with `--escalate MODEL[:EFFORT]`. `--no-escalate` still works and changes nothing.
- **A step and its command on one line (desktop):** in the Windows app a check's title stood a pixel above its command, and so did the words of a step.
- **The conversation's numbers in the status bar (desktop):** with a nearly full context and Claude's cache time both there, a window of 1100 to 1115 px, or 900 to 920, cut the
  last figure off. The cache's share and the context give way a little earlier now.
- **Smaller things (desktop):** the icons on a sidebar row cover the title's end cleanly, and the context reads "920 tokens" where the model's
  limit isn't known; it was a bare number.

Mac arm64 builds, 0.10.1 → this: CLI 8,331,328 → 8,430,528 bytes; desktop JS + CSS, summed per-file gzip at level 9,
376,493 → 382,785 bytes. A made-up log of 10,000 runs in 1,200 conversations and 60 folders, 95 MB of recordings,
medians: the lists of 60 folders 35 → 38 ms (it gave 20 of them before), a search 831 → 57 ms for one old message (not
found before), 833 → 56 ms where nothing matches; memory after all of them 58 → 47 MB. An update of a running answer
costs 1 to 4 ms beside 341 rows, and the sidebar is not drawn again for it, both as before. The model picker on a list
of 4,320 rows: opening 48 → 48 ms in Chromium and 70 → 75 ms in WebKit, a letter typed 16 → 16 and 20 → 24 ms; the
core answers with the list in 129 → 121 ms. 643 Rust tests passed, 5 ignored, and 31 for the desktop shell. A new
check of the sidebar (`desktop/review/navigation.cjs`), 69 in each engine; 0.10.0 passes 24 in Chromium, 25 in WebKit.
A new one of the model picker (`desktop/review/models.cjs`), 74 in each engine; the build before these changes passes
26.

Review, before → now: the core answers for 2,000 new files in 6,981 → 218 ms. 20,000 changed lines are drawn in 550 to
2,067 → 27 to 120 ms (one file or 200, both engines), as 340,000 → 11,000 elements at most. CLI 8,430,528 → 8,496,672 bytes;
desktop JS + CSS 382,785 → 390,254 bytes, by the same count as above. A new check of Review
(`desktop/review/review.cjs`), 98 in each engine; the build before these changes passes 9, as most parts stop at a
button it doesn't have, and it did not get through the one with 20,000 lines. 653 Rust tests passed, 5 ignored, and 31
for the desktop shell.

The work panel, before → now: desktop JS + CSS 390,254 → 394,151 bytes, by the same count; the CLI is unchanged. A flood
in the terminal is drawn as before (a frame each 33 ms, the prompt back 155 → 157 ms after Stop; `seq 1 200000` in
384 → 379 ms). A terminal whose lines are all in use takes 2.3 MB more at 300 px and 4.9 MB at 700 px, an empty one
nothing. A new check (`desktop/review/work.cjs`), 112 in each engine; the build before these changes passes 34, as most
parts stop at a button it doesn't have. 653 Rust tests passed, 5 ignored, and 32 for the desktop shell.

Settings, before → now: CLI 8,496,672 → 8,546,256 bytes; desktop JS + CSS 394,151 → 397,200 bytes, by the same counts. A key is
checked with one free request. A new check (`desktop/review/settings.cjs`), 109 in each engine; the build before these
changes passes 21, as most parts stop at a button it doesn't have. 658 Rust tests passed, 5 ignored, and 34 for the
desktop shell.

Motion, before → now: share of one processor core while a tool runs, Mac arm64: 33.5 → 24.4% in WebKit and 35.3 → 25.8% in
Chromium; with Settings open over it 33.5 → 2.8% and 100.4 → 6.9%. With nothing going on both builds draw no frame and
set no timer. Desktop JS + CSS 397,200 → 398,177 bytes, by the same count; the CLI is unchanged. A new check
(`desktop/review/motion.cjs`), 104 in each engine; the build before these changes passes 50 (WebKit 49), and stops at what it
doesn't have. 658 Rust tests passed, 5 ignored, and 34 for the desktop shell.

The first start, before → now, Mac arm64, 60 starts each in turn: to the first screen 43.5 → 43.8 ms with nothing set up and
23.0 → 22.8 ms with Claude signed in, both within noise; memory by then as before (10.3 and 6.6 MB). CLI
8,546,256 → 8,579,312 bytes; the desktop's own files are unchanged. From Enter to the list that helps 0.2 to 0.3 s. A new check in
a real terminal (`desktop/review/welcome.py`), 96; the build before these changes passes 36. 663 Rust tests passed, 5
ignored, and 34 for the desktop shell.

The transcript, before → now, Mac arm64: laying out a reply of 9,000 characters once, as each frame does while it streams, 477 → 346 µs
for a mix, 230 → 88 µs for plain text and 878 → 356 µs for one table of 200 rows. The whole terminal over a reply that
streams for 8 s: 324 → 323 ms of CPU, 454 → 476 KB sent (its cursor goes back to the box after each frame). To the first
screen 31.5 → 31.4 ms with nothing set up, 16.2 → 16.2 ms with Claude signed in. CLI 8,579,312 → 8,645,424 bytes; desktop JS + CSS
398,177 → 398,379 bytes, by the same count. A new check in a real terminal (`desktop/review/transcript.py`), 94; the build before
these changes passes 15. `work.cjs` has 136 now, 24 of them for the question. 674 Rust tests passed, 6 ignored, and 34 for the desktop shell.

Cockpit, before → now, Mac arm64: 1.69 → 1.30 s of CPU over a minute in which a reply streams. To the first screen 18.0 → 17.7 ms;
with `-c` on a conversation of 400 calls 46.7 → 47.9 ms, both within noise. With `-c` on one of three such sittings 44.9 → 78.0 ms, as all
three are read now, not only the last. CLI 8,645,424 → 8,678,512 bytes; the desktop's own files are unchanged. A new check in a real
terminal (`desktop/review/cockpit.py`), 99, holds the figures against totals it adds up itself; the build before these changes passes
29. 682 Rust tests passed, 6 ignored, and 34 for the desktop shell.

The terminal's lists, before → now, Mac arm64, in turn: to the first screen 16.6 → 16.8 ms (40 starts each). `/model` over some
3,500 rows opens in 82 → 84 ms, a letter typed is on screen after 1.9 → 2.2 ms, an arrow after 4.6 → 4.8 ms, all within
noise; memory with it open 39.6 → 40.7 MB. CLI 8,678,512 → 8,794,208 bytes; the desktop's own files are unchanged. A key is checked
with one free request. A new check in a real terminal (`desktop/review/pickers.py`), 266; the build before these changes
passes 73, as parts of it stop at what that doesn't have. 695 Rust tests passed, 6 ignored, and 34 for the desktop shell.

The message box, before → now, Mac arm64, in turn: to the first screen 14.2 → 14.2 ms (24 starts each); a letter typed is on
screen after 0.4 → 0.4 ms, and under a pasted text of 100 KB after 2.6 to 3.7 → 2.5 to 4.1 ms, all within noise; memory at the start
7.0 → 6.9 MB. CLI 8,794,208 → 8,843,808 bytes; the desktop's own files are unchanged. A new check in a real terminal
(`desktop/review/writing.py`), 129; the build before these changes passes 58. 703 Rust tests passed, 6 ignored.

Working states, before → now, Mac arm64, in turn: to the first screen 15.5 → 15.4 ms (24 starts each); a letter typed is on screen
after 0.4 → 0.3 ms, both within noise; memory at the start 6.8 → 7.0 MB. CLI 8,843,808 → 8,893,376 bytes. A stopped turn that had taken steps now
stays in what the next message sends: its steps cost input again, cached where the provider caches. That is what "go on"
needs; a message stopped before any step costs nothing, as before. A new check in a real terminal (`desktop/review/working.py`), 144; the build before
these changes passes 66. 712 Rust tests passed, 6 ignored.

Receipts, before → now, Mac arm64, in turn: to the first screen 16.8 → 16.4 ms (24 starts each); a letter typed is on screen after
0.42 → 0.41 ms; memory at the start 6.97 → 7.00 MB, all within noise. CLI 8,893,376 → 8,943,024 bytes. A run on SubRouter asks its account
for a figure twice (once more per call while your spend cap could be reached), beside the model's calls. SubRouter's public list on
2026-12-23 has 158 models with several paid providers; the dearest costs a median of 10.8 times the cheapest, 90 times at the 90th
percentile. A new check in a real terminal (`desktop/review/receipts.py`), 44, half a minute; of the 23 the build before these
changes can be asked, it passes 5. 718 Rust tests passed, 6 ignored.

Continuity, before → now, Mac arm64, in turn: to the first screen 16.4 → 16.3 ms (24 starts each); a letter typed is on screen after
0.18 → 0.19 ms; memory at the start 6.97 → 7.11 MB; an open conversation nobody uses, which now looks for news once a second, 0.03 → 0.04% of
a core (3 each, 40 s). CLI 8,943,024 → 8,992,624 bytes. A new check with two real terminals and the app's hand-off files
(`desktop/review/continuity.py`), 40, a quarter of a minute; of the 37 the build before these changes can be asked, it passes 12. 723 Rust tests passed, 6 ignored.

Recovery, before → now, Mac arm64, in turn: to the first screen 16.6 → 16.7 ms (24 starts each); a letter typed is on screen after
0.20 → 0.20 ms; memory at the start 7.05 → 6.91 MB. Saving each step of a run costs about 0.1 ms: 60 steps that write 1.4 MB of history took 226 → 234 ms in all
(6 runs each). CLI 8,992,624 → 9,025,680 bytes. A new check that kills, closes and leaves the real terminal in the middle of a run
(`desktop/review/recovery.py`), 46, a quarter of a minute; the build before these changes passes 20. 725 Rust tests passed, 6 ignored.

Empty and error states, before → now, Mac arm64, in turn: to the first screen 14.2 → 14.2 ms (24 starts each); a letter typed is on screen after
0.41 → 0.41 ms; memory at the start 7.08 → 7.11 MB. CLI 9,025,680 → 9,042,208 bytes. A new check of ten provider errors, nine of claude's, no
network and every command with nothing to show (`desktop/review/states.py`), 73, half a minute; the build before these changes passes 31. 729 Rust
tests passed, 6 ignored.

Long conversations, before → now, Mac arm64, a made-up conversation with a stand-in claude that writes 40 pieces a second, share of one core. Terminal: 1 message
2.8 → 2.4%, 150 messages (1,354 calls) 24 → 2.6%, 600 messages (5,444 calls) 66 → 3.4%; nothing going on 0.2, 1.8 and 6.0% → 0.2, 0.0 and 0.0%. With
everything open: 150 messages 74.5 → 4.5%, 600 messages 97 → 10.5% and 829 → 467 MB. The window's core at 150 messages 18.8 → 1.0% and 83 → 70 MB, its page
at 600 messages about 42 → 37% in WebKit. To the first screen 15.9 → 16.1 ms (paired +0.1) (24 starts each); a letter typed is on screen after 0.41 → 0.41 ms; memory
at the start 7.10 → 7.06 MB. CLI 9,042,208 → 9,058,752 bytes. 735 Rust tests passed, 6 ignored.

SubRouter's figure, two real runs on 2026-12-23 (deepseek-v4.1-flash-1214, 5 and 4 calls, about $0.0002 together): the account answers in 0.3 to
0.9 s in the middle, nine in ten under 2 s, once in 7 s, and books a call up to 5.3 s after it ends. Read at the run's end, as first built, that held
"Done" back by 1.3 s and still missed the last call ($0.000084 of $0.000104, and $0.000064 of $0.000084). Now, against a stand-in as slow as the
slowest seen, "Done" comes 0.1 s after the last reply and the whole figure 8 to 9 s later. A third real run (4 calls) says the same: "≥$0.000030" with the last
reply, 6.5 s later "≈$0.000098", what the account went down by. Before → now, Mac
arm64, in turn, 24 each: to the first screen 15.4 → 15.5 ms (paired +0.1, spread 0.4); a letter typed is on screen after 0.47 → 0.43 ms; memory at the
start 6.80 → 6.95 MB (paired +0.02), all within noise. CLI 9,058,752 → 9,108,368 bytes. `desktop/review/receipts.py` grew from 44 to 68. 741 Rust
tests passed, 6 ignored.

Auto-compact on Claude and the output limit, on scripted local servers with Claude Code 2.1.354: at 50% a conversation was summarized between 400K and 520K tokens,
now between 170K and 190K; at 90% after 400K, now between 320K and 365K; without a setting at about 367K, as before. A reply that thought until its limit went
out again: six calls in 56 s and still going, now one. 745 Rust tests passed, 6 ignored.
No prompt or tool change, except the two notes a stopped turn keeps, so no token or quality run. The three short runs on SubRouter were the only paid model calls.

## 0.10.2 (2026-12-22): desktop only, the two cache shares in Stats say what they are

What changes for you: in the work panel's Stats, the In card now says "96.4% from cache overall", and the card "Cached,
last call" is called "Cached per call". The numbers are the same as before; only the words changed. The terminal app
(tazuna 0.10.1) is unchanged.

The two shares differ by design, and the old words made that look like a bug. The In card's is of all the input tokens, so
a few large calls that missed the cache pull it down. The other card shows the last call's share and the median of the
calls, which those few calls hardly move. Checked on a recorded conversation of 349 calls: 96.4% overall, 99.7% for the
last call, a median of 98.5%, each recomputed from the calls' own token counts.

Desktop JS + CSS, summed per-file gzip: 376,493 → 376,497 bytes. The interface sweep's Stats and Live stats parts
(`desktop/review/sweep.cjs`) ran before and after in both themes: no step that passed before fails now, and the
conversation step now checks both names. No paid model calls.

## 0.10.1 (2026-12-22): the model and effort you pick stay picked

What changes for you: a model or effort you picked no longer resets on its own. With Opus 5.6 at xhigh picked,
conversations kept going back to Opus 5.5 at medium, and switching from Opus 5.5 at xhigh to Opus 5.6 went to medium.

- **Earlier conversations** open on the model and effort they last ran on, in the window (also with 0.10.0's **Reopen**,
  and after a crash) and with `/resume`, `tazuna -c` and `tazuna --resume`. Until now a Claude conversation carried on
  with whatever its new process had started on. If that model is gone from claude's list, it carries on with the default.
  `--model` and `--effort` still win.
- **The effort shown is the one Claude runs at.** After reopening a conversation, the window could say xhigh while Claude
  ran at medium.
- **Switching between Claude's models keeps the effort.** A model without that level gets the next one down (Opus 4.6 has
  no xhigh: high). Switching from a provider's model back to Claude returns to the effort Claude last had there.
- **New conversations in the desktop app** start on the model and effort you last picked, kept apart for chats and
  projects. Claude picks were not kept before, only other models'. An effort picked alone goes with the default model.
- Where you picked nothing, nothing changes: the default model for the repository, at medium. New terminal sessions and
  `tazuna --run` still start there too, unless `--model` or `--effort` says otherwise.

If you had been put back to medium without noticing, expect answers at the effort you chose from now on, with the usage
that goes with it.

How often it happened, in one user's run log: of 187 Claude conversations opened again, 45 fell back to Opus 5.5 at
medium, 37 of them from xhigh. A conversation that carries on with another model also writes its whole cache anew: one short
answer wrote 323k tokens, $2.61 at API prices.

Mac builds, 0.10.0 → 0.10.1: CLI 8,298,304 → 8,331,328 bytes; desktop JS + CSS, summed per-file gzip at level 9, 374,897 →
375,017 bytes; startup, CPU while animating and memory within noise. Prompts and tools are unchanged. 633 Rust tests
passed, 5 ignored, and 31 for the desktop shell. The interface sweep (`desktop/review/sweep.cjs`, Chromium) ran on both
builds, every section in dark and light: no step fails that passed on 0.10.0 (those that already failed there still do),
and both pass the 66 journey checks. No paid model calls.

## 0.10.0 (2026-12-22): keep what you wrote when tazuna is interrupted, clearer controls, and answers that hold still

What changes for you: quit, close the terminal or crash in the middle of a reply, and the conversation is in the list
with what it had written, and what you had queued or typed is back in its box, in order. One exception: text typed in
the terminal and not sent is lost when tazuna is killed outright or the power goes. In the window, buttons and rows
answer a press, switches show on and off by shape as well as colour, and a button that can't be used yet can still be
read. In the window's message box, undo takes back every change, not only typing, and you can paste any files you
copied, not only images. While an answer is written, the page stays on what you are reading, no raw marks show, and
what you copy reads as it does on the page.

- **Queue:** after a reply that failed or was cut off, queued messages wait instead of going into the same failure. On
  desktop they say why; **Send now**, Retry or a new message moves on. In the terminal they return to the box on the own loop;
  on Claude, its own queue goes on as before.
- **Desktop:** when a conversation's tazuna stops, the window says so and offers **Reopen**; sending a message reopens it
  too. A saved conversation with words that never went is marked **Unsent**. Pasted images stay in the order and the
  conversation they were pasted in. The question before a paid model's first message stays with its conversation.
  Typing on while a new conversation's first reply begins keeps your words in order.
- **Terminal:** closing the window stops the agent. The own loop's went on running commands and writing files alone.
  `kill` puts the screen back as it was before tazuna started.
- **Controls (desktop):** the chosen row of every list has the accent on its left edge and keeps its colour under the
  pointer. Rows in menus, the model picker and the `/` and `@` menu are inset and rounded, as in the sidebar. An undone
  turn no longer offers a Diff button that does nothing. "Chat" is no longer cut to "C…" on the start page, the model
  picker's prices line up with their heading, and plan use is easier to see in Usage's chart.
- **Message box (desktop):** undo and redo go step by step through typing, completed names, attachments and recalled
  prompts. Before, undo stopped at a completed file name, and redo could write old words into the message. Files copied
  together are all attached, in order; one that can't be is named. HEIC and TIFF images are sent as PNG on a Mac. Files
  you choose go to the conversation you chose them for, even if you open another one meanwhile. Text dragged over the
  window no longer offers to attach it, and a drop while Settings is open no longer goes into the box behind. A paste
  too big to be kept on disk stays in the box and says so; before, it vanished.
- **Menus (desktop):** the `/` and `@` menu never covers the line you are typing, and closes when you leave the box. A
  second click on a button closes its menu. In a small window the model picker uses the window's height instead of
  showing two rows, and Usage's range menu opens beside its button. ↑ shows the end of a long prompt, where you go on
  typing; prompts over 20,000 characters are no longer kept for ↑.
- **Reading while it writes (desktop):** bold, code, links, lists, tables and formulas appear as they will read, never
  as `**`, `|` or half an address first. Scroll up, by however little, and the page stays there: it no longer moves when
  the reply ends and its steps fold away, when a new message comes in a long conversation, or when you ask for earlier
  messages. Words you select stay selected while the answer goes on. Sending a message takes you to the end.
- **Copying from answers (desktop):** a selection keeps its list numbers, bullets, ticked boxes, table cells and
  formulas (as TeX), with a line between paragraphs and turns. It no longer picks up a code block's "Wrap" and "Copy".
- **What answers can hold (desktop):** matrices, cases, aligned equations, `\binom`, accents, blackboard and script
  letters, and over 150 more TeX commands; a formula with one tazuna doesn't know shows its TeX. Lists and code inside
  quotes, list items with several paragraphs, `_italic_`, and `<br>`, `<kbd>`, `<sub>` and `<sup>` are read. A wide
  formula scrolls by itself instead of pushing the page sideways, and a long code block's Copy stays in view.
- **Files (desktop):** `a.ts:12-20`, `a.ts#L12` and paths such as `app/[id]/page.tsx:12` open the preview too. On a Mac,
  Open in VS Code, Cursor, Windsurf or Zed goes to the line even if you never installed the editor's command. The
  preview offers the editor you last picked under Open in.

Mac arm64 builds: CLI, 0.9.0 → this, 8,281,600 → 8,298,304 bytes; desktop JS + CSS, summed per-file gzip at level 9,
0.9.1 → this, 363,607 → 376,375 bytes (7,949 of them for reading, nearly half of that for formulas). Terminal UI, 0.9.0 →
this, over two runs each: memory 8.6 and 8.7 → 8.9 and 9.2 MB, CPU 2.2 and 2.3 → 2.4 and 2.3%, startup 6 ms on both. 629
Rust tests passed, 5 ignored. 64 interruption checks in Chromium and in WebKit, 29 in the terminal; a new check of
colours and controls (`desktop/review/looks.cjs`), 1,650 in each engine. Kinds of control that answer a press: 51 of 224
→ 196 of 223. A new check of the message box and its menus (`desktop/review/composer.cjs`), 226 in each engine. Work per
key in a draft of 200,000 characters: 13 → 14 ms (WebKit). A new check of reading (`desktop/review/reading.cjs`), 67 in
each engine; the build before passes 29 in Chromium, 27 in WebKit. Work per update of a running answer (at most 20 a
second), WebKit and Chromium: 40,000 characters after 20 turns, 13 → 10 and 9.1 → 6.0 ms; 120,000 alone, 13 → 9 and 8.9 →
5.0 ms; 5,000 alone, 4 → 5 and 2.0 → 1.9 ms.
No prompt, tool or routing change, so no token or quality run. No paid model calls.

## 0.9.1 (2026-12-22): desktop only, Geist for the window on Windows

What changes for you: on Windows the desktop app's interface is set in Geist, bundled with the app, instead of Segoe UI.
Segoe UI has no medium weight, so labels, headings and totals looked like plain text, and on a PC where a tweak replaces
the system font, semibold text was drawn in Segoe UI Black. macOS keeps San Francisco and Linux its own font; answers,
code and the terminal are unchanged. Panels you build yourself can't load the app's fonts, so on Windows they still use
the system font (Geist only where it is installed). The terminal app (tazuna 0.9.0) is unchanged.

Windows build, 0.9.0 → 0.9.1: the font file adds 69,488 bytes (loaded only on Windows); desktop JS + CSS, summed per-file
gzip, 363,266 → 363,369 bytes. On Windows the window's text appeared about 65 ms after its first layout while Geist
loaded (Edge, measured during a test run). The interface sweep (`desktop/review/sweep.cjs`) ran before and after,
with a Linux and a Windows agent: no step that passed before fails now, and a new step checks the font on each system.
No paid model calls.

## 0.9.0 (2026-12-21): a picked conversation can be read in full

What changes for you: when a new conversation starts from an earlier one (`@` or "Continue in a new conversation" in the
window, `c` in the terminal's /resume), the model still gets the same summary, and now also an `earlier` tool that reads
any of that conversation's messages in full: what you wrote, each command with its output, the whole answer, and the
messages the summary left out. The summary stops at about 4,000 tokens, so in a long conversation it drops middle
messages and cuts long answers, and it never had command output. The tool reads only the picked conversation's
recordings on this machine, needs no permission prompt, and is there on both the Claude path and the own loop. A pick in
a conversation already under way still gets the summary alone, because adding a tool there would rebuild its prompt cache.
`TAZUNA_EARLIER_TOOL=off` goes back to the summary alone.

What it costs: about 167 tokens on a pick (the tool's definition and one line after the summary); nothing in a
conversation without one. Measured with bench/earlier: a synthetic 26-message session with facts placed where the summary
loses them, plus four of the user's own long tazuna conversations (12 questions; kept out of the repo). Runs that read
tazuna's recordings from the disk instead are counted apart.

| | Summary alone (0.8.0) | Summary and the tool (0.9.0) |
|---|---|---|
| Synthetic, fact not in the summary: Opus 5.5, SWE 2.1, SWE-2 Flash | 0/23 | 30/30 |
| Synthetic, fact in the summary: Opus 5.5 medium, cost per run (30 runs each) | $0.0593 | $0.0584 |
| Same, SWE 2.1 xhigh (30 runs each, price-weighted tokens) | 9.8k | 10.3k |
| Real conversations, fact in the summary (SWE 2.1) | 8/8 | 8/8 |
| Real conversations, fact not in the summary (SWE 2.1) | 0/16 on its own; 11 by digging through the raw recordings, 6.5 min a run | 16/16, 1.8 min a run |

Where the summary answers, the model rarely used the tool (never on the synthetic session, about once a question on the
real ones), so the cost stays within noise. A pointer instead of the summary (`TAZUNA_EARLIER_TOOL=pointer`) cost half
on Opus but more on SWE 2.1, and on the real conversations it missed 3 of 8 facts the summary holds: it stays opt-in.
624 Rust tests passed, 5 ignored; one fails here as it does on 0.8.0 (a Bash-path test under /private/tmp). Spend: $7.57
API-equivalent on the Claude plan for Opus; the SWE rounds ran on Devin's free models.

## 0.8.0 (2026-12-21): every model your claude offers, and Claude Code updates from tazuna

What changes for you: /model lists the Claude models your installed claude offers instead of a built-in four, so Opus 5.6
and Sonnet 5.6 are there, and later models appear once claude lists them. To keep that list current, tazuna starts claude
briefly when claude has changed, or when /model opens and the list is a day old. It sends no message, so there is no model
call and no usage. tazuna also asks npm once a day for the newest Claude Code. The router's and presets' defaults stay on
Opus and Sonnet 5.5 until a benchmark supports 5.6.

- **Models:** Current models come first (Opus 5.6, Sonnet 5.6, Haiku 5.5, Fable 5.2), then the older ones by family,
  newest first. Each offers the effort levels claude reports for it; Haiku 4.5 has none, so its effort control is hidden.
  When claude can't be asked, the built-in list is the 5.6 one, with Sonnet 5.6 at medium effort by default.
- **Claude Code updates:** On desktop, a notice says when a newer Claude Code is out on your claude's release channel.
  **Update Claude Code** runs `claude update`; **Restart tazuna** then restarts once no reply is running, because open
  conversations keep the claude they started with. **Check for updates** covers Claude Code too. The terminal says when
  one is out and to run `claude update`. `tazuna clis` lists the CLIs tazuna runs (JSON, for the desktop), and
  `tazuna clis update claude` updates one.
- **Terminal 0.7.0 was not published** (GitHub had no macOS runners for it), so `tazuna update` goes from 0.6.0 to 0.8.0
  and brings 0.7.0's changes below.

Windows builds, 0.7.0 → 0.8.0: CLI 12,997,632 → 13,155,840 bytes; desktop JS + CSS, summed per-file gzip at level 9,
362,921 → 363,505 bytes (0.7.0's 361,696 below is the Mac's). 564 Rust tests passed, 5 ignored, on Windows. The reviewed
frontend passed 66 fixture checks each in Chromium and WebKit (`desktop/review/journeys.cjs`). No paid model calls.

## 0.7.0 (2026-12-21): keep your place in Review, protect side drafts and edit whole characters

What changes for you: in the terminal, Left, Right, Backspace and Delete now treat a joined emoji or a letter with
combining accents as one character. On desktop, a second click while a receipt is closing opens it again. Review
remembers viewed files in this window until the diff changes. Use **Next unreviewed** to pick up where you left off.

- **Desktop:** Docking a side chat keeps its draft. Closing asks before discarding it. Search no longer opens stale
  results, and failed searches and diffs offer a way back. The start page, sidebar, command list and approval controls
  are easier to navigate by keyboard and in smaller windows.
- **Models and spending:** Filter by Plan, Loopback or Servers without switching models. A loopback address does not
  guarantee local processing. Invalid server addresses and spending caps get feedback; clearing a cap explicitly says
  **Remove cap**. Receipts distinguish plan value from charges.
- **Reading:** Shell pipelines keep their table cells in both apps. On desktop, wrap individual code blocks without
  changing what gets copied, and see when copying failed.
- **Terminal:** Zen keeps the end of long paths in view. Cockpit gives the transcript more room in short panes.
  Compact receipts keep prices visible, and `/resume` gives names priority over counts.

Mac builds, 0.6.0 → 0.7.0: CLI 8,165,840 → 8,165,872 bytes; desktop JS + CSS, summed per-file gzip at level 9,
358,531 → 361,696 bytes. 614 Rust tests passed, 5 ignored. The reviewed frontend passed 66 fixture checks each
in Chromium and WebKit (`desktop/review/journeys.cjs`). No paid model calls.

## Own loops on a second model, Qwen3.8 Flash, 2026-12-21 (bench only)

tazuna 0.4.27's own loop against OMP, pi, OpenCode and Freehand on Qwen3.8 Flash through the Qwen Cloud coding plan, on
a boxd VM (8 vCPU, 32 GiB, Frankfurt; 6 runs at once) in the bubblewrap jail. Rows and judge files are in
[`bench/realwork/round-qwf1221/`](bench/realwork/round-qwf1221/), and the scripts are `qwf-round.sh` and `qwf-judge.sh`. Medium only: pi's
catalog has no high for this model. Two runs a task (the DeepSeek round had three). The plan's 5,683 credits ran out
before the low level or OpenCode's and Freehand's Go runs could run: a run cost ~13 credits on a shape task (~24 for
OpenCode and Freehand), ~119 on a Go task. Judge: GPT-6.3 Astra xhigh, two passes, one blind pool a task, unfinished
runs judged from the work they left.

| Harness | Hidden tests, shapes | Go | Input a run, shapes / Go | Judge Astra, shapes | Go |
|---|---|---|---|---|---|
| tazuna 0.4.27 | 271 / 272 | 33 / 39, 2 timeouts | 1.3 M / 7.2 M | **7.66** | **6.33** |
| OMP | 271 / 272 | 32 / 38, 2 timeouts | 1.2 M / 8.3 M | 7.56 | 6.25 |
| Freehand | 257 / 272 | not run | 1.0 M | 7.28 | not run |
| OpenCode | 271 / 272 | not run | 0.8 M (corrected 2026-12-25) | 7.22 | not run |
| pi | 248 / 248, 1 timeout | 30 / 32, 3 timeouts | 0.6 M / 4.4 M | 7.00 | 6.04 |

- tazuna comes first under the judge on both task sets, as on DeepSeek V4.1 Flash, but every gap to the next harness is
  inside the ±0.75 noise threshold. The clearest leads are in tests written (3.16 on the shape tasks against OMP's 2.38)
  and scope on Go (4.00 against 3.42-3.75).
- Hidden tests count finished runs only; the Go totals differ because timed-out runs have none.
- **A leak-scan fix.** `leakscan.py` read `-v0427` (a release) as run 427, from before the jail, so a tazuna run that
  mistyped its own tree as `-v0423` was flagged as reading another run's and both its hugo-template-return runs were
  left out (Go was 6.65 over 10 runs). Release labels now count as jailed. The hugo pool was judged again with all six
  runs. The round's other two flags (OMP) are a read the jail refused and a listing of the shared module cache.

## 0.6.0 (2026-12-21): keep drafts while you work, search whole files and see more in the terminal

What changes for you: in the desktop composer, Shift+Enter inserts a newline even with completions open. Tab or Enter
accepts a suggestion. In Review, Esc keeps an unfinished comment in this window; **Discard draft** removes it. Only
comments you add go to the agent. Reduced motion now stops spinners as well as the animated mark.

- **Desktop:** Completing a command before a draft keeps the rest of the message. Undo and redo work on a completion.
  Editing queued text no longer replaces a draft, and long attachment lists scroll inside the composer.
- **Review and search:** Return to unfinished comments by line and scope, track viewed files in the file list and
  search the entire loaded file in File Peek, including matches beyond the 1,000 drawn lines. Esc closes Find first.
- **Reading and navigation:** Lighter start page, clearer code blocks and current selections, a model search reset,
  a live appearance preview and reset, and better use of narrow Work, Terminal and Subagents panels. Receipts and
  spending details distinguish plan value at API prices from billed charges.
- **Terminal:** Empty provider searches no longer overflow the list, and empty pickers explain how to recover.
  Model names and providers take priority over scores in narrow lists. File completion quotes paths with spaces.
  Zen shows common commands at launch, Cockpit shows what Esc will do, and failed turns point to history and /model.

Mac builds, 0.5.3 → 0.6.0: terminal 8,149,328 → 8,165,840 bytes; median 120×40 replay render 7 → 5 ms
(`bench/render_ms.py`, seven samples each, not a speed claim). Desktop JS + CSS, summed per-file gzip at level 9,
355,988 → 358,531 bytes. Offline checks: 612 Rust tests passed, 5 ignored; 80/80 desktop checks in each of Chromium
and WebKit with fixture data. No paid model calls.

## 0.5.3 (2026-12-21): a conversation picked in a chat goes with its hand-offs to the agent

- **A message a chat hands to the agent now carries the conversation picked for the chat.** The summary of a conversation
  picked with "Continue from…", `@` or the terminal's `c` in /resume went once, in front of the chat's message. A message
  the chat then handed over (`[[agent]]`, or `/agent`) starts a conversation of its own and got only the chat's last
  exchanges: "go check." reached the agent with the chat's "Yes, I can see the summary" and no summary, and the agent took
  the newest transcript on the disk for it. Each hand-off now gets the summary in front while the chat's conversation
  holds it: until a new conversation, or an edit or rewind to before the message it went with (the edited message takes
  it again). A reopened chat finds it in its recording.
- Not covered yet: `/agent` sent first after picking with `c` (the summary waits for the next chat message), a switch to a
  model that could not take the history (the earlier messages are carried, not the summary), and a second conversation
  picked in one chat (only the latest goes).

No prompt, tool or routing change: no benchmark runs a hand-off, so no token metric moves. A hand-off after a picked
conversation carries its summary (at most ~4,000 tokens; the chat this came from: ~1,200 more). The desktop app is 0.5.3
too, with this core.

## 0.5.2 (2026-12-20): an edited message keeps the chat's context when it goes to the agent

- **Editing a message no longer cuts the agent off from the chat.** A chat passes its last six exchanges along when it
  hands a message to the agent ("needs live data or this computer"). The list was cleared at each notice starting with
  `── `, meant for a new conversation; the edit's "── rewound conversation to before: …" notice starts so too, so an
  edited message reached the agent with nothing before it ("It's the first message in our conversation"). An edit now
  drops only the exchanges from the edited message on, and its notice carries that message in full to find the cut; a
  reopened chat follows the same rule.

No prompt, tool or routing change: no token metric moves. The desktop app is 0.5.2 too, with this core.

## 0.5.1 (2026-12-20): Antseed's common model names, and cached prices in the model list

- **An Antseed model shows its most common name.** Of a model's names that models.dev knows, the one most providers list
  wins (gpt-6.3-astra, not Venice's openai-gpt-63-astra, which Antseed made the main id for a while); a tie keeps
  Antseed's order. On the gateway's 1,037 models 20 change name, each to the common spelling, all among Antseed's names.
- **The Price column shows input / cached / output**, for every provider, in the terminal and the desktop app; "–" where
  a provider states no cached price.
- **Antseed sellers are ranked by a typical agent call**: 2% input, 98% cached input, 0.35% output (6,403 logged runs),
  not by input alone. This sets the price a model's row shows and the order Tab pins sellers in; 100 of 283 models with
  two or more paid sellers get a different cheapest seller, ~2.4x cheaper per call. An unpinned request still goes to
  the seller the gateway picks.
- **An Antseed seller that states no cached price counts cached input at its input price**, as Antseed bills it
  (seller-request-handler); tazuna assumed a tenth. Billed costs were never affected: they come from the gateway.

No prompt, tool or routing change: no token metric moves.

## 0.5.0 (2026-12-19): a full conversation's side chat runs its commands

What changes for you: a side chat of a conversation in full now runs its commands as one in auto does, asking only before
a destructive one; it asked before every command. It still changes no files (plan mode). In auto nothing changes, and in
ask or edits it still asks.

- 0.1.268's rule held for auto only. The window names the conversation's mode in its own words ("full"), and the `fork`
  op compared it with claude's name for it ("bypassPermissions"), which the window never sends. It now reads the mode as
  the `mode` op does (`side_trusted`).

The version is a minor because more runs without asking: a full conversation's side chat runs commands that 0.4.27 asked
about. The desktop app is 0.5.0 too, with this core. No prompt, tool or routing change: no token metric moves.

## 0.4.27 (2026-12-19): a lighter launch

- **The run log is read a line at a time.** At each start tazuna labels this repo's older runs from git, and it parsed the
  whole run log for that (11 MB on the bench Mac) into JSON values: the launch peaked at 124 MiB and kept 44 MiB. It now
  reads only the four fields it uses, one line at a time.
- **A recent signed-in reading spares starting claude at launch.** `claude auth status` starts the whole Claude Code
  CLI (~100-120 MiB resident, 60 ms of CPU) at every launch. A signed-in reading from the last 12 hours now stands; a
  login lost since shows on the first send, with tazuna's sign-in message, and the next launch asks claude again.

Bench Mac (M5 Pro, AC), tazuna in the user's own home (5,828 sessions, an 11 MB run log), a repo with nothing to
label, five warm launches each, physical footprint 5 s after start:

| | 0.4.26 | 0.4.27 |
|---|---:|---:|
| Footprint, peak | 124 MiB (123.6-125.3) | 7 MiB (6.6-6.9) |
| Footprint, after launch | 44 MiB | 7 MiB |
| Peaks of tazuna and the processes it starts, summed | ~330 MiB | ~20 MiB |

The PC bench's launch rounds start each CLI in a fresh home, where neither shows: no run log yet, and a first start
still asks claude. tazuna's own peak there was ~33 MiB; most of its 133 MiB (Mac, 0.4.24) is those two claude calls.

## 0.4.26 (2026-12-19): a session ends with its terminal, also when started under nohup

- **A screen session whose terminal closes now ends**, as any program in that terminal does, also when its launcher
  left the hangup signal ignored (`nohup`, a script started with it). Before, such a session kept running without its
  terminal and spun a CPU core at 100% until killed: crossterm's reader retries a read that only returns end-of-file.
  Seen on the bench Mac (a session orphaned by a stopped bench runner ran for 10 hours); reproduced with a reply
  streaming and the terminal closed under `nohup`, and gone with the fix. A headless run (`--run`) keeps what its
  launcher chose, so `nohup tazuna --run ...` still outlives its terminal.

## tazuna 0.4.24 against Claude Code on the Claude plan, and five own loops on DeepSeek V4.1 Flash, 2026-12-18 to 12-19 (bench only)

Two rounds on boxd VMs (8 vCPU, 32 GiB, Frankfurt; 6 runs at once), in the bubblewrap jail, rows and judge files in
[`bench/realwork/round-0424/`](bench/realwork/round-0424/). Tasks: the eight work-shape tasks (`tasks-shapes`, three runs
each, 17 hidden tests a run) and the six Go tasks (`tasks`, three runs each). Cost is at API prices from each run's
tokens; the Claude runs used plan usage, the own loops the Qwen Cloud coding plan.

**Claude path** (tazuna 0.4.24 without boss against Claude Code, the same model and effort; the grid ran from
the most expensive setup down and stopped at the night's 99% rule, so Sonnet high has 6 Go runs and Opus high 2-3):

| Setup | Tasks | Hidden tests (tazuna / CC) | Input tokens | Cost | Judge, Astra (tazuna / CC) | Judge, Sol |
|---|---|---|---|---|---|---|
| Opus high | shapes | 408 / 408 of 408 | 7.9 M / 13.3 M (-40%) | $16.51 / $21.25 (-22%) | 9.00 / 9.04 | 8.69 / 8.79 |
| Opus medium | shapes | 408 / 408 | 4.7 M / 8.0 M (-42%) | $10.34 / $13.62 (-24%) | 8.56 / 8.42 | 8.65 / 8.29 |
| Opus low | shapes | 408 / 408 | 1.8 M / 3.2 M (-45%) | $5.37 / $7.39 (-27%) | 8.46 / 8.21 | 8.56 / 8.40 |
| Sonnet high | shapes | 408 / 408 | 4.6 M / 6.6 M (-30%) | $5.95 / $7.23 (-18%) | 8.71 / 8.77 | 8.52 / 8.44 |
| Opus medium | Go | 63 / 66 of 72 | 24.5 M / 24.6 M | $15.84 / $17.46 (-9%) | 6.92 / 6.94 | 6.56 / 6.31 |
| Opus low | Go | 63 / 64 of 72 | 11.4 M / 11.1 M | $7.49 / $8.88 (-16%) | 6.42 / 6.39 | 6.33 / 6.42 |
| Sonnet high | Go, 6 runs | 25 / 25 of 26 | 9.5 M / 7.9 M | $2.93 / $3.04 | 7.33 / 7.25 | 7.08 / 7.08 |

- Every judge difference is inside the ±0.75 noise threshold under both judges (and under Fable on the shape pools it
  judged: Opus low 8.46 / 8.23, medium 8.58 / 8.46, high 8.90 / 8.71): the same quality at 18-27% less cost on the
  shape tasks and 9-16% less on Go, where the input is level.
- Hidden tests within noise on Go (tazuna 1-3 fewer of 72), all passed on the shape tasks.

**Own loop on DeepSeek V4.1 Flash (1214) through the Qwen Cloud coding plan**, high then low, five harnesses:

| Harness | Hidden tests, shapes (high / low) | Go (high / low) | Judge Astra, shapes (high / low) | Go (high / low) | Judge Sol, shapes | Go |
|---|---|---|---|---|---|---|
| tazuna 0.4.24 | 408 / 408 | 58 / 55 | **8.46 / 8.58** | 6.33 / 6.22 | 8.38 / 8.06 | 6.00 / 5.94 |
| OMP | 408 / 390 | 60 / 58 | 8.33 / 7.42 | 6.36 / 6.33 | 8.19 / 7.58 | 5.36 / 6.33 |
| OpenCode | 408 / 400 | 56 / 55 | 8.29 / 8.08 | 5.92 / 6.39 | 8.00 / 8.10 | 5.83 / 6.25 |
| pi | 399 / 407 | 57 / 52 | 7.88 / 8.35 | 6.47 / 6.08 | 7.79 / 8.29 | 5.97 / 6.03 |
| Freehand | 402 / 400 | 57 / 57 | 7.75 / 7.60 | 5.83 / 6.19 | 7.67 / 7.65 | 5.94 / 5.86 |

- tazuna is the one harness with every shape-task test passed at both levels; the judges put it first on the shape tasks
  at high (both) and at low (Astra; Sol has pi and OpenCode 0.23 and 0.04 ahead). On Go all five are within 0.65 under either judge:
  noise.
- OpenCode's token counts were ours to get wrong (corrected 2026-12-25): it already reports input without the cache reads, and
  our parser took them off again, so every row had a negative input. Put right, it sent 6.8 / 5.9 M on the shape tasks and
  54.5 / 32.8 M on Go (high / low). At one list price for all ($0.30 / 0.006 / 1.20 per M) the 84 runs cost: tazuna $3.82, pi
  $3.94, OpenCode $4.01, Freehand $4.12, OMP $4.74. On the shape tasks alone OpenCode is 4% cheaper than tazuna.
- An effort probe on the same model (six questions): none 3.6k tokens and 2 of 6 right, low 8.5k and 6 of 6, high 10k
  and 6 of 6.

**Judges.** Fable 5.2 (high, two passes) took 65% of a five-hour plan window for 28 calls, so the rest went to Mortera:
GPT-6.2 Sol xhigh and GPT-6.3 Astra xhigh, two passes each, about 56,500 IDR for both over every pool (Sol's own-loop
pools rerun after an upstream outage). Against Fable on the shape pools it judged (168 answers, 188 pairs Fable tells
apart): Astra orders 72% the same way (r 0.93), Sol 63% (r 0.91); Fable agrees with itself on 76%. **Astra judges from
now on**, Sol beside it while the comparison grows. Scores compare within a judge only.

## 0.4.25 (2026-12-18): Antseed's gateway can run elsewhere than this machine

- **Antseed's gateway can run on a server of the user's**, so each device pays from one wallet and Antseed's web console
  keeps one history. Its address goes with its key, each user's own: on Antseed's page in /login (its address, then the
  key), with Change on Antseed's row in the window's Settings, or as `ANTSEED_BASE_URL` (over the one saved). Unset, it is
  this machine's (`http://localhost:8379`) as before. Billing at the serving seller's price, the spending cap, a run kept
  on one seller, pinned sellers and the window's chats hold wherever it runs; a conversation or pick saved on this
  machine's gateway goes on at the one set.
- **A gateway off the user's machines is trusted with its host as well as antseed.com**: it sees the code too, as may the
  proxy in front of it (boxd's ends the HTTPS connection). Saving its address trusts its host. Plain `http://` is refused
  for it, as the key goes with each call; this machine and the user's network may use it.
- **Its model list (2.8 MB) gets 30 s from a remote gateway**, read off the screen's thread, so the picker does not wait
  on it (3 s, as before, from this machine's).
- **A key the provider refuses** showed as "does not list <model>". It now says the model list was refused (HTTP 401)
  and to check the key, for every provider.

Checked on a gateway on a boxd VM: a session saved on this machine's gateway went on at it and, with a stand-in key, got
the refused-key message (the gateway's keys are its own: Antseed Desktop's is refused). A chat through it is not yet run
(it needs a key from that gateway's console). Tests cover the address as typed, trust, sessions saved before, Antseed's
page in /login at 80×24 and the refused-key message.

Nothing changes without a gateway set. Tier 0 on the Mac: binary 8,099,712 → 8,132,784 bytes (+0.4%); replay render 5-6
ms on both; the footprint and token probe not run (the launch and the Claude path are unchanged).

## 0.4.24 (2026-12-18): a conversation on a pinned Antseed seller opens on it again

- **A conversation on a pinned Antseed seller** opened on the default model (Claude Opus 5.5) when it was opened again,
  as "no longer in the model list", its messages shown and a message from there starting a new conversation. In the
  desktop app that was every switch away and back: an idle conversation's core closes, and coming back resumes it. A
  pinned seller's id (`<peer>@model`) is no row of the model list but a seller of its model's row: it now goes on that row
  with the same seller pinned, and on Any seller once that seller has left the list.

No measurable metric changes (the fix is in resuming a conversation, not in a run). Checked on the user's conversations:
the Antseed one resumes on its pinned seller, two on other providers as before; a test covers a pinned seller, a seller
gone, an unpinned model and another model.

## 0.4.23 (2026-12-18): Antseed as a provider, with a seller picker

- **Antseed** (a peer-to-peer market of AI sellers; Antseed Desktop runs its gateway on this machine) is a provider: a
  key from its gateway (Antseed Desktop, API keys) gives one row a model in /model and the desktop picker, the gateway
  picking each call's seller. Its sellers see the code, so it is trusted as antseed.com, not as this machine: trusting
  OmniRoute or a local server does not trust them. Each call is billed at the price of the seller that served it, as
  Antseed reports it (`estimated_cost`). A row warns when its cheapest paid seller asks under a quarter of Antseed's own
  reference price (Opus 5.5's cheapest asked 2.5%): it may serve another model than it names.
- **A seller can be pinned**, as in Antseed Desktop's "Pin a seller": Tab in the terminal's picker, a seller pill beside
  the model in the desktop app. Each seller shows its price, success rate, time to the first token, tokens a second and
  trust score; "Any seller" lets the gateway pick again.
- **Cache hits that a provider names only as DeepSeek does** (`prompt_cache_hit_tokens`) count as cache reads. Some
  Antseed sellers send only that: a run on one recorded no cache reads where the gateway logged 3,200 (its cost was right).
- An Antseed key needs a spending cap well above $0.30 for each call made within a minute: Antseed holds $0.30 a request
  against the key's cap until about a minute after it ends, so a key capped at $1 refuses the fourth quick call.

Checked before release (bench/antseedprobe.py, DeepSeek V4.1 Flash, under $0.002 in all). A free seller (Open Forge) and
the cheapest paid one with a record ("Best"): the same tokenizer as OpenRouter's DeepSeek providers, the whole earlier
prompt cached at each turn (87% on a conversation growing 4,700 tokens a turn), tool calls, streamed usage. On the paid
seller, Antseed's cost for each of 14 calls was the seller's price times its tokens, cache reads at its cached price, and
its payment channel signed the same. A real 4-turn run there cost $0.000012 by tazuna's count, $0.000011 by Antseed's
ledger.

Nothing changes for other providers. Tier 0 on the Mac: binary 8,033,568 → 8,099,712 bytes (+0.8%); replay render 5-7 ms
on both; the footprint and token probe not run (the launch and the Claude path are unchanged). A picker open reads
Antseed's list from its gateway at most every 5 minutes (0.1 s for its 2.8 MB), only with an Antseed key set.

## 0.4.22 (2026-12-17): a chat's message shows at once, not after claude starts

- **A message sent in a chat, or with an earlier conversation picked, showed only after that conversation's summary was
  made and `claude` had started.** Until then the conversation held no message, and the desktop app drew an empty new
  one: 14 s on Windows for the first message after the computer started, most likely the first start of `claude.exe`
  (387 MB, scanned as it starts). It now shows at once, as a project's message already did; the summary and `claude`
  follow. A message refused after it shows (its earlier conversation no longer found) goes back to the input box, as a
  refused one did. A `/command`, and a message sent while a reply runs, are unchanged.

| Send to the message in the view (`app-server`, a stand-in `claude`, Windows PC) | 0.4.21 | 0.4.22 |
|---|---:|---:|
| Chat, an earlier conversation picked (27 MB of recordings) | 0.66-1.42 s | 0.00 s |
| Chat, a plain message | 0.41 s | 0.01 s |
| `claude` 6 s to start | 6.25 s | 0.01 s |

Nothing sent to a model changed (`claude` gets the same 15,923-character summary and message). Tier 0 on the Windows PC:
binary 12,753,408 → 12,765,184 bytes, replay render 154-157 → 139 ms (the replay path is untouched); the terminal's
footprint (needs a pty) and the token probe not run, neither path changed.

## Bench: outliers on the Mac (2026-12-17)

Thirteen of fourteen slow launches across the Mac's rounds were each CLI's first launch in its round, a partly cold start
(Maki, Goose, Dirge and Claude Code 28-46 ms slower; tazuna within 2 ms). No published median moves by more than 1.1 ms
without them. The launch round now makes one unrecorded launch per CLI first (`single-marker-v2-startup`).

## 0.4.19 (2026-12-17): a launch fetches the model catalogs only when they are over an hour old

- **The terminal fetched every public model catalog at each launch** (OpenRouter's list, kenari's, SubRouter's and
  TokenRouter's prices: about 3.7 MB, each parsed whole), whatever the age of the copy it keeps. It now follows the
  desktop app's rule: the catalogs when the kept copy is over an hour old, a keyed provider's list when they are or when
  it has none yet. "Refresh the model list" still fetches at once.

| Per launch, copies under an hour old (`pc_start_net.py`, battery, medians) | 0.4.18 | 0.4.19 |
|---|---:|---:|
| Downloaded | 3.86 MB | 4.9 KB |
| CPU, first 15 s, process tree | 174 ms | 130 ms |
| Peak memory, process tree | 44.1 MiB | 37.3 MiB |
| Input ready | 27.5 ms | 28.2 ms |

Tier 0 within noise: binary 7,967,472 bytes both, render 5-6 ms both, UI 8.1-8.3 MB against 8.4, startup 5.5-6.7 ms
against 6.1.

## Bench: network at launch, onboarding and exit across eight CLIs (2026-12-17)

`bench/pc_network.py` (`pc-network-mac.jsonl`): each CLI with its defaults, sandboxed to localhost, behind a proxy that
records hosts and refuses them. tazuna 0.4.17 asked for six hosts at every launch (its model catalogs, models.dev and
GitHub), Claude Code two, Codex sixteen with retries, Dirge none through the proxy. Goose 1.63.0 opens on a usage-data
consent screen before its input box. No CLI left a process after quitting, in 199 launches; tazuna exits in 24 ms at
most, Claude Code 283, pi 335.

## Bench: cold launches against five other CLIs (2026-12-16)

`bench/pc_cold.py`: each CLI's own files dropped from the file cache without root (`msync` with `MS_INVALIDATE`,
checked with `mincore`), then launched; ten rounds on AC, cold and warm alternating (`pc-cold-0417-mac.jsonl`).
Medians, ms to a typed key showing:

| CLI | Cold | Warm | Read from disk, cold |
|---|---:|---:|---:|
| **tazuna 0.4.17** | **44.5** | **31.8** | **4.8 MiB** |
| Dirge 0.27.1 | 103.8 | 67.9 | 16.2 MiB |
| Maki 0.7.4 | 117.1 | 62.2 | 28.8 MiB |
| Goose 1.63.0 | 130.8 | 66.9 | 32.4 MiB |
| pi 1.10.0 | 299.4 | 198.8 | 63.2 MiB |
| Claude Code 2.1.346 | 455.9 | 99.3 | 148.4 MiB |

## 0.4.18 (2026-12-16): Surplus Intelligence's balance on the usage page

- Surplus Intelligence is added as a model server, not a built-in provider, so its credit never showed under **Credit with
  each provider**. A saved model server at `https://api.surplusintelligence.ai/...` with a key now gets a "Surplus
  Intelligence" balance row, read from `GET /v1/buyer/me` with that server's own key (at most once a minute, like the
  others), with the same low, out and over states. The desktop app and `/usage` show it too. Surplus in Settings → usage
  sources, the local allowance and the cost breakdown would need it as a built-in provider, and are not part of this.

Nothing sent to a model changed, and nothing runs without such a server saved; binary +16 bytes; no metric table.

## Bench: launch against five other CLIs on 0.4.17 (2026-12-16)

The PC benchmark's launch round again (`pc_screen.py --startup`, 20 fresh launches per CLI in rotating order, AC,
`pc-startup-0417-mac.jsonl`), the other CLIs at the versions of the 0.4.9 round. Medians, ms:

| CLI | First text | Input | P95 input |
|---|---:|---:|---:|
| tazuna 0.4.9 (that round) | 88.1 | 106.8 | 117.9 |
| **tazuna 0.4.17** | **9.8** | **27.9** | **28.5** |
| Goose 1.63.0 | 43.7 | 45.5 | 72.5 |
| Maki 0.7.4 | 53.9 | 54.2 | 55.6 |
| Dirge 0.27.1 | 38.5 | 60.5 | 62.6 |
| Claude Code 2.1.346 | 75.6 | 102.9 | 104.8 |
| Pi 1.10.0 | 180.1 | 194.3 | 204.8 |

The sampled peak through input, tazuna and what it starts: 120.4 → 133.5 MiB (Claude Code 176.0).

## 0.4.17 (2026-12-16): the first frame four times sooner

- **A session's start no longer waits for git.** Before its first frame tazuna started `git rev-parse` four times
  (whether this is a repository, and where its top is, each asked twice) and `git ls-files` once (for the router's
  "tiny repo" count): about 5 ms a process on a Mac, one after another. The repository is now found by looking for
  `.git` upward, once per folder; git is still asked where that might not agree with it (GIT_DIR and its kin set, a
  folder inside `.git`, a `.git` another user owns, and on Windows). The tracked files are counted from the index's
  header; a count of 50 or fewer, where the router picks the smaller model, is checked with `git ls-files`, as before.

Launch to screen, the new `bench/pc_start_ab.py`: 120x40 pseudo-terminal answering tazuna's terminal queries, a key
typed at launch, builds alternating, on battery (`pc-start-ab-batt-mac.jsonl`; not to be pooled with the report's AC
rows):

| Median | 0.4.16 | 0.4.17 |
|---|---|---|
| Empty repository: first frame (5 launches each) | 21.0 ms | **4.9 ms** |
| Empty repository: the key typed at launch shows | 35.7 ms | **15.5 ms** |
| 100,000 files: first frame (3 each) | 35.3 ms | **5.0 ms** |
| 100,000 files: the key shows | 57.6 ms | **23.2 ms** |

The ranges do not overlap (first frame 20.5-23.4 against 4.8-5.3 ms in the empty repository). The PC benchmark's
0.4.9 launches put tazuna's first text at 88 ms against 47-56 ms for the quickest CLIs, measured another way (from
the screen runner's polling, on AC): a new round on AC compares them.

Tier 0 on battery, alternating: binary 7,950,896 → 7,967,456 bytes; UI memory while animating 8.3-8.4 → 8.2-8.3 MB; UI
CPU and the replay's render within noise (Tier 0's startup figure is a headless replay, no git). Nothing sent to a
model changed.

## 0.4.16 (2026-12-16): half the bytes to the terminal while a reply streams, and a large repository no longer holds the first message or a turn's end

- **The terminal moves the rows that moved.** Streamed text pushes the transcript up a row at a time, and every row of it
  went out again: 97 frames of 1,962 carried 59% of a scripted session's bytes. The screen tazuna draws to is kept as
  the terminal shows it (20 bytes a cell), and a frame whose changed rows are rows already on screen, a few rows higher
  or lower, sets a scroll region and moves them with VT100's own line feed or reverse index; what still differs is
  drawn. `TAZUNA_NO_SCROLL=1` draws them as before, for a terminal that gets scroll regions wrong.
- **The first message no longer waits for git or a shell.** Starting the agent listed the repository's nested
  CLAUDE.md and AGENTS.md files with `git ls-files` (24-32 ms at 100,000 files) and read the date with `sh -c date`
  (about 8 ms), on the screen's thread. The list is now made on a thread as the session opens (one added to git before
  that message is listed from the next start), and the date comes from the C library (Git Bash's `date` on Windows).
- **A turn's end asks git about the changed files only.** The check for debugging leftovers ran `git status` and
  `git diff HEAD` of the whole tree on the screen's thread at every turn's end, about 175 ms at 100,000 files, a turn
  that changed no code included: it now asks about the changed code files, and nothing when there are none. The run
  log's `diff --shortstat HEAD` asks about the files that differ from HEAD (a staged rename counts as its new file), and
  the files panel takes the tree the turn's end just read instead of reading it again.

The PC benchmark's scripted sessions on AC, local simulator, own loop:

| | 0.4.15 | 0.4.16 |
|---|---|---|
| Ten turns of steady work: bytes to the terminal (3 runs each, alternating) | 436-442 KB | **224-228 KB** |
| The same runs: tazuna's CPU | 0.77, 0.80, 0.82 s | 0.77, 0.78, 0.79 s |
| 100,000 files: a session's first message leaves the box (median of 4 and 5) | 48.1 ms | **4.1 ms** |
| 100,000 files: git per turn, turns 1 and 2 (every call logged) | 603, 596 ms | 289, 270 ms |

Claude Code sends 222 KB for the same ten turns. At 100,000 files the screen's thread now runs about 130 ms of git at a
turn's end (one `git status`, and the narrowed stat), where it ran about 360 (the 0.4.11 count of 195 left out the
leftovers check, whose `git -C` calls the logging shim took for the agent's). Data: `pc-scroll-bytes-mac.jsonl`,
`pc-send-held-first-mac.jsonl`, `pc-git-turns-files-0416-mac.jsonl`. A drawing benchmark in the tests
(`cargo test --release draw_time -- --ignored --nocapture`, 3,000 frames of a streamed reply at 120x40) sends 687 →
219 KB, the search for moved rows costing about 3 µs a frame.

Storage, the steady-work protocol on the Claude path for 60 turns: the session's home grew 4.00 MB, against 4.97 MB
on 0.4.13 (`pc-storage-claude-0416-mac.jsonl`): the first protocol measurement of 0.4.14's slimmer recordings.

Tier 0, alternating against the same commit without the scrolling: binary 7,934,352 → 7,950,896 bytes; UI memory
while animating 7.9-8.1 → 8.3-8.5 MB (8.1-8.2 with `TAZUNA_NO_SCROLL=1`: the kept screen and the frame's list of cells,
the rest the search's copies of the rows a frame changes); startup and UI CPU within noise. Nothing sent to a model
changed.

## 0.4.15 (2026-12-16): a model server's effort levels are also read from `reasoning.supported_efforts`

- A model server that lists each model's effort levels under `reasoning.supported_efforts`, not the usual
  `reasoning_effort_levels`, offered only "default" for every model. Discovery now reads that list when the usual field is
  absent; when both are there, the usual one wins. Saved servers pick it up after "Refresh the model list". On one such
  server's model list, 105 of the 300 models kept now get their own levels.

Nothing sent to a model changed for the agents already measured; no metric table.

## 0.4.14 (2026-12-16): a message goes out at once in a large repository, and recordings are up to a third smaller

- **A message no longer waits for git status.** The work tree at a run's start (git status and the changed files'
  hashes) was read on the screen's thread before the message went out. It is now read on a thread started just before,
  and what reads it (what the run changed, the run log, whether the type check's baseline still holds) waits for it. The
  agent needs the message and a reply with a tool call before it can edit, longer than git takes; an edit that came
  first anyway would count as there before the run, as the type check's baseline already does.
- **Recordings leave out the ids each streamed piece repeated.** Over half of a Claude-path recording is streamed pieces
  (one conversation: 69,501 pieces of a tool call's arguments, about 334 bytes each), and most of each line was ids
  claude repeats on every piece: its session, uuid and message id, and a null parent call. Nothing reads them from a
  stream event (the parent only when it names a subagent's call), so the file keeps the piece without them; the event in
  memory is unchanged. Recordings already written stay as they are.

The PC benchmark's scripted session (own loop, local simulator, three messages) on the generated 100,000-file repository,
five sessions per build, alternating, on AC with the Mac in use (`bench/pc_send_held.py`,
`bench/realwork/pc-send-held-files-mac.jsonl`): the time from Enter until the message leaves the box.

| Median of 5 | 0.4.13 | 0.4.14 |
|---|---|---|
| A session's first message | 144.9 ms | 48.9 ms |
| Its later messages | 118.0 ms | **3.0 ms** |

0.4.13 ranged 114-149 ms with one first message at 319 ms; 0.4.14's later messages 1.5-4.3 ms. What the first message
still waits for is the own loop's repository map, built from the message on the screen's thread: the next item.

Recordings: five of the user's recordings, stripped the same way, replayed to the same screen at six moments each
(10% to the end, mid-reply included). The three with streamed pieces shrank 13-31% (50.9 → 35.3 MB, 6.5 → 5.6 MB,
645 → 530 KB); two short ones had none. The steady-work protocol's storage was not measured again: the host stayed too
busy for its headroom check, twice.

Tier 0, the free parts (nothing sent to a model changed), three alternating rounds: binary 7,917,776 → 7,917,792 bytes,
replay render 6 ms against 6-8, startup 5.9-6.6 ms against 5.1-6.0, UI CPU while animating 1.12-1.35% against
1.20-1.28%, UI memory 7.9-8.1 MB against 7.9.

## 0.4.13 (2026-12-16): a third fewer bytes to the terminal for the same screen

- **tazuna draws its frames itself.** ratatui's crossterm backend sent each changed cell as it found it. Streamed text
  fades in, so every frame rewrote the newest line in a new text colour, and with it the spaces after the line, whose
  text colour does not show. Now a space that would look the same is not sent: a record of what the terminal shows says
  so, and it is dropped whenever the screen is cleared. A short run of such spaces before more text still goes as
  spaces, which costs less than a jump over it. A space keeps the text colour in use. A jump along a row is a relative
  move (ESC[5C, not ESC[35;87H) where the cursor's column is certain. A colour change sends only the colour that
  changed. The frame ends in one reset where it sent four (20 bytes a frame).
- A test drives this backend and ratatui's own with the same 4,000 random frames (wide characters, modifiers, clears)
  and checks, through a terminal model, that every visible cell is the same.

Ten minutes of steady work, the PC benchmark's sustained protocol (60 turns 10 s apart, own loop, local simulator),
0.4.12 / 0.4.13 / 0.4.13 / 0.4.12 on AC with the Mac idle overnight, M5 Pro (`bench/realwork/pc-ab-sustained-bytes-mac.jsonl`):

| | 0.4.12 | 0.4.13 |
|---|---|---|
| Bytes to the terminal | 3.85 / 3.84 MB | **2.70 / 2.70 MB** |
| CPU over ten minutes | 10.5 / 11.9 s | 11.8 / 11.9 s |
| Wakeups a second | 33.2 / 33.1 | 33.1 / 33.1 |
| RSS at turn 60 | 28.7 / 28.8 MiB | 28.9 / 28.7 MiB |

CPU is within noise: it followed the host's load (1.3-1.8 in the first run, 3.1-3.9 in the others), not the build.
Claude Code wrote 1.63 MB in the same protocol the evening before. In a capture of ten turns, most of what tazuna still
sends is the streamed text itself, rewritten as it fades in.

Tier 0, the free parts (nothing sent to a model changed), three alternating rounds before the version bump: binary
7,917,776 bytes both (the code differs; the size is padding), replay render 5-6 ms against 6-8, startup 6.0-7.2 ms
against 6.2-6.7, UI CPU while animating 2.14-2.34% against 2.16-2.31%, UI memory 7.9-8.0 MB against 7.8-7.9.

## Ten minutes of steady work on 0.4.12, both paths, 2026-12-15 (bench only)

[Round and data](bench/PC.md#ten-minutes-of-steady-work-2026-12-15): the PC benchmark's sustained protocol (60 turns 10 s
apart, local simulator, no model calls), on AC with the Mac idle, M5 Pro. 0.4.10 / 0.4.12 / 0.4.12 / 0.4.10 per path,
then Claude Code 2.1.346 twice:

| | 0.4.10 | 0.4.12 | Claude Code |
|---|---|---|---|
| Own loop CPU over ten minutes | 32.0 / 32.4 s | **10.5 / 11.7 s** | 11.4 / 11.7 s |
| Claude path CPU | 38.6 / 40.9 s | **15.7 / 16.4 s** | |
| Own loop wakeups a second | 58.4 | **33.3 / 33.6** | 43.5 / 44.2 |
| Claude path wakeups a second | 68.6 / 67.1 | **43.6 / 44.2** | |
| RSS at turn 60, own loop / Claude path | 28.7 / 203-242 MiB | 28.6-29.1 / 205-247 MiB | 233-236 MiB |

The Claude path gains as much as the own loop from 0.4.11's screen work, which it shares. Its RSS is the `claude` process.
The wakeups fall during work as well as at rest: the 100 ms rest wait covers the 10 s between turns.

## 0.4.12 (2026-12-15): a 1 MiB paste takes a third of the memory, and a long message folds to 24 rows

- **The message box keeps where its rows break, not a cell per character.** Each frame the box laid the whole draft out
  as (character, index) cells, 24 bytes a character, then again as rows of those cells, and did so more than once a frame.
  With 1 MiB pasted in, the screen's process went from 19 to 124 MiB. Rows are now ranges of the text, and only the rows
  drawn, clicked or moved through with up and down get cells. A comparison of the old layout with the new over 4.0
  million generated drafts (newlines, wide characters, spaces, every cursor position, widths 1-8) found the same cells,
  ends and cursor rows. The comparison was used once and not kept.
- **A folded message stops at 24 rows.** A message used to fold to its first 8 lines, so a paste of one long line was
  drawn whole. 1 MiB made about 14,000 rows, kept between frames and copied into each one. Now a line is cut at the end
  of the row where the folded message reaches 24 rows, and the fold says what is hidden ("… 1.10M more characters, click
  to show"). A click (e in a replay) still shows the whole message. A message of a few lines looks as it did; one with
  long paragraphs now folds where it passes 24 rows. "1 more lines" now reads "1 more line".

The PC benchmark's paste screen ran five rounds of each build, alternating, on an M5 Pro on AC
(`bench/realwork/pc-paste-mem-paste1024-mac.jsonl`, `-paste64-`). Each paste is pc_large's paste case: one line with no
newlines, a typed marker, then enter, on the own loop and the local simulator. `bench/pc_paste_mem.py` sampled each
tazuna process's RSS:

| Median of 5 | 0.4.11 | 0.4.12 |
|---|---|---|
| 1 MiB, screen process with the paste in the box | 124.3 MiB | **29.5 MiB** |
| 1 MiB, screen process at its peak (after sending) | 126.3 MiB | **39.9 MiB** |
| 1 MiB, peak working set (pc_large) | 131.9 MiB | **52.2 MiB** |
| 1 MiB, paste shown in the box | 117 ms | 101 ms |
| 64 KiB, screen process at its peak | 24.5 MiB | 19.7 MiB |
| 64 KiB, paste shown in the box | 7.3 ms | 8.0 ms (within noise: 6.7-8.5) |

Both builds held 18.5 MiB before the paste. "In the box" is the last sample before the engine starts, which can fall
during the send itself (0.4.12's five ranged 23.8-37.4 MiB). After sending, eight copies of the message stay live (the
session's block, the last prompt, the history, the row cache's key and others), 11 MB of heap in all (macOS `heap`, one
run). They are not shared yet. Replaying a recording whose message is that 1 MiB line (`--snapshot`, 80x40) peaked at
24.7 MB RSS before and 7.5 MB after.

Tier 0, the free parts (nothing sent to a model changed, so no Haiku probe), four alternating rounds:

| | 0.4.11 | 0.4.12 |
|---|---|---|
| Binary | 7,901,280 bytes | 7,917,776 bytes (+16.5 KB) |
| Replay render | 6 ms | 6 ms |
| Startup | 5.6-6.8 ms | 5.2-6.4 ms |
| UI CPU while animating | 1.44-2.63% | 1.60-2.73% |
| UI memory, tool server memory | 7.8-7.9 MB, 2.5 MB | 7.8-7.9 MB, 2.5 MB |

UI CPU followed the host's load in both, round by round.

## 0.4.11 (2026-12-15): a streaming reply costs a third of the CPU, tazuna wakes a sixth as often at rest, and a large repository no longer holds the screen

Brings 0.4.10's fix too (not released on its own): Esc and ctrl-c stop a running shell command, with everything it started.

- **Finished replies and your messages keep their rendered rows between frames.** Every frame parsed and wrapped the
  markdown of the whole conversation again, so a frame cost more the longer the conversation ran: 1.90 ms at 60 turns,
  now 0.52 ms (`frame_cost`; 0.95 → 0.30 ms at 30 turns, 0.34 → 0.15 ms at 10). A live reply, tools and spinners are
  drawn fresh; the cache is keyed on everything the rows come from, and a test compares its rows with a fresh render.
- **Streamed text, the spinner and clocks paint at most 30 times a second.** While a reply streamed, every 16 ms tick
  painted, each piece twice (the piece, then the fields built before it came). Keys, the mouse and effects still paint
  at once; text that arrives between paints waits for the next one.
- **Fewer system calls a frame and a token.** The terminal's size is read with one ioctl on stdout (crossterm opened
  /dev/tty for each of ratatui's asks, one a frame); the session log takes each event in one write (one per JSON piece
  before); on a terminal without true colour (Terminal.app) a run of cells reuses the last colour fitted.

Ten minutes of steady work, the PC benchmark's sustained protocol (60 turns 10 s apart, own loop, local simulator),
0.4.10 / 0.4.11 / 0.4.11 / 0.4.10 on AC with the Mac otherwise idle, M5 Pro (`bench/realwork/pc-ab-sustained-0411-mac.jsonl`,
`bench/pc_ab_sustained.py`). Claude Code from the same protocol the night before (`bench/PC.md`):

| | 0.4.10 | 0.4.11 | Claude Code |
|---|---|---|---|
| CPU over ten minutes | 31.9 / 33.6 s | **11.4 / 11.2 s** | 11.5 s |
| RSS at turn 60 | 28.9 / 28.9 MiB | 28.8 / 28.8 MiB | 233.8 MiB |
| Wakeups a second | 57.1 / 57.0 | 59.1 / 59.1 | 43.3 |
| Bytes to the terminal | 4.11 / 4.10 MB | 3.84 / 3.85 MB | |

The wakeups rise because the loop's 16 ms poll comes round sooner when a pass paints nothing. The cache alone, measured
earlier the same day with the Mac in use (0.4.10 / cache / cache / 0.4.10, `pc-ab-sustained-cache-mac.jsonl`): 30.6 /
19.8 / 16.2 / 28.9 s.

- **At rest the loop waits up to 100 ms for input, not 16.** Nothing moves then (no run, effect, background task, retry or
  list loading, nothing owed to the screen): a key or the mouse still wakes it at once, and only a background thread's
  message or a clock's next second waits up to 100 ms. The 16 ms tick woke tazuna about 57 times a second doing nothing.
  250 ms everywhere was tried on 0.4.8 and not kept, for the wait it put on messages and animations; here anything that
  moves keeps 16 ms.

The PC benchmark's idle check (`bench/pc_ac.py ... idle`: 30 s at rest in a 120x40 terminal after 5 s to settle, no model
calls), five rounds each, alternating, on AC (`bench/realwork/pc-ac-idle-0411-mac.jsonl`, `pc-ac-idle-rest-mac.jsonl`):

| Median of 5 | 0.4.11 without | with the rest wait | Claude Code (0.4.9's round) |
|---|---|---|---|
| Wakeups a second | 56.4 | **9.8** | 13.8 |
| Package wakeups a second | 38.6 | **6.4** | 3.7 |
| CPU | 0.120% | 0.086% | 0.324% |
| RSS, ready after | 14.4 MiB, 55 ms | 14.4 MiB, 56 ms | 172.9 MiB |

- **A large repository no longer holds the screen.** The work tree at the start of a conversation (git status) and the
  files for `@` (git ls-files) are read on threads: at 100,000 files git status took 105 ms and the first frame waited for
  it. A run waits for that snapshot before it starts, so what it changed is still counted from before it. At the end of a
  turn git status ran three times on the screen's thread (what the turn changed, the run log's summary, the files panel):
  now once, and the files panel's list comes from a thread.

The PC benchmark's repository screen (`bench/pc_repo.py`'s generated repositories; `bench/pc_ab_repo.py` alternates the
builds), five launches each, the time until a key typed at the first frame shows (`bench/realwork/pc-ab-repo-files-git-mac.jsonl`,
`pc-ab-repo-small-git-mac.jsonl`):

| Median of 5 | before | after |
|---|---|---|
| 100,000 tracked files | 187 ms (first frame 169) | **91 ms** (first frame 46) |
| One file | 65 ms | **56 ms** |

The first launch after copying the new binary took 155 ms (macOS checks a new binary); the other four 74-92 ms. Claude Code
showed 107 and 104 ms in 0.4.9's round, on battery; these runs were on AC, so the two are not set side by side. Git on the
screen's thread per turn, from a git shim's log in pc_ac's scripted session on the 100,000-file repository
(`bench/pc_git_turns.py`, `pc-git-turns-files-before-mac.jsonl` and `-after-`): at the end of a turn 380 ms before, 195 ms
after (one git status, the log's `diff --shortstat`). Still on it: the snapshot when a message is sent (about 125 ms
there), which has to be taken before the agent can change a file. The session before the change failed the bench's answer
check twice, its screen caught in that pause; after it, it passed twice.

Tier 0, the free parts (nothing sent to a model changed: no Haiku probe), four alternating rounds with the rest wait in:

| | 0.4.10 | 0.4.11 |
|---|---|---|
| Binary | 7,868,176 bytes | 7,884,704 bytes (+16.5 KB) |
| Replay render | 5-6 ms | 5-7 ms (median 5) |
| Startup | 5.6-6.3 ms | 6.3-6.7 ms |
| UI CPU while animating | 2.59-3.46% | 2.10-2.52% |
| UI memory, tool server memory | 7.8-7.9 MB, 2.5 MB | 7.7-7.9 MB, 2.5 MB |

Startup is within what 0.4.10 itself showed across two sessions that day (5.6-6.6 ms); before the rest wait, 0.4.11 started
in 6.1-6.3 ms against 6.0-6.6. With the large-repository change the binary is 7,901,280 bytes (+33.1 KB on 0.4.10); three
more alternating rounds: startup 5.8-6.3 ms both, render 5-6 ms, UI CPU while animating 2.43-2.59% against 3.28-3.46%.

## 0.4.10 (2026-12-15): esc stops a running command

- **Esc and ctrl-c stop a running shell command, with everything it started.** A stop ended the turn, but the command
  kept running, outlived tazuna and ran to its end, on both paths (the PC benchmark's external-command check,
  `bench/PC.md`). The lean tool server's bash now watches for the stop while the command runs and kills its process group,
  as the timeout already did. The own loop's engine passes its stop through. On the Claude path the tool server reads
  requests on a thread of its own and acts on claude's `notifications/cancelled`; it read one request at a time and
  dropped notifications. The model gets the output so far and `[stopped by the user; the command and everything it
  started were killed]`.
- **Quitting mid-command no longer leaves the command running.** On the Claude path the tool server kills its command
  once claude is gone (stdin closed). A busy own-loop engine is now stopped and given up to 500 ms to end before tazuna
  kills it (ctrl-d during a run).

One fixed script starts a 12-second sleep and waits for it; one Escape 250 ms after both processes are seen, then a
follow-up prompt; three trials per setup on AC, M5 Pro, local simulator, Claude CLI 2.1.346
(`bench/realwork/pc-edge-external-ac-0410-mac.jsonl`, 0.4.9 in `pc-edge-external-ac-049-mac.jsonl`):

| | 0.4.9 | 0.4.10 | Claude Code |
|---|---|---|---|
| Command and its sleep stopped, own loop / Claude path | 0/3, 0/3 | 3/3, 3/3 | 3/3 |
| Both gone after the Escape, own loop / Claude path | not within 4 s | 53-54 ms / 51-52 ms | 106-108 ms |
| Follow-up answered | 3/3 | 3/3 | 3/3 |
| Left after tazuna's exit | the command, which finished | nothing | nothing |
| Exit time | 15-19 ms | 16-19 ms | 268-277 ms |

Processes are sampled every 50 ms, so 51-54 ms is the first sample. Quitting with ctrl-d while the command ran (one
trial per path): 0.4.9 left it running; 0.4.10 ended it 44 ms (own loop) and 80 ms (Claude path) after the key.

Tier 0, without the Haiku probe (no prompt or tool schema changed, so input tokens cannot move), against 0.4.9 built the
same way, four alternating rounds: binary 7,851,600 to 7,868,176 bytes (+16.6 KB); tool server memory after the
handshake 2.3 to 2.5 MB (the reader thread); render 6 ms both; startup 6.4-7.1 against 5.0-6.8 ms and UI CPU while
animating within noise (both drifted from about 1.8% to 3.6% over the rounds, and matched once the order was reversed).

## Mac AC validation on 0.4.9, 2026-12-14 (bench only)

[Methods and 129 rows](bench/PC.md#ac-validation-2026-12-14). M5 Pro, 10 idle windows of 30 seconds per CLI:
tazuna 14.43 MiB RSS, 0.171% of a core and 57.12 interrupt wakeups/s; Claude Code 2.1.346 172.95 MiB, 0.324%,
13.83/s. Both tazuna paths stopped a local stream and recovered before the original deadline in 3/3 trials each.
Three scripted sessions per setup, about 41 seconds each: median working peak RSS 33.08 MiB own loop, 200.14 MiB
via Claude, 204.95 MiB stock Claude Code; CPU time 1.130, 1.509 and 0.907 s respectively. No paid calls.

## Mac quiet-window energy pilot on 0.4.9, 2026-12-14 (bench only)

[Method and 51 rows](bench/PC.md#quiet-window-energy-pilot-2026-12-14), M5 Pro on battery. Three accepted windows per
cell. macOS process-tree estimates: default tazuna idle 0.479 mW, Claude Code 2.1.346 0.825 mW, pi 0.015 mW. Median
energy over a local five-second wait and five-second stream: own loop 163.94 mJ, tazuna via Claude 200.97 mJ, stock
Claude Code 162.41 mJ. The own loop and stock were too close to call. A separate whole-Mac control vs tazuna idle
comparison changed sign (−234, +77, +92 mW); no battery-life conclusion. No paid calls.

## Mac large workloads, input and resume on 0.4.9, 2026-12-14 (bench only)

[Screen and raw data](bench/PC.md#large-input-and-output-2026-12-14), M5 Pro on battery. The own loop used 11.47%
of a core for a 1,000-line stream and 18.26% for a fenced 1,000-change diff (Claude Code 4.32% and 4.83%).
A verified 1 MiB paste took 117 ms to echo the following marker, vs 82 ms on Claude Code. Both tazuna paths
returned 2,491 of 10,000 records in one file read, all 10,000 in ten pages. Streaming key echo P95 over 300 keys
per setup: 1.18 ms own loop, 1.36 via Claude, 3.24 stock. Median input after a fresh-process 100-turn resume:
148/154/112 ms. Tazuna startup to displayed input: 96 ms on one file, 224 ms on 100,000, 98 ms on 10,000 commits.
Only offline synthetic workloads; no paid calls.

## Mac concurrency screening on 0.4.9, 2026-12-14 (bench only)

[Simultaneous local streams](bench/PC.md#concurrent-interactive-sessions-2026-12-14), M5 Pro on battery, 84 groups,
366 verified sessions. Median aggregate streaming RSS for 1/3/5/10 sessions: own loop 23.8/71.2/118.6/238.5 MiB,
tazuna via Claude 185.7/558.9/932.8/1862.9, Claude Code 2.1.346 195.4/587.1/977.3/1958.8. At ten sessions,
streaming CPU was 33.8/47.2/31.5% of one core respectively. Idle interrupt wakeups/s: 593/593/164, versus pi's 3.
OMP and OpenCode stopped at three sessions under the memory budget. No paid calls.

## Mac conversation growth on 0.4.9, 2026-12-14 (bench only)

[100 turns in one live terminal](bench/PC.md#100-turn-interactive-sessions-2026-12-14), M5 Pro on battery, 3 sessions
each, 1,800 verified synthetic turns in total. Median RSS after turn 1 → 100: tazuna own loop 24.1 → 29.5 MiB,
tazuna via Claude CLI 187.8 → 200.7 MiB (one run ended at 237.1), Claude Code 2.1.346 198.4 → 224.3 MiB.
Median home growth after exit: 1.73, 4.45 and 0.84 MiB respectively, vs pi 0.16 MiB. No paid calls.

## Mac startup validation and simulated work on 0.4.9, 2026-12-14 (bench only)

[Protocol and raw rows](bench/PC.md#single-input-validation-and-local-workloads-2026-12-14). M5 Pro, AC power.
Single input probe, 20 launches each: tazuna median 106.8 ms to show input (p95 117.9), Claude Code 109.7 (116.4).
48 headless trials, 3 per cell, local server only. Median peak RSS on the same streamed reply: own loop 20.3–21.4 MiB
across three API formats, tazuna on the official Claude CLI 184.7, stock Claude Code 168.4. With a verified file read
first: 21.3–21.5, 189.3 and 176.7 MiB. Live terminal pilot (18 complete, OMP's 3 extra-call runs excluded): own loop
23.7 MiB median RSS while streaming, 5.06% of one core and 17,039 terminal bytes over two seconds; Claude path
185.4 MiB, 7.09%, 17,035 bytes; stock Claude Code 195.8 MiB, 4.23%, 2,387 bytes. No paid model calls.

## Mac footprint screening on 0.4.9, 2026-12-14 (bench only)

[Methods, comparison and raw rows](bench/PC.md): M5 Pro, 48 GiB, macOS 26.6, normal use, 22 installations,
19 interactive CLIs, five launches each and three 15-second idle windows. Tazuna: 7.49 MiB installed (312.22 MiB
with Claude Code 2.1.346), median 77.6 ms to first text, 97.3 ms to display typed input, 137.3 MiB sampled peak
through input, 14.4 MiB idle RSS, 0.176% of one core idle, 56.8 interrupt wakeups/s and 21.6 ms to exit. Lowest
idle RSS in this screen (next: Dirge 33.5 MiB); not the lowest CPU or wakeups. No model requests. Preliminary:
the Mac switched to battery during the round, and a shorter input retry changed four other CLIs' timings.
A detached Hermes gateway from the pilot was not in its measured tree; exclude Hermes resource totals.

## 0.4.9 (2026-12-14): lower idle CPU in the terminal

The live terminal skips unchanged frames instead of redrawing about 60 times a second while idle. It still checks
for input and model updates every 16 ms, animates during work, and refreshes the clock, cache countdown and branch.

**Median idle CPU fell from 1.79% to 0.20% of one core** on an M5 Pro Mac. Median idle memory was 14.5 MiB both ways
and first visible text took 102 vs 105 ms. Three launches each of 0.4.8 and the same build with this patch, alternating
order, in an answering 120×40 terminal (seconds 5–10, no model calls, Claude CLI 2.1.346). Individual CPU readings:
1.79/1.79/1.79% vs 0.00/0.20/0.20%; the sampler resolves about 0.20 percentage points in that window.

## Footprint after updating the installed CLIs, 2026-12-14 (bench only)

Rechecked the Mac's install channels: tazuna's release updater (the command on PATH was 0.1.267, earlier UI tests already
used the tagged 0.4.8), the Claude, Codex and OMP updaters, pi's npm `latest`, Freehand's uv install, and the refreshed
`anomalyco/tap/opencode-v2` formula. Reran both panels with the versions below. Same M5 Pro, 48 GiB, macOS 26.6; medians
of three fresh launches or tasks per setup. No Windows or Linux measurements in this round.

| Terminal | First text, ms | Launch peak RSS, MiB | Idle RSS, MiB | Idle CPU | Tiny-fix peak RSS, MiB | Tiny-fix CPU, s |
|---|---:|---:|---:|---:|---:|---:|
| tazuna 0.4.8 | 233 | 139.4 | 14.4 | 1.39% | 18.9 own loop / 195.5 Claude CLI | 0.1 / 0.2 |
| Freehand 0.1.5 | 360 | 55.7 | 55.7 | 1.19% | 56.7 | 0.1 |
| Codex 0.177.4 | 273 | 136.7 | 102.0 | 1.77% | — | — |
| pi 1.10.0 | 149 | 139.7 | 139.7 | 0.00% | 148.4 | 0.3 |
| Claude Code 2.1.346 | 90 | 176.8 | 171.7 | 0.39% | 200.6 | 0.3 |
| OpenCode 2.5.1 | 1,254 | 559.8 | 559.8 | 0.99% | 464.0 | 1.2 |
| OMP 19.6.1 | 1,357 | 732.5 | 732.5 | 0.99% | 693.1 | 1.0 |

[Idle measurements](bench/realwork/idle-048-updated-mac.jsonl): same offline 120×40 PTY and seconds 5–10 as below.
Claude Code went from 230.0 to 171.7 MiB idle and painted first; tazuna still settled at 14.4 MiB. First visible text
is not time to a usable composer. Peaks are sampled and can miss short-lived helpers.

[Active measurements](bench/realwork/fp-048-updated-mac.jsonl): same headless Python fix and model routes as December 11.
All 21 runs made the fix: 6 Claude-plan runs (Haiku 5.5 low; guard reported no overage), 15 Qwen-plan runs (DeepSeek V4.1
Flash 1017 high); no retries or judge. Codex was not in the active comparison. OpenCode's active peaks varied from 459.3
to 652.0 MiB, so its median is not an upper bound. This measures harness memory, not memory for local model inference.

### Why first visible text and idle CPU differ

**First visible text (FVT): the original numbers are accurate for a terminal that doesn't answer capability queries.**
Before its first draw, tazuna's default theme asks the terminal for its background and device attributes (OSC 11 and DA1;
`ui::terminal_background`). On a local terminal it waits up to 150 ms. The original PTY only answered cursor-position
requests. Thus the timeout counted as startup, even though tazuna was waiting rather than drawing. `claude auth status`
can add to the launch memory peak, but the live UI refreshes login status on a background thread; the timing difference
below does not require blaming that subprocess.

Same installed releases and empty repo on the M5 Pro, three launches each. The [second PTY](bench/realwork/idle-048-updated-responsive-mac.jsonl)
also answered the background, device-attribute and keyboard queries. Idle CPU is percent of **one core**, sampled over
seconds 5–10 originally and 5–25 in the follow-up (longer to reduce rounding). Medians:

| Terminal | First text: original → answering PTY | Idle CPU: original → answering PTY |
|---|---:|---:|
| tazuna 0.4.8 | 233 → 94 ms | 1.39 → 1.84% |
| pi 1.10.0 | 149 → 148 ms | 0.00 → 0.00% |
| Claude Code 2.1.346 | 90 → 91 ms | 0.39 → 0.30% |

Answering the queries removed 139 ms from tazuna's median: it painted before pi and within 3 ms of Claude Code, not a
meaningful lead for either on three launches. Neither scenario measures time to accept input or time to a model reply.

**Idle CPU: yes, it was higher than five of the six peers in both rounds.** In `run_live` the screen is drawn, input is
polled for 16 ms, and a timeout starts the loop again, *including the draw*, even with no input or model events. That's
roughly 60 opportunities a second to rebuild and diff an unchanged frame. In a [one-line diagnostic A/B](bench/realwork/idle-048-poll-ab-mac.jsonl)
on tag `v0.4.8`, changing only that poll timeout from 16 to 250 ms cut median idle CPU from **1.54% to 0.15%** (three
launches per arm, alternating order, answering PTY, seconds 5–25). That identifies idle loop frequency as the main cost
here, not model inference. pi's 0.00% means below sampling resolution, not literally zero. The slower poll was not
shipped: it could delay model/status events and animations. Skipping unnecessary idle draws while waking promptly for
work is the optimization worth testing.

## Interactive terminal footprint, 2026-12-14 (bench only)

Apple M5 Pro, 48 GiB, macOS 26.6. Three launches per installed CLI in rotating order, one at a time; tazuna from the
0.4.8 release worktree. Same 120×40 terminal, empty repo, fresh config, no prompt, external connections blocked, no model
spend. Trust/onboarding preconfigured; Codex `--no-daemon` and OpenCode `--standalone` keep their servers in the measured
process tree. These are medians of three runs ([raw rows](bench/realwork/idle-048-mac.jsonl)). First text can be a splash,
not necessarily a ready prompt. Peak is **sampled** tree RSS, not unique physical RAM; short-lived helpers can be missed.
Idle is seconds 5–10 at the opening screen. CPU is percent of one core; 0 means below sampling resolution.

| Terminal | First text, ms | Peak RSS, MiB | Idle RSS, MiB | Idle CPU |
|---|---:|---:|---:|---:|
| tazuna 0.4.8 | 235 | 98.3 | 14.4 | 1.98% |
| Freehand 0.1.3 | 355 | 55.6 | 55.6 | 1.98% |
| Codex 0.167.0 | 270 | 128.8 | 95.8 | 2.16% |
| pi 1.7.0 | 149 | 140.7 | 140.7 | 0.00% |
| Claude Code 2.1.332 | 162 | 230.0 | 230.0 | 0.98% |
| OpenCode 2.4.3 | 1,350 | 652.6 | 652.6 | 1.96% |
| OMP 19.4.0 | 1,415 | 759.8 | 759.8 | 0.98% |

Tazuna settled at 14.3–14.4 MiB, about 1/16 of Claude Code, but was neither the fastest to paint nor the lightest at
startup: its sampled peaks ranged from 90.6 to 127.4 MiB. A separate unscored trace saw `claude auth status` at launch.
These are live terminal UIs before sending a message, not the headless replay first frame or the peak while **doing work**.
This first round used the December 11 Mac measurements for the active comparison; the updated-CLI round above supersedes it.

## 0.4.8 (2026-12-14): the 0.4.7 release again (Windows test fix)

0.4.7 stayed in draft: the Windows build's test of the path change put a Windows path, backslashes unescaped, into a
JSON request, which did not parse. The test now builds the request as JSON. This release carries everything in 0.4.7
below to `tazuna update`; the desktop app 0.4.8 already carries the same core. Nothing else changes: no metric moves.

## 0.4.7 (2026-12-14): the Claude path is no longer told to test narrowly; lean file tools start at the project root

- **The Claude path no longer tells claude to run only the tests that cover its change.** In the 2026-12-12/13 grid
  (below) every Go PR tazuna lost against Claude Code was a partial fix: a second code path left as it was (caddy's
  Dispenser, k6's archive and cloud commands, prometheus's String(), terraform's child modules), and the model, told to
  test narrowly, never ran the tests that would have shown it (`bench/realwork/why_failed.py` rebuilds and grades a run).
  tazuna's own final check is unchanged (the changed packages' tests), and the narrow-checks rule still goes out where
  that check cannot cover the repo. `TAZUNA_TEST_SCOPE_RULE=1` brings the rule back.
- **read, write and edit no longer follow a `cd`.** The lean file tools (the Claude path's lean profile, which tazuna
  picks in a repo without CLAUDE.md, AGENTS.md or .claude config, and the own loop) resolved a relative path against
  bash's current directory. Haiku 5.5 low wrote a task's answers.json into `data/obs/` after `cd data/obs`, and into a
  /tmp scratch folder after working there; each run said it was done and scored 0. A relative path now starts at the
  project root, as the three tools' descriptions say; after a `cd`, the tool's answer adds where the path went
  (`[answers.json is from the project root (...), not from bash's directory (...)]`). Absolute paths are unchanged. The
  own loop's edit permission check (edits mode) resolves a path the same way, so it judges the file the tool writes.

**The test rule, on the six Go PRs** (hidden tests from the merged fixes, 3 runs a task: hidden tests passed of 72, and in
brackets the runs that passed all of theirs, of 18; one number per round, on the Mac. "Without" ran the path-change build
with the rule off, at Haiku low this release):

| | with the rule | without | Claude Code 2.1.332 |
|---|---|---|---|
| Haiku 5.5 low | 49 (9) | 56 (10) | 57 (12); 54 (10) the night "without" ran |
| Haiku 5.5 medium | 52 (9); 58 (11) | 53 (9) | 60 (12); 57 (11) |
| Sonnet 5.5 low | 51 (7); 51 (7); 54 (9) | 55 (10); 54 (9) | 57 (11); 52 (11) |
| Opus 5.5 medium | 61 (12); 63 (12) | 64 (12) | 63 (12) |

Identical rounds move 4-6 hidden tests, so no row alone settles it; the four together, one mean per setup: 218 with the
rule, 227.5 without, Claude Code 231.5 (of 288). Time, sums of task medians: Sonnet low +22% (16.4 against 13.4 min),
Opus medium -8%, Haiku low +13%; cost within 7% except Haiku low, +32% ($0.29 against $0.22). A rewording that kept the
narrow testing and dropped only the hand-off to tazuna's check scored 49 (8) at Sonnet low: the narrow testing itself
kept the model from the second path. Switching off the cover-all rule or the explorer as well (Haiku medium, Sonnet
low, 18 runs each) did no better.

**The path change**, on the 8 tasks-shapes tasks (4 builds from a spec, 4 analyses over data files; hidden checks), against
0.4.5:

| Claude path, lean profile, Haiku 5.5 low | path change | 0.4.5 |
|---|---|---|
| runs | 40 (5 a task) | 40 (3 a task earlier the same day, 2 beside the change) |
| checks passed | 679/680 | 644/680 |
| runs that scored 0 | 0 | 3 (climate 2, finance 1) |
| time, sum of task medians | 13.3 min | 13.9 min |
| tool uses / cache reads / output | 78 / 2.06M / 185k | 81 / 2.29M / 185k |
| cost at API prices, sum of task medians | $0.164 | $0.171 |

Own loop, DeepSeek V4.1 Flash 1017 high on Qwen Cloud's Token Plan, 2 runs a task: 265/272 checks against 272/272, 46.8
against 44.0 minutes, 232 against 210 calls (within the spread of 2 runs: one task took 7 and 19 minutes in the same
arm). The new note came up in 1 of 16 runs (DeepSeek mostly gives absolute paths); the two runs below full marks never
met it. On the six Go PRs, against a fresh 0.4.5 arm interleaved:

| | Claude path, lean forced, Haiku 5.5 low, 2 runs | own loop, DeepSeek V4.1 Flash 1017 high, 3 runs |
|---|---|---|
| hidden tests, change / 0.4.5 | 34/48 / 35/48 | 59/72 / 58/72 |
| runs passing all, change / 0.4.5 | 6/12 / 6/12 | 12/18 / 12/18 |
| time, sum of task medians | 40.3 / 46.0 min | 30.2 / 32.0 min |
| cost at API prices / calls | $0.191 / $0.192 | 345 / 335 calls |

Level on both paths. The note came up in one Claude run of 12 (prometheus, passed): after `cd promql/parser` the model
edited `promql/parser/parse.go`, a path from the root that 0.4.5 would have looked for under the subfolder and missed.

**Tier 0** (`bench/tier0.jsonl`): binary 7,851,600 bytes (+16 against 0.4.5), first turn 3,009 input tokens against 2,982
(the three tool descriptions), startup 6.3 ms, replay 6 ms, UI 7.8 MB, tool server 2.4 MB: level.

## The Claude grid, the own loop on Qwen, and why tazuna lost, 2026-12-12 to 14 (bench only)

The first full cross-harness rounds since November, on the Mac, as the baseline for the next ones: tazuna's path-change
build (0.4.7 without the test change; `--trust --no-boss`) against Claude Code 2.1.332 at Haiku, Sonnet and Opus 5.5 at
low, medium and high, and tazuna's own loop against pi 1.7.0, OMP 19.4.0, OpenCode 2.4.3 and Freehand 0.1.3 on DeepSeek
V4.1 Flash 1017 through Qwen Cloud's Token Plan. 14 tasks: the 8 tasks-shapes exercises (408 checks) and the six Go PRs
(72 hidden tests), 3 runs a task per side. Time and cost are sums of task medians, cost at API prices.

**Claude path against Claude Code** (`bench/realwork/claude-grid.sh`):

| setup | side | exercise checks | all passed | min | $ | Go PR hidden tests | all passed | suite failed | min | $ |
|---|---|---|---|---|---|---|---|---|---|---|
| Opus high | tazuna | 408/408 | 24/24 | 25.0 | 5.84 | 62/72 | 12/18 | 6 | 68.2 | 7.07 |
| | Claude Code | 408/408 | 24/24 | 26.8 | 6.55 | 65/72 | 13/18 | 6 | 61.8 | 7.54 |
| Opus medium | tazuna | 408/408 | 24/24 | 18.5 | 3.96 | 61/72 | 12/18 | 6 | 50.5 | 5.41 |
| | Claude Code | 408/408 | 24/24 | 17.0 | 4.77 | 63/72 | 12/18 | 6 | 56.8 | 6.09 |
| Opus low | tazuna | 408/408 | 24/24 | 8.5 | 2.15 | 60/72 | 12/18 | 6 | 18.2 | 2.66 |
| | Claude Code | 402/408 | 23/24 | 7.8 | 2.47 | 61/72 | 10/18 | 8 | 26.0 | 3.17 |
| Sonnet high | tazuna | 408/408 | 24/24 | 14.5 | 2.12 | 60/72 | 11/18 | 7 | 35.1 | 2.57 |
| | Claude Code | 408/408 | 24/24 | 14.9 | 2.48 | 63/72 | 14/18 | 6 | 34.7 | 2.84 |
| Sonnet medium | tazuna | 407/408 | 23/24 | 7.9 | 1.26 | 57/72 | 11/18 | 6 | 16.0 | 1.35 |
| | Claude Code | 405/408 | 23/24 | 7.7 | 1.40 | 56/72 | 11/18 | 6 | 19.2 | 1.43 |
| Sonnet low | tazuna | 406/408 | 23/24 | 6.2 | 0.98 | 51/72 | 7/18 | 8 | 13.6 | 1.25 |
| | Claude Code | 407/408 | 23/24 | 6.1 | 1.19 | 57/72 | 11/18 | 6 | 13.7 | 1.32 |
| Haiku high | tazuna | 407/408 | 23/24 | 29.6 | 0.72 | 58/72 | 8/18 | 10 | 47.7 | 2.21 |
| | Claude Code | 408/408 | 24/24 | 26.0 | 0.55 | 57/72 | 11/18 | 7 | 56.9 | 1.63 |
| Haiku medium | tazuna | 396/408 | 22/24 | 18.1 | 0.23 | 52/72 | 9/18 | 9 | 31.5 | 0.61 |
| | Claude Code | 403/408 | 22/24 | 20.1 | 0.26 | 60/72 | 12/18 | 6 | 39.5 | 0.65 |
| Haiku low | tazuna | 406/408 | 23/24 | 12.6 | 0.16 | 49/72 | 9/18 | 8 | 22.0 | 0.22 |
| | Claude Code | 401/408 | 23/24 | 15.1 | 0.21 | 57/72 | 12/18 | 6 | 22.4 | 0.24 |

- The exercises do not separate the two (3,654 against 3,650 of 3,672 checks). On the Go PRs tazuna trailed, 510 against
  539 of 648, most at Sonnet low and Haiku low and medium: the partial fixes 0.4.7 addresses (above).
- tazuna cost less in 8 of 9 setups (Haiku high: +31% on the exercises, +36% on the Go PRs).
- "Suite failed" counts runs where a test of the repo's own suite failed afterwards; hugo's two tasks fail one in every
  run of both sides, so 6 is the floor.
- The leak scan flagged one pair: Claude Code at Opus high on terraform (`local`), counted above.

**The own loop against the others**, DeepSeek V4.1 Flash 1017 on Qwen Cloud's Token Plan, all through the bench relay in
the Mac jail, 6 runs at once (`ownloop-round.sh`):

| at high | exercise checks | all passed | min | calls | Go PR hidden tests | all passed | min | calls |
|---|---|---|---|---|---|---|---|---|
| tazuna | 408/408 | 24/24 | 43.9 | 231 | 56/72 | 12/18 | 27.8 | 304 |
| pi | 408/408 | 24/24 | 42.5 | 184 | 59/72 | 12/18 | 53.3 | 367 |
| OMP | 408/408 | 24/24 | 54.7 | 211 | 58/72 | 12/18 | 52.5 | 385 |
| OpenCode | 401/408 | 23/24 | 53.6 | 236 | 56/72 | 11/18 | 63.8 | 471 |
| Freehand | 407/408 | 23/24 | 64.7 | 258 | 57/72 | 11/18 | 61.2 | 411 |

| at off (thinking off; Freehand refuses it for this model) | exercise checks | all passed | min | calls (median a run) |
|---|---|---|---|---|
| tazuna | 357/385 | 16/23 | 20.7 | 34 |
| pi | 374/408 | 14/24 | 16.8 | 20 |
| OMP | 311/368 | 10/22 | 34.1 | 24 |
| OpenCode | 355/384 | 14/23 | 37.5 | 19 |

- At high the five are level on quality. tazuna finishes the Go PRs in half the others' time; pi takes the fewest calls
  on the exercises.
- At off tazuna has the most full marks, with a long tail: a run can chase a check it set itself (one analysis spent
  about 50 calls on a wrong assertion of its own while its answers were right; one TypeScript build took 371 calls, one
  Python build hit the 45-minute limit). On the Go PRs at off every harness hit the 45-minute limit in most first runs
  (tazuna finished 0 of 6, pi 2, OpenCode 2, OMP 1); the second and third runs were dropped.
- Qwen's DeepSeek has three levels in practice: none, high and max (low and medium think as much as high,
  `bench/effortprobe.py`).
- The leak scan flagged 8 own-loop Go-PR pairs of this round, counted above: tazuna, pi (hugo-template-return), OMP
  (terraform), OpenCode (k6, terraform) and Freehand (hugo-section-slug, k6, prometheus). tazuna's is a false hit (the
  pattern reads Go's shared download folder, `gomod/cache/`, as another task's module cache); OpenCode's terraform pair
  matched the hidden tests' names and the bench's git history and may be real; the others are not checked yet. Times
  and calls do not depend on them.

**Follow-ups** (no change kept beyond 0.4.7's):

- *Why the own loop took 25% more calls than pi on the exercises.* Fresh, it took 22.9 calls an analysis run against 31
  in the round (pi: 23): mostly noise. With the cover-all rule off (`TAZUNA_NO_COVER_ALL`, 8 exercises x 3 runs x 2
  arms at high, `ownnc-round.sh`): analyses 22.8 against 22.9 calls, 141/147 against 147/147 checks; builds 31.1
  against 36.0 calls (15 to 68 in either arm), 261/261 both. The rule stays.
- *A nudge for the long tail at off*: not built. A note at thinking off reads as an order to stop (0.1.236's pass note),
  and at high tazuna's calls are level with the others.
- *The final check's time on the Claude path*: 1-4% of run time in every grid setup, and a second fix round in about 1
  run of 40. Nothing to gain.
- *Context Mode* (mksglu/context-mode 2.2.20, a Claude Code plugin that keeps big tool outputs in a local store and hands
  the agent what it searches for; `cm-round.sh`, `an-cm.sh`, Haiku 5.5 low). Its MCP server loads only without
  `--strict-mcp-config`, so tazuna's arm ran a bench-only build without it:

  | | calls | cost | hidden tests or checks |
  |---|---|---|---|
  | Go PRs, tazuna with it against without, 14 runs paired by task and run | +28% | +52% | 41 against 46 of 55 |
  | Go PRs, Claude Code with it against without, 16 runs | +28% | +1% | 49 against 52 of 68 |
  | 4 analysis exercises, tazuna, 3 runs each | +57% (13.8 against 8.8) | +23% | 147 against 146 of 147 |

  It cut reads as small as the task's 4 KB README, and the model searched its store for the rest. Big outputs are
  4-11% of what tazuna's Claude runs re-read (the grid's recordings), so there was little to save. Not adopted.
- *A warm Go build cache per run*: every Go run now starts from a clone of a cache built once per task base commit
  (`run.py`, `measure_warm.py`): the first compile of the graded packages 35-53% shorter on hugo and terraform (4-7 s);
  the CPU load of 6 runs at once came from the tests, not the builds, so Go rounds on the Mac run 4 at once.

Spend: 1,128 Claude-plan runs ($329 at API prices; the guard paused at 95% of the 5-hour window and stopped at 99%, the
week capped by the user), 311 Qwen-plan runs.

## 0.4.6 (2026-12-13): a stop says "Stopping…", and its time is recorded

A stop that took 8.7 s looked like clicks that did nothing: the window showed no sign of it. Stop and a held message's
Send now now say "Stopping…" until the reply ends; a click again still stops at once. The desktop app 0.4.7 carries this
core. Each stop's record in the session recording now says where its time went (`tazuna_stop`: the click's way to the
core, the time to the run's end, and on a hard stop the kill, the wait for the process and tazuna's own part), so a
slow one can be traced. Nothing changes in what runs, what is spent, or what is sent: no metric moves.

## Footprint, Tier 0 and a work-shape pilot, 2026-12-11 (bench only)

The first measurements since the 2026-11-28 rounds (tazuna 0.1.235), on the Mac (the bench VM was offline), for tazuna
0.4.5 against 0.1.235, both built from their tags.

**Footprint.** A whole agent run on one tiny Python fix (`bench/realwork/fp_045.py` over `bench/agent_footprint.py`, 3 runs
each, every run fixed the bug). The own-loop rivals ran DeepSeek V4.1 Flash 1017 at high on Qwen Cloud's Token Plan, the
Claude side Haiku 5.5 low with an empty claude config folder:

| setup | peak memory | CPU |
|---|---|---|
| tazuna 0.4.5 own loop / 0.1.235 | 18.3-18.5 MB / 18.0-18.5 MB | 0.1 s |
| tazuna 0.4.5 on the claude CLI 2.1.332 / 0.1.235 | 256-258 MB / 256-257 MB | 0.6 s |
| Claude Code 2.1.332 | 250-288 MB | 0.7 s |
| Freehand 0.1.3 | 56 MB | 0.1 s |
| pi 1.7.0 | 144-146 MB | 0.3 s |
| OpenCode 2.4.3 | 592-763 MB | 1.4 s |
| OMP 19.4.0 | 640-678 MB | 0.9 s |

No version since 0.1.235 added memory on either path. OMP is about twice its 2026-11-28 figure (302-329 MB, 19.2.1 on the
Linux VM; partly the machine).

**Tier 0** (`bench/tier0.jsonl`, two rows): binary 7.85 MB against 7.01 MB (+12%; 3.63 MB at 0.1.11 on this Mac), first
frame 6.3 against 7.1 ms, replay render 5 against 7 ms, UI 7.9 against 7.8 MB, tool server 2.3 against 2.4 MB, first turn
2,982 against 2,979 input tokens. UI CPU 3.9% against 4.7% while other work ran on the Mac (1.7-2.1% in October's rows).

**A work-shape set** (`bench/realwork/tasks-shapes`, built by `build_shapes.py` from fixed seeds; ROADMAP decision
2026-12-11): 4 builds from a written spec with hidden acceptance tests (a Go booking API, 17 checks; a Node URL shortener,
24; a Python static-site generator, 23; a TypeScript cron library, 23) and 4 analyses over generated data files with exact
answers (finance consolidation, 11; a household tax return under an invented country's rules, 14; sequencing QC, 12;
weather stations, 12). Each validates (the reference passes every check, the untouched base none); sloppy references
score 12-21 of 23-24 on the builds, and solvers that skip documented quirks 2-11 of 12 on the analyses. One own-loop run
each (DeepSeek V4.1 Flash 1017 high on Qwen) passed all 136 checks; pi, OMP and OpenCode passed the finance task on the new
`-qwc` arms.

**Claude path against Claude Code on it**, Haiku 5.5 low, 3 runs a task, sums of task medians (calls counted from the
transcripts: claude's `num_turns` is tool uses + 1, for both harnesses):

| | tazuna lean (its pick in a bare repo) | tazuna repo profile | Claude Code 2.1.332 |
|---|---|---|---|
| checks passed | 385/408 | 408/408 | 407/408 |
| time | 13.8 min | 17.5 min | 14.6 min |
| model calls / tool uses | 92 / 84 | 75 / 67 | 66 / 70 |
| cache reads / output | 2.45M / 182k | 3.40M / 247k | 2.39M / 208k |
| cost at API prices | $0.167 | $0.230 | $0.195 |

- The tasks do not separate the harnesses on quality at Haiku low (both at the ceiling but for a bug); they do on calls,
  time and cost.
- Lean lost two runs to a misplaced answers.json: its read, write and edit followed bash's `cd` (fixed in 0.4.7: 0 of
  40 runs scored 0 against 3 of 40).
- The repo profile matches Claude Code on quality at +18% cost and +20% time: as many tool uses, but Claude Code puts 2-4
  tools in one call where tazuna mostly sends one, and tazuna writes 19% more output. Next: its added rules (cover-all,
  batching) as an A/B.

Spend: 131 Claude-plan runs, $3.33 at API prices (the 5-hour window at most 51%, the week 57% to 63% with the day's other
use); 35 Qwen-plan runs.

## 0.4.5 (2026-12-11): the terminal release again (Windows test fix)

0.4.3 and 0.4.4 stayed in draft: the Windows build's test of the `/keys` undo row still expected "ctrl-z or cmd-z",
which only macOS shows since design review 25. The test now expects each system's own wording. This release carries
everything in 0.4.3 and 0.4.4 below to `tazuna update`. The desktop app stays at 0.4.4, which carries the same core.
Nothing changes in what runs, what is spent, or what is sent.

## 0.4.4 (2026-12-11): a retry or edit after reopening a conversation keeps its history

The desktop app 0.4.4 carries this core.

- **Retry and "edit from here" on the first message after reopening a conversation go on from its last reply.** A
  reopened Claude conversation did not know its last reply, so a retry of its first message (after an expired login,
  say) started a fresh session, and the model answered without the conversation. The recordings now give that reply
  back, and the retry resumes there in a fork, as it does in a window that never closed. Where a recording lacks it, a
  retry or edit resumes the whole session, the failed try included, and says so.
- **`/new` forgets the last conversation's reply.** A retry of a new conversation's first message pointed claude at a
  reply from the conversation before it.
- **Claude Code 2.1.332's expired-login error reads as signed out** ("this login reached its time limit and cannot be
  renewed"): tazuna's "Claude Code isn't signed in" with how to sign in, not the raw error.

Nothing changes in what runs, what is spent, or what is sent, except that such a retry now carries the conversation.
Headless runs and benchmarks are unchanged: no metric moves.

## 0.4.3 (2026-12-10): design review 25 across desktop, terminal and cross-platform

The desktop app 0.4.3 carries this core. Interactive live CLI sessions on `--provider` no longer auto-escalate clean tool-free answers to Opus unless `--escalate` is passed explicitly (headless `--run` and `--loop` cascade behavior is unchanged; no benchmark metric moves).

- **Desktop fixes:**
  - **True Fork from here (`src/main.rs`, `App.tsx`):** dedicated `fork_branch` op replays the parent transcript up through the chosen checkpoint, keeps the active permission mode (never forcing Plan mode or showing the side-chat banner), sets `fork_next`, and confirms with a toast only after success.
  - **Settings → Providers links (`desktop/src-tauri/src/main.rs`, `SettingsView.tsx`):** replaced the stale 6-host `open_key_page` allowlist with strict `https://` validation (+ `http://localhost:20128`) and error toasts so all 88+ providers open cleanly.
  - **Quick File Peek (`FilePeek.tsx`, `App.tsx`, `src-tauri/src/main.rs`):** windows large files around lines past 1,000, supports files inside `Add folder…` (`extra_dirs`), adds in-file `⌘F` Find, and adds `open_file` to launch editors directly at `file:line` instead of the parent directory.
  - **Composer, Best-of-N, live thinking & Review (`Composer.tsx`, `tazuna.ts`, `App.tsx`, `Step.tsx`, `ReviewView.tsx`, `Rail.tsx`, `markdown.tsx`):** multi-line prompt history `ArrowDown` moves between lines instead of wiping recalled prompts; native Tauri drag `enter`/`over`/`leave` powers the drop overlay; Best-of-N `startLanes` passes `keepActive: true` so sibling lanes aren't killed while booting; streaming thoughts cleanly collapse (`preview → full → folded`); inline `FILE_REF` peek links stay inert in plain chats and gain keyboard `role="button"` support; Review clears stale diffs on scope switch, uses sticky file headers, moves `+` commenting to the left gutter, keys drafts by `session_id`, adds `[` / `]` file stepping and `v` Viewed toggle; and Work Panel `Changes` rows click directly into Review.
  - **Polish, focus, motion & catalog (`Transcript.tsx`, `SideChat.tsx`, `ModelPicker.tsx`, `Palette.tsx`, `Receipt.tsx`, `Sidebar.tsx`, `Start.tsx`, `types.ts`, `audit.cjs`):** wired `WorkFold` 180 ms completion glide, 50 px `UserMessage` spacer, `SideChat` mirror auto-grow + `×` close guard, `ModelPicker` `ProviderTabs` `ArrowDown` handoff, `⌘K` `Messages` input focus + query race guard, unified focus-trapped `ImageLightbox`, `-1m`/`XHigh`/OmniRoute/`Lightning`/`Priority` model naming & sorting, 24 px hit targets across header/sidebar/rail/settings, Sidebar above desk grain, `OpenRow` overlay actions, `ChatSlip` Copy receipt, core-reported `ContextChip` with token estimates, 4-backtick/tilde markdown fences, and `oklab()` parsing in `audit.cjs`.
- **Cross-platform parity (Windows, Linux & macOS):**
  - **Desktop chrome, terminal & launchers (`chrome.ts`, `styles.css`, `Terminal.tsx`, `App.tsx`, `FindBar.tsx`, `Palette.tsx`, `src-tauri/src/main.rs`):** syncs native window theme via `getCurrentWindow().setTheme()`, adds warm thin scrollbars, isolates `.xterm` from `Ctrl+K/N/O/F/\\` on Windows/Linux, adds `Ctrl+Shift+C/V/W`, right-click Copy/Paste, clickable plain URLs and terminal buffer search (`⌘F`/`Ctrl+Shift+F`), fixes CapsLock & European `Ctrl+/` shortcuts and platform-accurate `⌘/` hints, and modernizes `open_cli`/`open_in` terminal & editor discovery across macOS (Ghostty/iTerm2), Linux (`gnome-terminal --`/`ptyxis`/`ghostty`/`wezterm`/`foot`), and Windows (`wt.exe`/`pwsh` + `CREATE_NEW_CONSOLE` + bundled `tazuna_bin()` fallback).
- **Terminal fixes & additions:**
  - **Fast `/model` & startup parity (`src/main.rs`, `src/ui/mod.rs`, `src/ui/cockpit.rs`):** pre-computed `PickerIndex` search/sort cache eliminates ~60 ms/keystroke lag on 5,246-model catalogs; CLI `--provider`/`--model` startup propagates `free` & active provider quota before Turn 1; Cockpit omits idle `≈$0  $0/call` and trailing header spaces; `/diff` selects the first non-generated file and clamps scroll via `areas.diff_max_scroll`; `/resume` renders aligned tabular columns, `shortTitle()` cleanup and a pinned model column; `/` menu and `ctrl-b` use `stable_first()`; Zen unfolds `✓ Done` into a compact per-call receipt table; `--help` drops its leading space and `route.rs` fixes singular grammar (`1 skill`, `1 other .claude entry`).
  - **Windows & Linux CLI (`src/ui/mod.rs`, `src/platform.rs`, `src/main.rs`):** recognizes `WT_SESSION` & modern `TERM_PROGRAM` for 24-bit TrueColor, adds Windows Terminal VT OSC 11 auto light-mode probing, adds Linux `wl-paste`/`xclip` image paste and `notify-send`/OSC 9 CLI notifications, fixes OS-accurate `/keys`, and improves `/desktop` discovery on Windows & Linux.

## 0.4.2 (2026-12-10): design review 24 across desktop and terminal (Linux build fix)

The desktop app 0.4.2 carries this core (0.4.1 stayed in draft after a missing `std::process::Stdio` path on Linux). Includes all design review 24 desktop and terminal changes below. Nothing changes in what runs, what is spent, or what is sent.

## 0.4.1 (2026-12-10): design review 24 across desktop and terminal

The desktop app 0.4.1 carries this core. Nothing changes in what runs, what is spent, or what is sent.

- **Desktop fixes and polish:**
  - **Nested tooltips (`chrome.ts`):** `installTooltips()` now stashes ancestor `title` attributes while hovering a nested element (and stays anchored over child SVG/span nodes), preventing macOS WKWebView from painting the parent receipt or row tooltip on top of the completion timestamp or action tooltip across all 7 nested-title spots.
  - **Live thinking preview (`Step.tsx`):** the top fade mask activates only once streaming reasoning overflows 5 lines so lines 1–5 are crisp from the first token, and one click toggles straight to the full scrollable thought.
  - **Review pane & in-diff Find (`ReviewView.tsx`, `FindBar.tsx`):** commenting moves to a 24 px gutter `+` button so double-clicking or drag-selecting diff lines works freely; comments key by `(path, line, quote)` so deleted/added pairs never overwrite each other; unsent comments persist across `Esc` with a notice; `Viewed` tracks per scope; `j`/`k` stepping highlights the active hunk; and `⌘F` searches inside the diff instead of opening the transcript's Find bar over it.
  - **Side chat, exit ghosts, paid guard & stalled folds:** Side chat auto-grows up to 6 lines and asks before closing on `Esc` when it has history; fading exit ghosts strip `role` attributes so rapid double-`Esc` works cleanly; `⌘↵` routes through the first-time paid-API confirmation; and a >30 s stall after an earlier step renders inside `WorkFold` rather than duplicating the working row.
  - **Catalog, live plan cost & polish:** `ModelPicker` and `Best-of-N` provider tabs gain scroll chevrons, feathered edges and arrow-key tab navigation; price header and disabled rows align to 0 px; `"free until …"` promotions match `isFree()`; streaming on non-priced plans shows `not billed (<plan>)` immediately and `<1%` on tiny context shares; Sidebar focus-visible matches its overlay gradient; Swatches, provider key links and Terminal `×` meet 24 px hit targets; `DiffView` unifies on `CodeRow`; `LanesView` header truncates cleanly; Settings adds `"Saved"` feedback and sub-state `Esc`; `⌘/` lists all shortcuts; and `StatusBar` keeps the version visible down to 720 px.
- **Desktop additions:**
  - **Quick File Peek (`FilePeek.tsx`):** clicking a step's `PathLabel` or inline `` `file:line` `` opens a read-only `CodeRow` preview centered on that line (strictly inside the project folder, 512 KB cap) with Copy path and Open in editor.
  - **Fork from here, editable queue & prompt history:** non-destructive Fork button beside Edit; per-item Edit and Remove on queued messages; and `↑`/`↓` prompt history recall in the composer.
  - **Active Context Inspector & full-text `⌘K` search:** a header `Context` pill summarizes loaded profile, `CLAUDE.md`/`AGENTS.md`, MCP servers, hook and added folders; `⌘K` gains a `Messages` toggle that searches across saved conversations with highlighted snippets.
  - **Tactile craft, receipts & handoff:** subtle inline SVG desk fiber grain (off under reduced motion), sliding `Segmented` thumb, 180 ms `WorkFold` completion glide, visual cache-saved bar + Copy receipt inside `AnswerSlip`, side-by-side **Compare diffs** in Best-of-N `LanesView`, and **Open in CLI** (`tazuna --resume <id>`) in the folder and sidebar menus.
- **Terminal fixes, parity & additions:**
  - **Fast startup on silent PTYs:** replaced crossterm's 2 s `supports_keyboard_enhancement()` timeout with a 150 ms Unix `poll()` probe (skipped when `probe.unanswered` is already true), eliminating the 2 s black-screen delay on tmux, SSH and non-DA1 PTYs.
  - **`/diff` and Cockpit rail:** generated files (`.pyc`, caches) filter out by default (`g` toggles in `/diff`, `+N generated` in Cockpit), `+0`/`−0` counts are omitted, Cockpit guarantees at least one real filename visible, `/diff` stays stably in content-fitted split mode with line numbers, syntax tinting, word marks, wrapping (`w`) and scroll range, Cockpit shows green `free` (without `$0/call`) and tenths cache share (`67.4%`).
  - **Zen header, transcript & overlays:** `harness_switch` propagates `provider` and `free` before turn 1; Zen displays only the active provider's quota and protects `X% cached`; user prompts render literally without eating backticks; headings use `▍ ` / `▎ ` spacing; labelled code fences get a framed `── lang ──` rule; Zen's tool fold shows `▸`; `Done` says `ctrl-o steps` with a quiet Zen mini-receipt; `/model` adds `Free (runs now)`, Low→Max level sorting, `SWE 2.1` normalization, padded counts and per-effort bench hints; `/login` highlights full rows with `↓ N more` and mentions Devin; CLI `/usage` drops the Desktop-only "Settings" hint; 64×20 Zen switches to the compact badge; `--help` groups flags cleanly with `--design zen|cockpit` and `--help-all`; and `/copy` (`/copy code`) + `/desktop` add one-command copy and Desktop handoff.

No prompt, tool or routing change: no token metric moves.

## 0.4.0 (2026-12-09): design review 23 across desktop and terminal

What changes for you: permission-mode cycling in the desktop message box moves from `⇧Tab` to `⌘⇧M` (`Ctrl+Shift+M` on Windows and Linux) so `⇧Tab` navigates focus cleanly regardless of where the conversation numbers strip sits; Settings consolidates from nine tabs into six (`General`, `Appearance`, `Providers`, `Privacy & spend`, `Tools & plugins`, `About`), with older saved tab selections migrated automatically; and the terminal replaces the generic system-font `手` kanji with the pixel-exact half-block Stroke Order mark on its welcome screen. Nothing changes in what runs, what is spent, or what is sent.

- **Desktop fixes and polish:**
  - **Continue in a new conversation** on a plain chat now opens a plain chat instead of adding your home folder as a project.
  - **Pasted and attached image chips** in the composer open a full preview lightbox on click (with dimensions, `Esc` to close, and one-click Remove).
  - **Model picker and Best-of-N** scale to 5,000+ model catalogs with a **Pinned & recent** quick strip, horizontal **Provider** and **Free** filter chips, search in **Try on several models**, singular/plural grammar, and tabular UI figures in **Lanes**.
  - **Markdown rendering** passes fenced code block languages into the syntax highlighter (SQL keywords highlight, Markdown stays plain, YAML highlights literals only), renders inline code inside links (``[`file.ts`](url)``), and keeps balanced parentheses in URLs.
  - **Review pane** guards line-comment clicks against drag-selection, isolates `Esc` inside dialogs (`⌘K`, `⌘/`, Settings, Usage) so closing them never drops unsent review comments, restricts Stage/Revert to uncommitted diffs with two-click hunk revert confirmation and error toasts, and adds per-file **Viewed** checkmarks, scroll-spy highlighting, and `j`/`k` hunk stepping.
  - **Settings, Setup, Find, Side chat and polish:** **Setup** links route directly to their Settings sections; **Find** (`⌘F`) closes on `Esc` even after clicking the transcript; **Side chat** and **Subagent** float over narrow windows (`< 1372 px`) and keep `Stop` visible while typing; **Sidebar** hover actions overlay cleanly with zero title jump; **Snackbars** use crisp `tz-float` cards (keeping torn-paper `.tz-slip` exclusive to Receipts); dark tooltips use `--pop`; portaled menus fade out; drag-and-drop shows a drop zone over the composer; active Best-of-N lanes appear in a quiet header switcher; and icon hit targets meet 24 px.
- **Terminal fixes and brand parity:**
  - **Brand sync and Stroke Order logo:** palette synced to Desktop’s **Ai** (`#7fb0d0` / `#1d5f86`), model labels synced (`SWE`, `MiMo`, Claude tier suffixes), free models show `free`, Zen shows cache share to tenths (`59.2%`), `--help` removes its leftover middle dot, Welcome draws the 11×5 half-block Stroke Order tile, and inline rows drop generic CJK kanji.
  - **Modal isolation and input fixes:** bracketed paste routes into active modal inputs (`/model`, `/login`, `/resume`) instead of leaking into the hidden composer; mouse clicks, hovers, and wheel scrolls no longer bleed through open modals into Cockpit panels or the transcript; Zen empty composer displays the `▍` cursor, `/vim` mode, and cold-cache warning, and puts status on its own row on narrow multi-line drafts.
  - **Markdown, `/diff`, `/resume`, and thinking:** fixed ``**`code`**`` bold bleed; added quiet 4-token syntax tinting, H1/H2/H3 hierarchy, numbered `read` output without `[read #N]`, expandable thinking text, red `−removed` counts on `Done`, rounded overlay frames, stable viewport scrolling with `PgUp`/`PgDn`/`Home`/`End`, split inline `/diff` preview (`j`/`k` scroll, `o` editor), and `/` search filtering in `/resume`.

The desktop app 0.4.0 carries this core. The version is a minor because a gesture (`⇧Tab` vs `⌘⇧M`) and Settings categories changed. No prompt, tool or routing change: no token metric moves.

## 0.3.8 (2026-12-09): reasoning in think tags streams as thinking, and each reply says when it ended

The desktop app 0.3.9 carries this core. Nothing changes in what runs, what is spent or what is sent.

- **Reasoning a reply writes inside `<think>…</think>` shows as a thinking row while it streams.** Gemini 4 Neon on a
  Devin sign-in sometimes puts its steps in its text that way; the engine moved them to the reasoning only once the call
  ended, and the window kept what had streamed, tags and all. From `<think>` on the words go to a live thinking row (a tag
  split across chunks too), and the reasoning after the call fills the same row.
- **Each reply's receipt says when it ended** ("12:59pm", "Dec 8, 12:59pm" on another day; the full time on hover). A
  conversation opened again keeps its replies' own times, from its recordings.

No prompt, tool or routing change: no token metric moves.

## 0.3.7 (2026-12-09): a chat that stops on its next step again carries on again

The desktop app 0.3.8 carries this core.

- **The carry-on nudge comes again after each stall that followed work.** 0.3.5 nudged a chat that ended on what it does
  next once a turn. Muse Ember took it, worked on for 90 s, and stopped the same way again ("Building that now."), and
  the turn ended there. Now each such stop gets the nudge as long as the model called a tool since the one before, up to
  five a turn: a model that only announces cannot loop.

What is sent changes only for chats that stop like that again: one more call each time. Headless runs and benchmarks
are unchanged: no token metric moves.

## 0.3.6 (2026-12-09): no middle dots, and a plan's models run without a price

Nothing changes in what runs, what is spent or what is sent.

- **No middle dot as a separator in anything tazuna says.** The terminal, the CLI, the core's notices and the model
  picker's labels now use words, commas and parentheses ("HTTP 429: busy, trying again in 8s", "deepseek-v4.1-flash-1017
  (fast)", "Claude subscription", "SubRouter, 3 providers"); key hints are spaced ("↑↓ move   enter uses it   esc
  closes"). The desktop app did this in 0.3.1. Conversations recorded before still read: the parsers take both forms.
- **A plan's models run headless without `--price`.** Qwen Cloud's Token Plan lists its models with no price, and a
  `--run` on it stopped at once ("lists … without a price, which the spend cap needs"). Where every provider tazuna
  knows at an address is a plan, the plan pays: price 0, as for a sign-in, and the cap counts nothing.

No prompt, tool or routing change: no token metric moves.

## 0.3.5 (2026-12-08): a chat that stops on its next step carries on

The desktop app 0.3.5 carries this core.

- **A chat that says what it does next and stops there is told once to carry on.** Muse Ember on Cheaper Inference ended
  a turn on "Writing the driver now." with no tool call, and the turn ended there. Now a chat that used tools in the turn
  and ends on a short reply that announces its next step ("…now.", "Let me…:", "I'll…") gets one hidden message to go on.
  If it meant to stop, it answers DONE, which stays off the screen, and its reply stands. Replies that ask you something
  or leave you a step ("tell me when…", "let me know") are left alone.
- **The change card shows only the agent's own files.** It listed every file that changed in the project during the
  turn, so a benchmark writing beside the chat showed up as the chat's changes, and Undo would have reverted them. Now a
  file counts only if it was written while one of the agent's tools ran (2 s margin); deleted files always count.

What is sent changes only for chats that stop like that: one more call, once per turn. On 343 own-loop turns of the
user's history that ended after a tool, the rule fires on 2: the stalled one, and one finished answer (one hidden call).
Headless runs and benchmarks are unchanged: no token metric moves.

## 0.3.4 (2026-12-08): a model server gets the effort the picker shows

The desktop app 0.3.4 carries this core.

- **A conversation that moves to a model on your own server takes the nearest level that server lists.** An effort
  carried over from the model before (medium, from Claude's start) is one a local Qwen listing none, low, high and xhigh
  doesn't take, and tazuna sent no effort at all for it: the server's default, thinking off, while the picker showed High.
  A chat ran that way for every reply since it was continued. Medium now goes as high (the higher of two as near, as the
  user's router maps it); a server listing none of the scale gets its default. Opening such a conversation again applies it.

What is sent changes only for those conversations: the effort shown is now the one sent. No token metric moves otherwise.

## 0.3.3 (2026-12-08): a model's new version listed without tools still shows

The desktop app 0.3.3 carries this core. Nothing changes in what runs, what is spent or what is sent.

- **Cheaper Inference's new versions show in the model picker** when their listing leaves out tool use but an earlier
  version of the same model has it. Muse Ember 1.1 (free) was missing: Cheaper Inference lists it without "tool-use",
  and it calls tools like Muse Ember. Of Cheaper Inference's 727 models this adds exactly that one; a model whose family
  never lists tools stays out, since the agent needs them.

No prompt, tool or routing change: no token metric moves.

## 0.3.2 (2026-12-08): reasoning that only closes its tag, and the live thought's chevron

The desktop app 0.3.2 carries this core. Nothing changes in what runs, what is spent or what is sent.

- **A reply that closes `</think>` without opening it is split there**, on tazuna's own loop: the reasoning before the
  tag becomes the thinking row and only what follows stays the answer. Qwen-style chat templates put `<think>` in the
  prompt, so a server that doesn't parse reasoning (a local llama.cpp or a router with reasoning parsing off) sends the
  model's thinking as text with only the end tag, and pages of it stood as the answer. Until the tag arrives the text
  shows as it comes; it moves into the thinking row the moment the tag does. Claude's replies are never touched.
- **A thought still coming shows its chevron open**, since its latest lines are on screen; a click hides them. The box
  is five lines tall and the line its top edge cuts sits in the faded part, so no half-cut line shows.

No prompt, tool or routing change: no token metric moves.

## 0.3.1 (2026-12-08): thinking as it comes, and design review 20's fixes

The desktop app 0.3.1 carries this core. Nothing changes in what runs, what is spent or what is sent.

- **Thinking shows as it comes** for every model tazuna runs itself: a local server, DeepSeek, GLM and the rest. Under
  "Thinking", the window shows the latest lines of the reasoning, the earlier ones fading out, and folds it to "Thought
  9 s" when it ends. Before, the row said "Thinking" with nothing under it until the reply was done. The terminal's
  thinking row gets the words and its count as they come too. Claude's thinking is shown as before.
- **The side chat works on a conversation that isn't on Claude.** Clicking a conversation that was already open (its own
  row in the sidebar too) emptied the window's model list: the free chip and the provider's meter went, and the side chat
  started on Claude and failed with "This conversation ran on the own loop". Each conversation keeps its own list now.
- **A provider that sends nothing says so on every route.** After 30 seconds with no output the line reads "waiting for
  Devin, no output for 1 min 15 s", with Stop and Change model. Only providers that send a "still processing" note got it
  before: Devin's ran under "thinking…" for minutes.
- **A saved model server is named "This Mac (127.0.0.1:8080)"**, its name and its address, in the picker, the terminal's
  `/model`, the receipts and the usage page. It was the name, a middle dot and the whole URL. Runs made on 0.2.1 and 0.3.0
  keep the old name in the usage history.
- **No middle dots in the window's text.** The waiting line, the approval hint ("⇧Tab, then y, a or n"), sidebar rows,
  the "Continues from" chip, the model server list, and whatever the core sends to the model picker read as words or are
  set apart by the thin rule. The terminal's own are next.
- Smaller fixes in the window:
  - The Undo and Removed snackbars sit above the message box instead of on it, on a slip torn like the receipt.
  - The header keeps the conversation's title whole and shortens the line after it first ("Two tests f…" before).
  - Your message no longer gets narrower the moment its reply ends.
  - "Run: waits for you" stays on one line beside a long command.
  - Inline code that wraps keeps its padding on both lines.
  - Review folds generated files (caches, build output) the way the change card does: "2 files", not 5 with three
    "A binary file" cards.
  - A reply whose only step is a thought opens to the words in one click, not a second "Thought ~42 tokens" row.
  - First launch: a welcome with the mark. With nothing set up, **Add a provider** is the main button, the text names the
    sign-ins (Devin, ChatGPT, Copilot), and Providers opens with the list unfolded and its search focused. Auto-compact
    and "Send earlier reasoning back as text" moved under **Advanced**, below the providers.
  - "Claude Code isn't installed, so this starts on …" shows until your first message on that model, not under every new
    conversation after it.
  - Settings, About: a colophon with the mark, what the name means, and the three faces the window is set in.

No prompt, tool or routing change: no token metric moves. Tier 0 against 0.3.0 built from the same tree (3 runs each,
medians; the Haiku probe skipped):

| | 0.3.0 | 0.3.1 |
|---|---|---|
| binary | 7,620,240 B | 7,620,240 B |
| replay render | 7 ms | 7 ms |
| startup | 6.8 ms | 5.9 ms (noise: 6.6-8.1 vs 5.6-7.4) |
| UI CPU while animating | 1.93% | 1.9% (noise) |
| UI memory | 7.8 MB | 7.7 MB |
| tool server memory | 2.3 MB | 2.3 MB |

## 0.3.0 (2026-12-07): pick up from an earlier conversation

What changes for you: a new conversation can start from an earlier one of the same project, when you ask for it.
Nothing changes otherwise: every conversation still starts clean, and nothing from another one is sent unless you pick it.

- **Desktop:** type `@` in the message box. Below the files, the menu lists the project's earlier conversations (newest
  first; type a word of the title to narrow them). Picking one puts a **Continues from “…”** chip over the message. A
  conversation's right-click menu in the sidebar has **Continue in a new conversation**, which opens one with the chip
  already set.
- **Terminal:** `c` in `/resume` starts a new conversation with the selected one picked for your next message.
- **What is sent:** a summary that tazuna builds from the saved conversation, with no extra model call: your messages,
  the final answers, the files changed, the commands run, and how each message ended. It is at most about 4,000 tokens:
  a long conversation keeps its first message and its latest ones. It goes once, in front of that one message (Retry
  sends it again). Under your message, a card says how much went, and **Show what was sent** shows all of it, exactly as
  the model got it. The terminal shows the same as one line you can open.
- A message with a picked conversation goes to the agent directly, never to the chat router, and it can't be held
  behind a running reply: send it once the reply ends.

The version is a minor because a gesture means more than before (`@` lists conversations too) and a conversation can now
send another one's content to a provider, if you pick it. Runs without a pick send exactly what 0.2.1 sent.

## 0.2.1 (2026-12-07): add your own model servers

- **Local and self-hosted models, opt in.** In the desktop model picker, choose **Add model server…** and enter the
  base URL of an OpenAI-compatible Chat Completions server. Leave Model ID blank to discover models, or enter the
  exact ID yourself. Saved models also appear in the terminal's `/model`. Adding a server doesn't select it, and if
  the selected server is offline, Tazuna doesn't retry the prompt with a cloud provider.
- **Effort options are detected per model** when the server advertises them. **Default** sends no override; **Off**
  is an explicit choice when supported. Without advertised levels, Tazuna uses the server default unless you add
  an effort fallback under **Advanced**. If you saved a server in an older preview, edit it and check **Refresh the
  model list** once to pick up advertised levels.

## 0.2.0 (2026-12-07): Qwen keeps its thinking apart, Retry after a stop, remove and rename in /resume

The first minor release: from now on the minor goes up when an update changes what runs without asking, what can be
spent, what goes to a provider by default, a file format older versions can't read, or what a command, setting or gesture
means (ROADMAP decision log, 2026-12-07). The desktop app is 0.2.0 too, with this core.

**What changes for you**

- **Qwen Cloud gets its earlier thinking back in its own field**, `reasoning_content`, never inside the reply text, whatever
  the reasoning check or your setting says (Qwen: "Do not concatenate it into content"). As text, Qwen4 Max on the Token
  Plan stopped using its thinking field at call 20 of 37 and wrote its deliberation as the reply, 14 calls in a row, up to
  12,500 characters each. Subagents follow the same rule. A conversation already under way picks it up on its next call,
  which misses Qwen's cache that once. Not tested against Qwen itself (the Token Plan allows interactive use only).
- **Retry after you stop a reply part-way asks again**: Retry said there was nothing to retry once any text had arrived,
  and its button stayed (session.rs `retryable`).
- **`/resume`: `d` removes a conversation from the lists** (its recording stays; `u` puts it back while the list is open)
  **and `r` renames it**, as the desktop's sidebar does. The line about the list wraps (it was cut at 100 columns).
- No "Unknown command: {"type":"tazuna_signed_out"}" notice in every new conversation when Claude is signed out and a model
  was picked: the arm's `if !picked` guard fell through to the catch-all.

**Also**

- The window's Remove can be undone and a removed conversation put back: `hide` takes `hidden: false`, and `sessions` with
  `removed: true` lists the removed ones (its answer says `removed`).
- While a provider holds a call with no output, zen says "esc stops" beside it, and at narrow widths just "no output yet"
  (at 80 columns "provider still processing (no output yet)" stood alone, the way out unsaid).
- The light theme's warning colour is the desktop's (#8c5811): 4.5:1 or more on the paper, where it was 4.05:1.

No prompt or tool change on the Claude path; on Qwen Cloud the same thinking goes back, in the field instead of the text,
so its tokens should stay about the same (not measured: see above). Tier 0 against 0.1.270 built from the same tree (the
Haiku probe skipped, as for 0.1.270):

| | 0.1.270 | 0.2.0 |
|---|---|---|
| binary | 7,487,968 B | 7,504,496 B (+17 KB) |
| replay render | 8 ms | 8 ms |
| startup | 7.2 ms | 7.0 ms (noise) |
| UI CPU while animating | 1.86% | 1.92% (noise: 1.82-2.05 vs 1.85-2.13) |
| UI memory | 8.0 MB | 7.9 MB |
| tool server memory | 2.3 MB | 2.3 MB |

## 0.1.270 (2026-12-06): design review 16's fixes in the core and the terminal

From design review 16 (out/review-16/REVIEW.md: both apps tested as a new user on free Mortera models):

- A turn that writes a `.gitignore` no longer reports the files it newly ignores as deleted: they are still on disk, and
  the turn's change card, its review and the work panel listed three `__pycache__/*.pyc` as "deleted" (turns.rs: the
  snapshot after the turn leaves ignored files out; a "deleted" file still on disk and ignored now is dropped).
- Redo: the newest undo can be taken back until the next message (`redo` op, `harness_redone`; the window's card and
  snackbar). The model's note about the undo goes back to what it was before it.
- The desktop is told when the provider holds a call open with nothing out yet (the view's `waiting`, which the terminal
  already showed): it said "thinking" for two minutes of a call that never started.
- The own loop's streamed reasoning fills the call's own thinking row: an empty "⌁ thinking" row stood before the words
  and the full one after them (design review 15's first finding, still open).
- The reply's answer to the pass note ("check the diff against the request once, then a short summary") is split off
  the summary it comes with: the terminal shows it as one quiet line ("· checked the diff: …"), the window folds it into
  the steps. Answers opened "The diff matches the request exactly: …", spoken to a note the user never sees. The note
  itself is unchanged.
- The terminal drops a leading `cd <the project's folder> &&` from step titles and from "Allow this command?", as the
  window's steps do; a cd anywhere else stays.
- A `y` typed a beat early (twice, or as the question before was answered) no longer locks the answers: up to three such
  letters in the box are cleared when the next question takes a key that counts. One ended with 21 y's typed.
- What is above the transcript is said: "↑ 93 lines above (wheel or PgUp)" in zen's row under the header, on the
  transcript box's edge in cockpit; /keys lists the wheel, PgUp and ctrl-s.
- A failed command a later run of the same command passed (`python` not found, then `python3`) is "1 retried", quiet,
  not "1 failed" in red.
- A stop with nothing running is not sent: it stayed marked as waiting for its answer, and the next run was ended as
  "the model did not respond" a moment after it began (found through a Retry after a model change).

No prompt, tool or routing change: no token metric moves. Tier 0 against 0.1.269 built from the same tree (6 runs each,
medians; the Haiku probe skipped; the machine was busy, so CPU and timings vary run to run):

| | 0.1.269 | 0.1.270 |
|---|---|---|
| binary | 7,454,912 B | 7,487,968 B (+33 KB) |
| replay render | 12.5 ms | 9 ms (noise: 8-18 vs 9-13) |
| startup | 8.2 ms | 8.4 ms (noise) |
| UI CPU while animating | 2.85% | 3.2% (noise: 2.6-4.6 vs 2.6-4.2) |
| UI memory | 8.0 MB | 8.1 MB |
| tool server memory | 2.3 MB | 2.3 MB |

## 0.1.269 (2026-12-05): a trusted side chat's handed-over turns run commands too

- A side chat of a home conversation is a chat, whose messages reach the agent as handed-over turns; those still asked
  before every command, past 0.1.268's rule. They now follow it too: with the conversation in auto or full, commands and
  reads run, and only a destructive command or an edit asks.

## 0.1.268 (2026-12-05): inline <think> text is thinking; a trusted side chat runs its commands

- A reply whose text starts with `<think>…</think>` (providers that serve reasoning that way, or a model copying the tags
  from earlier reasoning sent back as text) now shows that part as thinking while it streams and keeps it as reasoning;
  it streamed into the answer and stayed there. Only replies that carry the tags change; not benchmarked.
- A side chat stays in plan mode (edits refused), but when its conversation runs in auto or full it runs commands as auto
  does, asking only before a destructive one; it asked before every command. In ask or edits nothing changes.

## 0.1.267 (2026-12-04): a live session's paid model stops at the user's cap, not at $1 a message

- In the desktop and interactive sessions, a message on a paid model (the own loop, and the chat) may spend what is left
  of the cap per 24 hours in Settings (none when the cap is off), instead of stopping at a fixed $1 under a higher cap.
  Headless runs (`tazuna -p`, benchmarks) keep the $1 backstop per task; `TAZUNA_MAX_USD` still overrides both. No metric
  moves: benchmarks set their own cap.

## 0.1.266 (2026-12-03): earlier reasoning goes back as text where the probe finds the field kept too

- A route whose probe finds the reasoning field kept ("keeps") now gets earlier reasoning as text, as a route that strips it
  does, instead of in the field (0.1.264). Round cs on Caffeine's router (6 tasks x 2 runs, one Opus pool): text 4.3 min
  a run, $0.24, 61 calls, judge 6.38; the field 4.6 min, $0.31, 72 calls, 6.08; nothing back 12.2 min, $0.34, 87 calls,
  6.71. The field stays where it is known to work (DeepSeek's API, Mistral). The note reads "earlier reasoning goes back
  to the model as text".

## 0.1.265 (2026-12-03): TAZUNA_NO_NUDGE for phased benchmark arms

- TAZUNA_NO_NUDGE leaves out the no-change nudges of a headless run: a phased benchmark arm (plan, implement, verify as
  three messages) asks its first turn to change nothing. Off by default; nothing else changes.

## 0.1.264 (2026-12-03): reasoning goes back where a route keeps or strips the field, found by a probe

- Reasoning as text is the default where a provider strips the reasoning field, found automatically. Measured on
  Caffeine's router (6 tasks x 2 runs, Opus judge, against 0.1.263 without it): median time -57%, cost -33%, calls 61
  against 87, output tokens -53%, judge 6.42 against 6.79 (2 tasks better, 3 worse, 1 tie; all tests passing 7/12
  against 7/11): the judge within noise for a clear saving. On all 12 tasks it beat OMP and OpenCode on the judge (6.48
  against 5.88 and 6.21) at half their cost and ~2x their speed.
- How it is found (own loop, Chat Completions routes that get no reasoning field back): once a reply carries 2,000 bytes
  or more of reasoning, and the next request adds no more than that besides, it goes back once in `reasoning_content`.
  The call's prompt tokens against the last call's, less what the new messages add (by the last request's tokens per
  byte), say how much of it the route counted: under 30% it strips the field and the session sends earlier reasoning as
  text from then on, with a note ("the provider drops earlier reasoning: sent back as text"); over 70%, or a refusal of
  the field (the call goes again without it), nothing changes; between, the next such reply tries again, 3 probes at most.
  The verdict is kept per route (host and model) in `~/.local/share/tazuna/reasoning-routes.json` for 30 days, so later
  sessions start in text mode without a probe.
- Settings › Providers: "Reasoning as text where a provider drops it" (on: auto, the default; off for quality over
  speed), kept in `~/.config/tazuna/reasoning-as-text` (`off` or `on`; missing: auto), where the terminal reads it too.
  `TAZUNA_REASONING_AS_TEXT=1` or `=0` forces it on or off (benchmarks).
- Live check (2026-12-03, real engine on Caffeine's router, $0.02 in all): without tools the probe read "strips" (2% of
  24k bytes of reasoning reached the prompt) and the next request carried `<think>` in 3 earlier messages (prompt 803 ->
  12,423 tokens). With tools, as every agent request has them, the router counts the field (prompt_tokens 709 with it
  against 300 without; 45 against 45 without tools, streamed or not), so agent sessions there read "keeps" (84-184%) and
  stay as before: the A/B's gain on Caffeine needs text mode (or the field) on routes that keep it too, not decided yet.

- Where the probe finds the route keeps the reasoning field ("keeps"), earlier reasoning now goes back in it from
  then on, remembered per route like the other verdicts, with a quiet note; off in the setting turns it off with the rest.
  Caffeine's router keeps the field when a request carries tools (every agent request): 709 prompt tokens with it, 300
  without; round cf's tazuna sent nothing back there and took 1.7x OMP's time. The text form's A/B (above) measured
  sending it back at all; the field form waits for its own A/B.

## 0.1.263 (2026-12-02): reasoning back as text where a route strips it (opt-in), environment failures are not fix rounds

- Opt-in, not measured yet: `TAZUNA_REASONING_AS_TEXT=1` puts each earlier step's reasoning into that message's content
  as `<think>…</think>` before its text, on Chat Completions routes that get no reasoning field back (the history keeps
  it as before; the same history gives the same bytes, so caches hold; no kept-reasoning note then, and the plan rule
  says the reasoning is kept). For routes that strip the fields: Caffeine's router dropped `reasoning_content`,
  `reasoning` and `reasoning_details` (prompt_tokens the same with and without) but counted the same text in the content.
  In round cf (router, tazuna 0.1.260 against OMP and OpenCode) tazuna won on quality (Opus judge 7.17 against 6.33 and
  6.04) but took ~1.7x the time: its model re-derived its analysis each step, 2,695 thinking characters a call against
  OMP's 1,488 and 791 output tokens a call against 561-635. OMP's input grew ~0.25 tokens per character of earlier
  thinking, tazuna's 0.017 (only its note for steps over 4,000 characters).
- The end-of-run test check reads a broken environment as "could not run the tests", not as failures to fix: Go's
  `failed to initialize build cache`, `GOCACHE is not defined`, `cannot find GOROOT`, `module cache not found`, a
  permission denied on the build cache, `no space left on device`, when no test is named failing. Two runs of round cf
  lost 190-470 s each to a check that failed in 0.1 s on the build cache: sent back as a fix round, the model spent ~30
  calls probing mounts and processes.

## 0.1.262 (2026-12-02): pasted images reach the model on the own loop

- A pasted or dragged-in image (or `@shot.png`) reaches the model on the own loop, in each API's shape: Messages as it
  comes, a data URL in `image_url` for Chat Completions, `inlineData` for Gemini, `input_image` for Responses. Before,
  the own loop flattened the message to its words, so the model saw only the file's path. A route that refuses images
  costs one call: they leave the history for the session and a notice says the model answers blind. Live: Mortera's
  free Nemotron 3.5 Super VL named a red test image with tazuna's tools in the request. Mistral Small with tools in a
  request says it cannot see images even when called directly (its quirk, not the request's shape). Devin's wire
  sends a message's words only, as before.

## 0.1.261 (2026-12-02): Devin free-model limits waited out, keep-alive stalls retried headless

- A Devin free model's rate limit is waited out as its refusal says ("Your limit will reset in 2 minutes", SWE-2.1:
  1 to 6 minutes), then the run goes on, up to six times; before, the run ended there (a benchmark ran it again from the
  start 15 minutes later, 15 times in one round, 2026-12-02).
- A headless run keeps trying after a provider sends only keep-alive pings for the stall limit (TAZUNA_STALL_SECS,
  5 minutes), as it does after a timeout; someone at the screen is still told at once. Mortera's free DeepSeek held a
  benchmark call on pings for 300 s while its 15-a-minute queue drained, and the run ended (2026-12-02).

## 0.1.260 (2026-12-02): gentler rate-limit back-off, fix rounds stop on a repeated failure

From round ms (Mistral Small, tazuna against pi on one shared Vibe key, 2026-12-02): tazuna's model and tool time equalled
pi's, and it was 92 s a run slower. Not measured yet.

- Rate limits (HTTP 429) wait on a ladder of their own: 2, 4, 8, 16, 32, then 60 s, each up to a fifth longer at random so
  runs on one key do not come back together, or the provider's Retry-After (seconds or an HTTP date, kept to 1-120 s).
  They shared the ladder of every error before (2, 8, 30, 60, 120 s): tazuna waited 144 s a run on 429s against pi's 76 s
  (pi doubles from 2 s), and 60 of its 131 episodes reached the 30 s step where pi waits 8 s; re-priced on pi's ladder,
  ~41 s a run instead of ~112 s. The patience is as before (940 s of waits, then an hourly allowance's tries 5 minutes
  apart for 70 minutes), a used-up allowance (insufficient_quota, OpenRouter's daily free calls, a plan's limit) still
  ends the call at once, and other errors keep their ladder. Devin sign-ins too, without Retry-After.
- A fix round that fails on the same tests as the round before ends the rounds (the same failing Go tests by name; else
  the same output, its timings aside); a different failure still gets its round, and after a hand-over to the stronger
  model its rounds are compared among themselves. The test check and its fix rounds took 123 s a run; 11 of the 13 runs
  that got failures sent back still failed after both rounds, often on the identical test. Strong models rarely get
  there (3 of 105 DeepSeek and GLM runs).
- The own loop's plan rule no longer says the model's reasoning is not kept (nor that the plan is all it will see of its
  thinking) where the reasoning goes back and reaches the model, Mistral's API alone so far: there it was false, and
  round ms wrote ~2k characters of plan notes a run. The plan request stays. 55 → 35 tokens (Qwen-family tokenizer), 229
  → 133 characters, on every call there; every other route's prompt bytes are unchanged.

## 0.1.259 (2026-12-02): a free promotion's end with its exact time, in UTC

- "free until Dec 9" held the date but not the time (the user, 2026-12-02): it is the exact moment now, in UTC with the
  zone said — "free until Dec 9, 07:59 UTC" — one string for every machine (SWE-2.1's promotion ends 2026-12-08 23:59
  Pacific, which is Dec 9 07:59 UTC everywhere). Within the day the countdown stays ("free for 3 h 20 min"): a duration
  needs no zone. The desktop picker's price column widens for it to 160px — the old "free until Wed 8:59am" already
  overflowed the old width at 121px (desktop 0.1.166).

## 0.1.258 (2026-12-02): a free promotion ends on its exact date; the own loop no longer erases a folder's claude commands

- A free promotion's end in /model and the desktop's picker is the exact date in your own zone once it is a day or more
  away ("free until Dec 9"; SWE-2.1's ends 2026-12-08 23:59 Pacific, the morning of Dec 9 in Berlin): a weekday and time
  ("free until Wed 8:59am") read as today's when the week came round — the promotion ran to next Wednesday — and the time
  asked whose zone it was in (the user, 2026-12-02). Within the day the countdown stays ("free for 3 h 20 min"), which
  has the time in it. A picker row that is not a price no longer says "$ per million tokens: input / output" on hover
  (desktop 0.1.165).
- A folder's saved claude commands (claude-commands.json, what the menu offers before a conversation's first turn) are
  written only where claude runs its own commands (the claude path in the repo profiles). The own loop's init lists
  /compact alone since it compacts (2026-11-27), and every own-loop session overwrote the folder's list with it, so the
  menu shrank to tazuna's own commands — caught by a test reading the data directory, whose content follows the machine
  (the merge is now tested with the machine's parts in hand). A list already overwritten reads as absent, so claude's
  common built-ins stand in until a claude session in the folder writes its own again.

## 0.1.257 (2026-12-02): own-loop fixes from the realwork study, two opt-in rules for an A/B

From a study of the own loop on the realwork rounds cl (DeepSeek V4.1 Flash 1017) and gl3 (GLM-5.3 Flash), both on
Mistral. Not measured yet: the defaults below are expected neutral or better, the two rules wait for an A/B.

- The own loop no longer keeps the end of a long reasoning step as visible text where the reasoning itself goes back to
  the provider and reaches the model, Mistral's API alone so far (it counts every earlier thinking block in the prompt):
  there that tail went twice, 16-20k characters a run, about 3-4% of input tokens. Elsewhere the note stays, byte for byte
  (on SubRouter only some upstreams pass the reasoning on).
- The pass note ("the tests pass and your change includes tests") no longer counts a new scratch test file (`zz_*`,
  `tmp_*`, `*dbg*`, `*debug*`, `*scratch*`, `*repro*`) as the change's tests: 10 of GLM's 34 notes came after one. A
  tracked test file counts whatever its name. The debugging-leftovers scan before the test check uses the same names, so
  it now lists a new `*repro*` test file too.
- Under TAZUNA_NO_WEB (benchmarks) the own loop offers no `fetch`, nor a hand-off turn's web search: DeepSeek tried to
  fetch upstream fixes 34 times in 36 runs (the jail blocked them).
- TAZUNA_FIELDS_RULE (opt-in, for an A/B): the API rule also keeps existing types and fields, exported or not (7 of 9
  DeepSeek runs on caddy-unix-socket-close removed unexported fields the hidden test reads). 37 tokens.
- TAZUNA_SITES_RULE (opt-in, for an A/B): the plan rule asks, before the first edit, for every place in the package and
  its siblings that handles the same case (grep wide, no package filtered out) and every case the request implies
  (nesting, each backend, command or format it names, error paths), then to cover them (missed on hugo-template-return,
  caddy-quoted-braces on GLM, rclone's squashfs). 61 tokens. Off, the prompt's bytes are unchanged for both rules.
  Token counts with a Qwen-family tokenizer.

## 0.1.256 (2026-12-02): opt-in subagents for the own loop

- Subagents for the own loop, opt-in (`--subagents` or TAZUNA_SUBAGENTS=1; off by default until a benchmark says whether
  they cut wall time, as Claude Code's do on the claude path): an `agent` tool (description, a self-contained prompt,
  `read_only`, default true). `agent` calls in a row run side by side, at most 4 at once (more wait for a slot), where the
  first of them stands: every call keeps its place, so a write before an agent call is done when it starts. Each is a fresh
  conversation on the session's model, effort and route (the next route too after a fallback), at most 100 calls, the
  task's dollar cap and time limit shared by the batch: read-only with the explorer's tools and rules (read, search, list),
  or with the session's tools but `agent` (no nesting) and `mcp`, in its permission mode (a change of it reaches running
  writers), its questions going to the user under its call's id. Its final answer (up to 20,000 characters) is the call's
  result; a failure (a crash too) is an error result, the lead goes on. Its calls count in the run as each ends: a receipt
  row of its own marked "Subagent" (no timing: it comes whole; no cache miss either), in the result's cost, tokens and
  calls, so the run log, the session and the benchmark's totals include them; a writer's edits count as the run's changed
  files. Its calls leave the UnoRouter group rule alone. The tool's definition costs 159 input tokens a call (ERNIE 5.5
  Flash on Mortera: first call 1,104 tokens with it, 945 without). Live, free ERNIE 5.5 Flash, two questions on a
  four-file repo: the lead sent two read-only subagents at once, their 7 calls interleaved (9.5 s for both), 12 calls in
  all, $0, 26 s against 21 s without subagents, where the lead read the four files in one turn; one run each, no benchmark.

## 0.1.255 (2026-12-01): a full Devin week with no extra usage left stops its runs

- Devin's extra usage is a prepaid balance (the user: $10 of credit, overshot by one call to $0.10 below zero), so a full
  week says its runs go on only while some balance is left.

## 0.1.254 (2026-12-01): Devin's plan usage

- Devin's plan usage is read like the other plans' (the user, 2026-12-01: it could only be counted by hand): GetUserStatus
  with the Devin CLI's key (no user JWT), the fields omp reads and Devin's app shows (PlanStatus' weekly and daily quota
  remaining percent and reset, the overage balance; a credits plan's prompt, flow and flex credits against its limits).
  Shown as a plan's windows, so the terminal's cost box ("Devin 80% used"), /usage (a weekly meter, "resets Sun 9am"), the
  status bar and the usage page need nothing of their own: "weekly 80% used, extra usage $0.10 below zero
  (experimental)", extra usage being the Devin CLI's name for the overage balance. Read while signed in, at most once a
  minute like the other API readings (Settings › Providers › Devin › Usage: API); the Devin CLI signed out or its key
  refused says "sign in again", another failure keeps the last reading. Live, 2026-12-01: the Max plan's week 80% used,
  resetting Sun Dec 6 9:00 (Berlin), the daily quota hidden by the plan, $0.10 of extra usage below zero.
  Past its plan Devin bills extra usage (pay as you go), so a full week does not say its runs stop.

## 0.1.253 (2026-12-01): Devin's models with their prices and free promotions

- Devin's models show their price in /model and the desktop's picker: `$/M in / out` from Devin's own catalog
  (GetCliModelConfigs' `model_dimensions`: Input, Cached input, Output in USD per 1M tokens, what a Devin plan's quota and
  its overage are metered at; the account read on 2026-12-01 bills by quota), "free" for a model its cost tier marks free,
  with the promotion's end where it has one ("free until Dec 9": SWE-2.1's ends 2026-12-08 23:59 Pacific, SWE-2 Flash's
  2026-12-04 18:00 UTC; "free until Wed 7:59am" within the week, "free for 3 h" within the day), and "plan" only where the
  catalog lists no price. The credit multiplier left the names of priced models (Opus 5.5 Low 35x and Max 150x share one
  price; on the quota the tokens are what is billed) and stays only beside "plan" ("(6x credits)"). Live, 5 of 791 rows:
  SWE-2.1 free until Dec 9, SWE-2.1 Ultrafast Max 5 / 25, SWE-2 Flash Medium free until Dec 4, Claude Opus 5.5 Medium
  4 / 20, GPT-6 Sol Medium 2 / 10. A Devin call is priced from the same row: a priced model's receipt shows its cost as
  plan money ("$0.12 on Devin plan"), a free one "$0" (its run is not plan money), and a model whose promotion has ended
  takes its price again even from a list kept before the end. A Devin list kept by an earlier build is fetched again at
  the next start.
- /model's detail line and the desktop no longer glue a sentence to the next part: "…Use at your own risk. On your Devin
  subscription, not checked yet: …", not "risk., on your Devin subscription" (any part ending in ".", "!" or "?").

## 0.1.252 (2026-12-01): calls on a Vibe key go back to the Vibe allowance

- Every call tazuna makes to Mistral's API — the own loop's, and the router's and the reviewer's short side calls — carries
  a `metadata` object, which is what the API bills a call against: since 2026-12-01 a call without it is charged to the
  account's free API allowance even when the key is a Vibe key, so a Vibe plan's own allowance sat unused. Measured on a
  Vibe key with `/v1/billing/budget` as the reader: 17 calls without `metadata` moved `api_budget` only, 17 with it moved
  `vibe_budget` only; the key, the Vibe User-Agent, the model and every other field changed nothing, and a Vibe CLI request
  replayed byte for byte went to the Vibe allowance. The values are Vibe's own shape with tazuna's name and version, the
  same set with other values classifying the same. A body that already carries `metadata` keeps it, other providers' bodies
  are untouched, and `TAZUNA_NO_METADATA` turns it off. End to end on this build: one own-loop run moved the Vibe allowance
  by $0.000267 and the API allowance by nothing; with `TAZUNA_NO_METADATA=1`, $0.000125 on the API allowance and nothing on
  the Vibe one.

- The `/login` row for Mistral Vibe carries a warning, in the warn colour like the plans whose terms put the account at risk
  (on its page above the key field, under its row, and in the desktop's Settings and picker): "Since 2026-12-01 Mistral
  counts other clients' calls as API use: tazuna may break its terms, and the plan may be at risk". Mistral's mail of that
  date keeps the Vibe allowance for its own products and sends other clients' use of the same key to the account's
  free API allowance; tazuna's `metadata` is an undocumented way back, so the per-token Mistral row beside it, on those
  hosts, keeps no note.

- Devin signs in with the official Devin CLI (the user's call): the `windsurf_api_key` that `devin auth login` stored in
  the CLI's credentials.toml, read at each use and never copied, so a login or logout in the CLI is followed; with none,
  tazuna runs `devin auth login` (its lines shown, 5 minutes, Cancel on the row or c on its /login page), and without the
  CLI it says how to install it. Only Codeium's two servers get the key; requests send the installed CLI's version
  (`devin --version`, the pinned 3000.12.57 without one). Signing out leaves the CLI signed in. Windsurf's browser
  sign-in, which refused Devin accounts with "Invalid redirect URI", moves to a Windsurf row for Windsurf (Enterprise)
  accounts (one made in 0.1.248 signs in again there). Live check with the user's Devin CLI key: 314 models listed, and a user JWT.

## 0.1.251 (2026-12-01): the Windows build again

- 0.1.249's added-folder test checked two Unix system folders that Windows does not have, so the Windows release builds of
  0.1.249 and 0.1.250 stopped; this release carries 0.1.250 to Windows as well.

## 0.1.250 (2026-12-01): every model on Mistral gets its reasoning back

- The own loop sends each model's earlier reasoning back to Mistral (as thinking blocks) for every model, not only
  DeepSeek. Without it GLM-5.3 Flash stopped thinking as a run went on (97% of first calls thought, 23% of calls 30-99,
  6% after call 100; pi, which sends it back, kept about half) and fell into trial-and-error loops: in the clean GLM round
  of 2026-12-01 tazuna was last of four harnesses (judge 4.89 against OpenCode's 6.57) with six one-hour timeouts.
  A model without reasoning sends nothing extra.

A/B on the six GLM tasks that went worst (hugo-section-slug, hugo-template-return, prometheus-duration-parens,
rclone-archive-symlinks, lazygit-mnemonic-prefix, caddy-unix-socket-close), 2 runs each, zai-glm-5-3-flash at high on
Mistral, 45-minute limit, two blind judges (2 passes each, one pool per task):

| Arm | Sol judge | Opus judge | All hidden tests pass | Timeouts | Calls a run | Minutes a run | Cost |
|---|---|---|---|---|---|---|---|
| 0.1.239 (Mistral: DeepSeek only) | 5.04 | 4.58 | 4/10 | 2 | 140 | 25.5 | $1.93 |
| 0.1.239 + reasoning back | **6.04** | **5.92** | **6/12** | **0** | **94** | **18.6** | **$1.81** |

Both judges beyond the ±0.75 noise threshold; per task (Sol) better on four of six (prometheus +4.25, hugo-template +1.5,
lazygit +1.25, rclone +0.5), worse on hugo-section (-0.5) and caddy-unix (-1.0). Cost: the sum over tasks of the mean
per finished run at Mistral's list price. The GLM comparison with the other harnesses is to be run again on this version.

## 0.1.249 (2026-12-01): another repository from one conversation

- When Claude keeps a session in a worktree and refuses git or edits outside it, the agent offers to leave the isolation
  (ExitWorktree, keep) instead of asking you to open another session and paste a prompt there. Prompt: one line appended
  to claude's prompt in live repo-profile sessions, about +42 input tokens a request (194 characters, estimated; cached);
  headless and benchmark runs, the lean profiles and the own loop unchanged.
- The isolation shows: the desktop's header says "Worktree only" by the folder, its menu names the worktree and has Leave
  isolation (a message asking Claude to leave it; the worktree stays); the terminal says it once. Read from claude's
  refusals, EnterWorktree and ExitWorktree, and the session's entry in ~/.claude.json (read only).
- Folders added to a conversation: /add-dir PATH in the terminal (/add-dir lists them, /add-dir remove PATH takes one off)
  and Add folder… in the desktop's folder menu, which lists them, each with its ×. Claude starts again with --add-dir for
  each and the conversation goes on (its cache is written once more); a resumed conversation keeps them; the own loop
  counts them as the project in auto's and edits' checks; the review sandbox may write in them, with .git and the other
  files that run later still closed. The home folder, /, system folders and key stores are refused.

## 0.1.248 (2026-12-01): Devin as a sign-in for the own loop, opt-in behind its warning

- Devin as a sign-in for the own loop, opt-in behind its warning (it signs in as the Devin CLI; Cognition may suspend the
  account, and its terms forbid using Devin to build competing products): Windsurf's browser sign-in for a key tazuna
  keeps, the account's models in /model and the desktop picker (each with its window; a credit multiplier in its name),
  and a Connect and protobuf client in the engine (devin.rs) that streams text, thinking and tool calls, with usage, a
  refused JWT asked for again once, a refused key signing the login out, and a long history refused as an internal error
  read as too long (auto-compaction). Untested against a live account; no metric moves.

## 0.1.247 (2026-12-01): a compaction says so while it runs, and on its receipt

- A compaction says so while it runs, wherever it started (/compact, Compact, or Claude by itself mid-reply): "compacting
  the conversation" with its own time on the working row or the reply's fold, "Compacting…" in the composer's strip; a
  conversation that once compacted mid-reply no longer hides the working row of every later reply (a /compact there showed
  nothing but Stop). Its receipt says what the cost went into ("Compacting the conversation | $0.344 | 1 min 2 s", or
  "includes compacting"), and a Claude compaction that failed is said in words.

## 0.1.246 (2026-11-30): a reply replayed after it was written has no first-token time or speed

- A provider that lets the model write the whole reply and then replays it as a stream (Mortera's Claude: the wait
  before the first piece grew with the reply, 2 s for 32 tokens to 67 s for 5,146, then all of it in 0.3-2.6 s at
  400-5,300 tok/s) no longer shows that wait as a time to first token or the replay's pace as a writing speed: a call
  faster than 250 tok/s after a wait three times as long as its pieces took, or 20 tokens and more in one piece, counts
  as handed over at once. Reasoning a provider keeps back still keeps its wait; a fast provider is still timed. Over
  every recorded call, only replay-like ones changed (one DeepSeek route's 243 tok/s became 192).

## 0.1.245 (2026-11-30): Claude's models under every provider that lists them

- /model lists Claude's models under every provider that offers them (Mortera, OpenRouter, Cheaper Inference, SubRouter,
  the models.dev gateways, and a new Anthropic provider for an API key). They run on tazuna's own loop with that
  provider's key and price; the Claude subscription's rows still run through the claude CLI.
- A reopened conversation keeps a retried call's timings in its receipt.

## 0.1.244 (2026-11-30): subagents for the desktop app's subagent view

- The view sends a conversation's subagents (claude's Agent tool): each one's name, type, model, status, start and end
  on the wall clock, its newest step and step count, tokens, and an estimated cost. Its full steps, prompt and result come
  with the new `sub` op, read from claude's transcript only when a detail asks.
- A kill (no answer to a stop) or a crash ends the subagents still running, as stopped. A Stop claude refuses is said
  with its task ("Couldn't stop X: ..."); the terminal prints "stopping X" again.
- An edit, retry or hand-off moves the subagents' places with the reply they belong to.

## 0.1.243 (2026-11-30): a chat that closes with [[agent]] hands off; reply parts no longer run together

- A chat reply that ends with `[[agent]]` hands the question to the agent, as one that starts with it does. GPT-6.2 Sol
  on Mortera narrated its plan first ("I'm going to review this as a product…") and closed with the marker, and the chat
  stopped there. A mention inside a sentence is still an answer.
- A reply that comes in several message parts (the Responses API; GPT on Mortera narrates, then answers) gets a
  paragraph break between them, live and in the history: "…the experiences.I'm locating…" and "…snapshot.# Crypto
  market outlook" ran together.

## 0.1.242 (2026-11-30): a chat says which model it was sent to, not which it is

- 0.1.241's line told the model its name as a fact, so a provider serving another model behind that name would have it
  repeat the name, and asking a model what it is is how the user checks for that. The line now says what tazuna sent the
  conversation to and that the model cannot verify it: asked, it answers "sent to deepseek-v4.1-flash-1017-fast through
  mortera.cloud; I can't verify that myself". Checking what really serves a model needs evidence outside it (its
  tokenizer's count of a fixed text, the response's shape); a check for that in tazuna is next.

## 0.1.241 (2026-11-30): a chat on the own loop knows its model's name

- A chat on the own loop now tells the model its own name and route ("You are deepseek-v4.1-flash-1017-fast, run by
  tazuna through mortera.cloud"), as the coding agent's prompt has since 2026-11-05. Asked "what is your model name?",
  DeepSeek V4.1 Flash 1017 Fast on Mortera answered "Claude, made by Anthropic", and another time "OpenAI, GPT": DeepSeek
  models often name another vendor when nothing tells them. Its tokens counted as DeepSeek's (685 against 668 on
  Mistral's DeepSeek for one text), so the model is what Mortera says it is. `TAZUNA_NO_IDENTITY` leaves the line out.

## 0.1.240 (2026-11-30): a retried call's time to first token

- A call that streamed a little, failed and was tried again kept the failed try's first token, so its time to first
  token came out negative and the window's chart drew its line far below the card. The new try times from its own first
  token, a negative time is dropped, and the chart keeps every point inside its box.
- Bench: the jail now hides the whole home folder but the tool installs and the bench homes (deny by default, after a
  security review of the leak fix); checked with a run of each harness.

## Bench leak found 2026-11-30: own-loop rounds of 2026-11-28 to -30 partly contaminated (bench only)

A transcript study found runs reading reference fixes that the jail did not hide: other runs' logs left in
`bench-homes/.runlogs`, other tasks' Go module caches (one held the merged prometheus fix), build worktrees of this repo in
the VM's home folder with every `solution.patch` and hidden test (made for the 2026-11-29 and -30 A/B builds), and an
archive there. `leakscan.py` missed it twice over: it did not read the VM's transcript names (effort after `~`) since
2026-11-28, and it skipped labels with a letter after the version. Fixed: `run.py`'s jail lays tmpfs over `.runlogs` and
every module cache but the run's own, and over any bench copy or archive in the home folder (checked from inside the
jail); `leakscan.py` reads those names and flags such reads (`bench-copy`). Rescanned, the rounds below compare harnesses
only on tasks where none of them read reference material:

| Round | tasks clean for all | on those tasks |
|---|---|---|
| 2026-11-28 own loop, off | 3 of 3 | unchanged: pi 5.44, tazuna 4.89, OpenCode 4.33, OMP 3.61 |
| 2026-11-28 own loop, high / max | 1 of 3 (caddy) | high: pi 9.33, tazuna 8.33, OMP and OpenCode 8.33; max: OpenCode 9.17, pi 8.83, OMP 8.67, tazuna 8.33 |
| 0.1.236 A/B, study tasks | 1 of 3 (caddy) | 0.1.235 9.50, 0.1.236 8.17, pi 8.83: the +1.44 does not hold (0.1.236's runs read reference material on the other two) |
| 0.1.236 held-out round | 0 of 3 | no clean comparison |
| 12-task round, 2026-11-29 | 4 of 12 | pi 8.04, tazuna 7.88, OMP 7.79, OpenCode 7.29 |
| reasoning back on / off | 8 of 12 | 7.25 / 6.88: holds, with half the cost and time |
| importer tests, self-review | 4 and 10 of 12 | no gain either way: both stay off |

What stands: the efficiency of reasoning back on Mistral (calls, cost and time do not depend on reading a fix), the off
fix (2026-11-28 off was clean), and that self-review and importer tests do not help. What does not: 0.1.236's quality
gain, and any own-loop ranking at high or max beyond "within noise". A clean 12-task round of tazuna, pi, OMP and OpenCode
on the fixed jail is queued (2026-12-01); until then the own-loop numbers at high and max are provisional. The Claude-path
round of 2026-11-28 is not affected on tazuna's side (its recordings show no such reads); Claude Code keeps no transcript
to check.

## 0.1.239 (2026-11-30): GPT on Mortera streams again; a chat that says it has no live data hands off

- GPT models on Mortera Cloud stream again: the answer shows as it is written, with its speed. They went unstreamed in
  0.0.70 because Mortera's streamed Responses carried no usage (the cost cap saw nothing, everything looked uncached);
  they carry it now (`response.completed`, cached tokens too; checked 2026-11-30).
- A chat whose reply opens by saying it cannot reach live data or the web ("this session has no live market feed", "I
  can't browse the web") hands the question to the agent, as a reply of `[[agent]]` does. GPT-6.2 Sol on Mortera at xhigh
  answered a crypto-market question that way instead of handing off (the hand-off line works 266 of 268 times in
  bench/handoff.py; four tries of the same question handed off). Only the first 300 characters and a refusal's wording
  count: an answer about real-time systems stays an answer.

## 0.1.238 (2026-11-30): a mode change after the reply no longer leaves the conversation "working"

- Switching the mode (Full, Auto, ...) after a reply finished made the conversation look busy: claude reports the change
  as a status with nothing in it, and tazuna took that for a new turn. The next message was queued behind nothing and Stop
  showed until the next reply. A status now counts as work only while a turn runs or when it says something (requesting,
  compacting). No metric moves.
- `TAZUNA_VERIFY_IMPORTERS` and `TAZUNA_NO_SEND_REASONING`, two switches for benchmarks, off by default. Measured on 12
  tasks x 3 runs (2026-11-30): testing the packages that use a changed one gave no gain (judge 6.91 vs 7.03, +73% time);
  without reasoning back on Mistral, judge 6.74 vs 7.06, all hidden tests 24 vs 28 of 36, +71% cost, twice the time.
  Both stay off; reasoning back stays on.
- The desktop's first view without claude on PATH no longer reads the run log after the model list: the start's pick
  (0.1.228) reads it on a thread while the local servers are probed and the catalog is built, and parses only lines with
  "live" in them. On an M4 Pro Mac VM with 6,001 synthetic run rows (`bench/local_latency.py`, 30 warm runs per build),
  median/p95 first view 113.9/132.0 ms to 105.8/122.7 ms; with every row live, 128.3/134.6 to 119.8/126.1. With claude
  installed the start never picks, and nothing changes (97 ms). One short-lived thread per start; release binary +16 B.
  `bench/local_latency.py` also times the usage page, usage sources and own-loop /compact (`--older` skips them on a
  binary before 0.1.235). (Devin)

## 0.1.237 (2026-11-29): the terminal pins a waiting question; zen shows the cache share; no middle dots

From an outside UI review (its D10 and D11). No metric moves: render time 8 ms before and after, startup, CPU, memory and
binary size unchanged (`bench/render_ms.py`, `bench/footprint.py`).

- Cockpit pins a permission question at the top of the transcript while its step is scrolled out of view (the question,
  the call, its keys; "answer with an empty box" while a draft is typed), so a long stream no longer hides the one
  decision that blocks the run. Zen keeps its asked step at the live end already.
- Zen's status row says "87% cached" after the cost (the same share as the desktop's, 100 only when all of it was), the
  first thing it drops when narrow.
- No "·"-joined phrases on any terminal screen: one-row text uses spacing, wrapped text commas, a provider's reasons a
  line each; commands and messages stay as they came. The expired-cache row fits cockpit's context panel.

## 0.1.236 (2026-11-29): the own loop's DeepSeek gets its reasoning back on Mistral; thinking off stops later

Two causes found in the 2026-11-28 round's transcripts, each fixed and measured against tazuna 0.1.235 (the round's own
binary) in an A/B on the bench VM: DeepSeek V4.1 Flash 1017 through Mistral's API on the Vibe plan, caddy-quoted-braces,
hugo-template-return and k6-run-once, both arms interleaved in one round, 60-minute limit (a cut-off run judged from the
work it left). Judge: blind GPT-6.2 Sol xhigh through SubRouter, one pool per task with both arms and pi 1.7.0's runs of
2026-11-28 at that level as anchors, 2 passes. Judge = mean of the task means over all attempts; cost and minutes = sums
over the tasks of the mean per finished run at Mistral's API prices (`ab_rb.py`, `ab_offfix.py`).

**High: reasoning back.** At high tazuna wrote 837 output tokens a call against 480-591 for OpenCode, OMP and pi, at half
their context a call: they send DeepSeek its earlier reasoning back, tazuna did not on Mistral, so the model planned again
at every step. Mistral refuses `reasoning_content` (422, extra_forbidden) and takes the reasoning as a thinking block of
the assistant's content; a probe showed it reaches the model (the prompt grows by its length, a code word planted only
there was recalled, never in the control). 3 runs per arm and task:

| high | judge | caddy / hugo / k6 | all hidden tests pass | cost, three tasks | minutes | output a call | calls a run |
|---|---|---|---|---|---|---|---|
| 0.1.235 | 6.50 | 9.50 / 4.00 / 6.00 | 5 of 9 | $0.40 | 49 | 770 | 79 |
| 0.1.236 | 7.94 | 8.17 / 7.17 / 8.50 | 8 of 9 | $0.20 | 22 | 533 | 45 |
| pi 1.7.0 (2026-11-28) | 6.50 | 8.83 / 4.50 / 6.17 | 5 of 9 | $0.50 | 38 | 591 | 72 |

Judge +1.44 (beyond the 0.75 noise line), half the cost and less than half the time. Beside the 2026-11-28 round (another
day; 0.1.235 measured then at 52 minutes and $0.48, today at 49 and $0.40), tazuna at high is now the fastest of the four
(OMP 28 minutes, pi 38, OpenCode 47) and the cheapest ($0.44-0.56 for the others). Mistral Vibe use: $1.80 at API prices.

**Held-out check (same day, all five interleaved).** The causes were found on the three tasks above, so the gain was
checked on three others the study never looked at (hugo-section-slug, prometheus-duration-parens, terraform-import-foreach),
0.1.236 and 0.1.235 beside pi 1.7.0, OMP 19.2.1 and OpenCode 2.4.2 on their own Mistral support, 3 runs each, one judge
pool per task with all 45 runs (`ho.sh`, `ho_report.py`):

| high, held out | judge | hugo / prometheus / terraform | all hidden tests pass | cost, three tasks | minutes | output a call | calls a run |
|---|---|---|---|---|---|---|---|
| tazuna 0.1.236 | 6.56 | 7.83 / 6.17 / 5.67 | 6 of 9 | $0.29 | 31 | 567 | 62 |
| tazuna 0.1.235 | 7.28 | 8.17 / 8.17 / 5.50 | 7 of 9 | $0.37 | 42 | 785 | 77 |
| pi 1.7.0 | 6.89 | 7.50 / 6.50 / 6.67 | 6 of 9 | $0.40 | 36 | 525 | 73 |
| OMP 19.2.1 | 6.89 | 8.00 / 6.83 / 5.83 | 6 of 9 | $0.28 | 31 | 488 | 69 |
| OpenCode 2.4.2 | 6.94 | 7.33 / 7.67 / 5.83 | 6 of 9 | $0.46 | 42 | 471 | 87 |

The saving holds: 22% less cost and 26% less time than 0.1.235, output a call down from 785 to 567, level with OMP as the
cheapest and fastest. The quality gain does not: all five lie within 0.72, inside the 0.75 noise line, 0.1.236 the lowest
(prometheus: every run of both versions passed its hidden test; one 0.1.236 run judged 4.5 pulled its mean down). Read
the study tasks' +1.44 as mostly noise and selection: tazuna 0.1.236 is level on quality at high and among the cheapest
and fastest, not ahead. Mistral Vibe use: about $5 at API prices.

**Off: no pass note.** With thinking off the "tests pass, finish" note worked as a stop order: runs ended after their
first green test run, often on a scratch test. At effort off (and none) that note and the "nothing changed" note are no
longer sent; high and max send the same requests as before. 5 runs per arm on caddy and k6, 3 on hugo:

| off | judge | caddy / hugo / k6 | all hidden tests pass | cost, caddy + k6 | minutes, caddy + k6 |
|---|---|---|---|---|---|
| 0.1.235 | 4.52 | 6.90 / 3.17 / 3.50 | 6 of 13 | $0.11 | 18 |
| 0.1.236 | 5.16 | 6.90 / 3.17 / 5.40 | 9 of 13 | $0.21 | 32 |
| pi 1.7.0 (2026-11-28) | 5.39 | 7.33 / 4.17 / 4.67 | 4 of 9 | | |

Judge +0.64 (inside noise; k6 +1.90), three more runs passing every hidden test, at about twice the cost and time on the
two tasks every run finished (hugo: 0.1.235 finished none of 3 inside the limit, 0.1.236 one). Level with pi at off now.
Mistral Vibe use: $3.33 at API prices (unfinished runs counted at $0.30).

- The own loop sends DeepSeek its earlier reasoning back on Mistral's API, as Mistral's thinking blocks.
- At effort off/none: no pass note and no "nothing changed" note. A failed test check no longer counts its rounds ("round
  1 of 2"), and before each test check the run's added lines are scanned once for debugging leftovers (`DBG`, Go
  `fmt.Fprint*(os.Stderr` and `println(`, `console.log(`, `breakpoint()`, new scratch test files), listed back to the
  model; skipped with `--no-verify`.
- Mortera: the balance counts rupiah held for calls under way (it read "Rp 0 left" during a call while credits remained).

## Own loop against OpenCode, OMP and pi at three thinking levels, 2026-11-28 (bench only)

The README's cheap-model round again, for tazuna 0.1.235's own loop (`tazuna-ownmisv`, `--no-escalate`: no Claude use)
against OpenCode 2.4.2, OMP 19.2.1 and pi 1.7.0 on their own Mistral support (run.py's `-misv` harnesses), all on
DeepSeek V4.1 Flash 1017 through Mistral's API on the Vibe plan, at three levels: off (no thinking, "none" on the wire),
high (DeepSeek's level that stands for xhigh) and max. caddy-quoted-braces, hugo-template-return and k6-run-once × 3 runs
per harness and level, one round per level with the four harnesses interleaved, no web, a build cache of its own per
run, on the bench VM (8 vCPU), unattended (`own-1235.sh`). Judge: blind GPT-6.2 Sol xhigh through SubRouter, one pool
per task and level holding the four harnesses' runs, 2 passes (`own-1235-judge.sh`). Per harness: judge = the mean over
the three tasks of each task's mean over all 3 attempts, a run cut off at the time limit judged from the work it left
(below), the finished runs alone in brackets where they differ; hidden tests = runs passing all of them, of 9; cost = the
sum over the three tasks of the mean cost per finished run at Mistral's API prices ($0.30/M input, $0.007/M cached input,
$1.20/M output; tazuna's own count at those prices, the others' from their tokens); minutes likewise; cached input =
cache reads / all input, the mean over runs (`report_1235.py own`).

Off, 8 runs at once (minutes hold the re-runs, at 3 at once):

| Harness | Judge | caddy / hugo / k6 | All hidden tests pass | Cost, three tasks | Minutes | Cached input |
|---|---|---|---|---|---|---|
| pi 1.7.0 | 5.44 (5.97) | 7.33 / 4.17 / 4.83 | 4 of 9 | $0.46 | 111 | 98.0% |
| tazuna 0.1.235 | 4.89 | 6.50 / 3.83 / 4.33 | 3 of 9 | $0.36 | 76 | 97.8% |
| OpenCode 2.4.2 | 4.33 | 5.67 / 3.17 / 4.17 | 2 of 9 | $0.51 | 79 | 98.6% |
| OMP 19.2.1 | 3.61 (3.78) | 2.67 / 3.00 / 5.17 | 2 of 9 | $0.84 | 118 | 99.0% |

High, 6 at once:

| Harness | Judge | caddy / hugo / k6 | All hidden tests pass | Cost, three tasks | Minutes | Cached input |
|---|---|---|---|---|---|---|
| tazuna 0.1.235 | 6.39 | 8.33 / 5.00 / 5.83 | 6 of 9 | $0.48 | 52 | 98.1% |
| pi 1.7.0 | 6.39 | 9.33 / 5.17 / 4.67 | 5 of 9 | $0.50 | 38 | 97.4% |
| OMP 19.2.1 | 6.33 | 8.33 / 4.17 / 6.50 | 6 of 9 | $0.44 | 28 | 98.0% |
| OpenCode 2.4.2 | 6.06 | 8.33 / 4.17 / 5.67 | 6 of 9 | $0.56 | 47 | 98.2% |

Max, 6 at once:

| Harness | Judge | caddy / hugo / k6 | All hidden tests pass | Cost, three tasks | Minutes | Cached input |
|---|---|---|---|---|---|---|
| tazuna 0.1.235 | 6.39 | 8.33 / 4.83 / 6.00 | 5 of 9 | $0.52 | 41 | 97.8% |
| OpenCode 2.4.2 | 6.33 | 9.17 / 5.17 / 4.67 | 5 of 9 | $1.03 | 60 | 98.6% |
| OMP 19.2.1 | 6.33 | 8.67 / 4.33 / 6.00 | 6 of 9 | $0.51 | 32 | 98.3% |
| pi 1.7.0 | 6.17 | 8.83 / 4.50 / 5.17 | 6 of 9 | $0.54 | 40 | 97.9% |

- Quality: level at high (gaps up to 0.33) and at max (up to 0.22), under the 0.75 line; tazuna 6.39 at both, first
  with pi at high and by 0.06 at max. At off pi leads tazuna by 0.55 (within noise); OMP trails pi by 1.83 and tazuna by
  1.28 (beyond it), OpenCode by 0.72. Off to high adds 0.95-2.72 for every harness, beyond noise for all four; high to
  max moves none beyond it (OpenCode +0.27, pi -0.22, tazuna and OMP 0.00).
- Cost: tazuna the least at off (23% under pi, 30% under OpenCode, 58% under OMP); OMP the least at high (tazuna 10%
  more, inside the 15% line); at max tazuna, OMP and pi within 7% of each other while OpenCode costs 84% more than at
  high. Off to high costs tazuna 35% more, OpenCode 10%, pi 9%, and OMP 48% less (with thinking off its runs went the
  longest). High to max: 8-15%, OpenCode 84%.
- Cached input 97.4-99.0% everywhere (Mistral reports no cache writes), no harness more than 1.6 points from another.
- Minutes, within a level only: OMP the fastest at high and max; tazuna the slowest at high (52 against 28-47) and third
  at max.
- Time limit and re-runs: at 8 at once the VM ran at a load average of ~60 (every run building Go with a cold cache of its
  own) and Mistral rate-limited calls (429); 6 of off's 36 runs hit the 90-minute limit, all on hugo-template-return
  (tazuna 1, OMP 2, pi 3). Re-run once at 3 at once: 4 finished (tazuna's in 30 minutes, OMP's in 66, pi's in 46 and
  81), OMP r1 and pi r0 hit the limit again. High and max then ran 6 at once: no limit at high, one at max (tazuna, hugo),
  which finished on its re-run in 18 minutes.
- Unfinished runs in the pool: judge.py's `JUDGE_PARTIAL=1` judges a run that ended without a result row from its
  `<run>.diff.partial`, told to the judge as unfinished at the time limit with hidden tests not run; a re-run that
  finished replaces it. Leaving them out flattered the harnesses that time out: in the same pool the finished runs alone
  give pi 5.97 and OMP 3.78; a first off pool without them (`judge-own1235-off.sol.jsonl.without-partials`) had pi 5.67,
  tazuna 4.72, OpenCode 4.33, OMP 3.81.
- Fixes for off, found before the round (`smoke_levels.py`, one tiny task per harness and level, and the relay log): OMP
  sent "low" for `--thinking off` (its default thinking format sends the lowest level, and the model thought), now
  `reasoningDisableMode: none-effort` sends "none"; OpenCode sent "off", which Mistral refused (422), now "none". run.py's
  relay log keeps every request field but the conversation and tools, plus the user agent; a time limit's error reads
  "timeout after Ns".
- On the wire: the relay log holds 11,439 calls from OpenCode, OMP and pi; at off every one "none", at high and max every
  agent call "high" or "max", and 49 side calls (session titles and the like: two messages, at most one tool) went
  without thinking (OpenCode 18, OMP 31). tazuna calls Mistral itself and was checked by a smoke call at each level.
- Spend: $19.74 of Vibe plan use at API prices for the finished runs, about $22.5 with the timed-out ones (estimated: an
  unfinished run leaves no usage row). Judging: 24 calls (18, and 6 for off's first pool), about $0.12 of SubRouter money.
- Not comparable with the 2026-11-12 round (one SubRouter route at high, Fable 5.2 judge; tazuna 0.1.106, OpenCode 2.2,
  OMP 18.18, pi 1.5).

## Earlier Claude-path rounds judged again beside 2026-11-28 (bench only)

Every surviving complete set of the README's earlier Claude-path setups on the six Go tasks went into one pool per task
and model with the 2026-11-28 runs: blind GPT-6.2 Sol xhigh through SubRouter, 2 passes, hidden-test results given, run
on the Mac from a merged copy (diffs from both machines, result rows from the VM; `judge-ver-*.sol.jsonl`). Pools: Opus
5.5 low, 12 runs a task (Claude Code 2.1.319 and tazuna 0.1.83 with and without boss mode, 2026-11-09 on the Mac, 2
each; the 2026-11-28 pair, 3 each); Opus 5.5 medium, 12 (Claude Code 2.1.295 and tazuna 0.0.28, 2026-10-09, and 0.0.32's
opt-in boss mode, 2026-10-10, on the Mac, 2 each; the 2026-11-28 pair); Sonnet 5.5 medium, 7 (tazuna 0.0.37, 2026-10-11,
1; the 2026-11-28 pair). About 39 calls (a stream retry, and a reply cut off on one task judged again), $0.078 of
SubRouter money. Old to new, judge / runs passing every hidden test / cost per task:

- Opus low: Claude Code 6.42 to 6.47, 8/12 to 13/18, $0.55 to $0.54; tazuna 6.17 to 6.42, 8/12 to 12/18, $0.40 to $0.41.
  Boss mode, 0.1.83: 6.00, 7/12, $0.25.
- Opus medium: Claude Code 7.08 to 6.67, 8/12 to 11/18, $0.91 to $1.05 (+16%); tazuna 7.29 to 6.86, 8/12 to 12/18, $0.66
  to $0.93 (+41%). Boss mode, 0.0.32: 7.42, 8/12, $0.45.
- Sonnet medium: tazuna 6.00 to 5.69, 4/6 to 10/18, $0.22 to $0.21; Claude Code 2.1.332 6.06, 10/18, $0.26 (no earlier
  run on Sonnet medium).
- Every judge change is inside the 0.75 line; tazuna's cost rise on Opus medium is beyond the 15% line, Claude Code's at
  it. The 2026-11-28 runs score up to 0.27 apart from their own round's pools (Claude Code on Opus medium: 6.67 here,
  6.94 there).
- Setups differ beyond the version: the Mac against the bench VM; the October runs came before the jail (web and the
  repos' history open; the leak scan flags none of these runs); 2 runs a task then, 3 now; boss mode not run now.
- Left out: tazuna-dsexplorer-v47 (0.0.48's DeepSeek explorer, measured and dropped, never the default) and
  tazuna-advisor-v37 (opt-in, Opus advising Sonnet); the 2026-11-10/11 rounds (Claude Code 2.1.322, tazuna
  0.1.91-0.1.96), whose diffs survive on the VM but whose rows were lost from results.jsonl (their claude-11xx.out logs
  keep hidden tests and cost, not the cache split); the VM's own 2026-11-09 round (v1124, 3 tasks).
- Claude Code versions: 2.1.319 from bench/realwork/claude-low-1109.sh; 2.1.295 from the claude version tazuna's own
  sessions recorded on the Mac that day (cc-v31's diffs were written 16:11-16:47 on 2026-10-09; 2.1.296 came at 22:33).

## Claude path against Claude Code on seven models and efforts, 2026-11-28 (bench only)

The README's Claude-path round again, for tazuna 0.1.235 (`--no-boss`, as on 2026-11-11) against Claude Code 2.1.332, on
Opus 5.5 medium and six more configs: the same six Go PRs × 3 runs, both harnesses interleaved in one round per config,
8 runs at once on the bench VM (8 vCPU), unattended. Haiku high was stopped after 8 of 18 runs for Claude Code and 9 for
tazuna; Sonnet and Opus high finished no run. Judge: blind GPT-6.2 Sol xhigh through SubRouter, one pool per task and
config, 2 passes. Per harness: judge = the mean over the six tasks of each task's mean; hidden tests = runs passing all
of them; cost = the sum over the six tasks of the mean cost per run (API prices; plan runs, not billed); minutes
likewise; cached input = cache reads / (input + cache writes + cache reads) per run (tazuna's own cache-hit measure,
`Usage::cache_hit`), the mean over runs. Each cell reads Claude Code / tazuna:

| Model, effort | Judge | All hidden tests pass | Cost, six tasks | Minutes | Cached input |
|---|---|---|---|---|---|
| Haiku 5.5 low | 6.78 / 6.39 | 11 / 9 of 18 | $0.28 / $0.22 (-22%) | 109 / 89 | 96.3% / 95.0% |
| Sonnet 5.5 low | 5.97 / 5.97 | 9 / 9 of 18 | $1.43 / $1.15 (-20%) | 67 / 72 | 94.8% / 91.6% |
| Opus 5.5 low | 6.42 / 6.47 | 13 / 12 of 18 | $3.26 / $2.48 (-24%) | 95 / 87 | 94.8% / 91.6% |
| Haiku 5.5 medium | 6.39 / 6.50 | 10 / 10 of 18 | $0.71 / $0.73 (+3%) | 146 / 130 | 97.0% / 96.3% |
| Sonnet 5.5 medium | 6.19 / 5.94 | 10 / 10 of 18 | $1.59 / $1.27 (-20%) | 81 / 76 | 94.3% / 91.5% |
| Opus 5.5 medium | 6.94 / 6.83 | 11 / 12 of 18 | $6.31 / $5.59 (-11%) | 128 / 114 | 96.0% / 93.2% |
| Haiku 5.5 high, cut short | 6.96 / 6.04 | 6 of 8 / 5 of 9 | $1.77 / $1.60 (-10%) | 129 / 121 | 97.4% / 96.4% |

- Quality: level in the six complete configs (gaps 0.00-0.39, under the 0.75 line); hidden tests within 2 runs of 18
  everywhere. On the cut-short Haiku high Claude Code leads by 0.92 on 1-2 runs a task, too few to tell.
- Cost: tazuna less in six of seven, 20-24% on four (beyond the 15% line), 11% on Opus medium and 10% on Haiku high
  (inside it), level on Haiku medium. On Opus medium the lead was 25% on 2026-11-11; that table summed task medians, and
  by medians this round is $6.07 against $5.29 (13% less): Claude Code costs 10% more than then, tazuna 27% more. Medians
  also put Haiku medium at 25% less ($0.56 against $0.42): a few long tazuna runs lift its mean.
- Cached input: tazuna 0.7-3.2 points lower in every config, because it reads 15-21% fewer cached tokens a run (fewer
  calls, a shorter prompt) while writing about as many; the lower share comes with the lower cost, not against it.
- Minutes: tazuna faster in six of seven (6-19%), slower on Sonnet low (+7%). With 8 runs at once on 8 vCPU the minutes
  carry the load and are not comparable with earlier rounds.
- A second judge on Opus medium, GPT-6.2 Astra xhigh: Claude Code 6.56, tazuna 6.75 (Sol: 6.94, 6.83). Both judges have
  the harnesses level, yet Astra puts only 34 of the 67 pairs Sol tells apart (51%) in the same order.
- Judge calibration, Sol xhigh against Fable 5.2 high on pools Fable had judged: code tasks (own6, 60 answers) 68% of the
  pairs Fable tells apart in the same order (156 of 231), answer and review tasks (rep1c, 48 answers) 54% (45 of 84);
  Fable agrees with itself on 76% across re-judged pools (2,128 pairs). Per-run scores depend on the judge: compare means
  within a round; these scores are not comparable with the Fable- or Opus-judged rounds.
- Judging cost about $0.22 of SubRouter money. The runs used $79.68 of plan usage at API prices (233 runs).
- Footprint, measured before the round on the same VM (Linux x86_64): `bench/tier0.sh` at 0.1.235: binary 8.44 MB,
  replay render 6 ms, first frame 5.9 ms, UI 10.6 MB RAM at 1.8% CPU while animating, tool server 4.8 MB, first turn
  2,863 input tokens (claude 2.1.332). A whole agent run on one small fix (`bench/agent_footprint.py`, 2 runs each):
  tazuna's own loop on Mistral's DeepSeek V4.1 Flash 1017 at high 16.6-17.3 MB, tazuna on the claude CLI 2.1.332 (Haiku
  5.5 low) 246-250 MB; on the same Mistral model pi 1.7.0 115-116 MB, OMP 19.2.1 302-329 MB, OpenCode 2.4.2 508-557 MB
  (one of its two runs did not fix the bug). The own loop's first two tries stopped at once (no price for the dollar cap
  on a `--provider` URL) and are left out. Claude Code's own UI was not measured again.

## 0.1.235 (2026-11-27): compaction for the own loop

A safety net for sessions near their model's window (the own loop had none: such a session failed). Runs that stay below
the threshold are unchanged (same requests, no extra calls); the quality of a run that compacts is measured by an A/B
on Mistral Vibe's DeepSeek V4.1 Flash 1017 at high (forced compaction at 80k vs none), tasks-hard caddy-tls-automate-names,
prometheus-replay-mmap and prometheus-wbl-checkpoint, 3 runs each, both arms the same day, Opus 5.5 xhigh judging each
run's pair (7 calls: the 80k arm has no result for replay-mmap r1 and r2). Costs at the plan's reference (API) prices:

| | none | forced at 80k |
|---|---|---|
| runs finished in the 90-min limit | 9 of 9 (2 replay-mmap attempts timed out under 12 parallel agents, ran again) | 7 of 9 (replay-mmap: 4 of 5 attempts timed out, 2 of them with 4 agents) |
| compactions per run | 0 | caddy 0, 0, 0 (peaks 67-73k); prometheus 1, 1, 2, 2; the timed-out 2-4 |
| peak context, median / max | 108k / 162k | 81k / 83k |
| judge, all 7 pairs | 6.00 | 5.57 |
| judge, the 4 pairs whose 80k run compacted | 6.25 | 6.50 |
| judge, caddy (neither arm compacted: an A/A) | 5.67 | 4.33 |
| hidden tests | 6/9 | 4/7 (4/9 with the timeouts) |
| the 4 compacted pairs: cost / calls / minutes per run | $0.223 / 86.8 / 39.8 | $0.326 / 110.3 / 67.8 (+46% / +27% / +70%) |

No compacted run lost the thread: after each compaction it read `git status`/`git diff`, re-read the code it was
changing and went on (tests written, run, finished; the wbl runs judged 7, 7, 9). The price is that re-reading, 5-10
calls a compaction, and on the longest runs some investigation done twice: replay-mmap, which peaks at 140-160k without
compaction, reached 197-229 calls and 3-4 compactions where the plain runs beside it finished in 128-132 calls. Judge
differences are inside noise (the caddy A/A pairs differ by 1.33 at 3 runs a task; the line is 0.75 at 12 runs per arm);
cost, calls and time per compacted run are beyond it (the times also differ in load). Plan use for the round: $7.90 at
API prices (incl. $1.36 of 80k runs that ran without the threshold: run.py dropped the variable, fixed, run again).

- `/compact` in an own-loop session, auto-compaction at the Auto-compact setting's share of the usable window (default
  90%; headless runs 90%), and one compact-and-retry on a too-long error (no more 15-minute retries or fallback routes for
  those). One summary call on the same model and key (cache read, output fitted to the window, rejected when it calls a
  tool or is cut off, a text-form fallback twice at most); the new history keeps the system prompt and tools byte-stable,
  then the summary, an acknowledgement and the message. A failed attempt says so and waits until the input grows.
- The summary call counts like any call (cost, the dollar cap, the run log's new `compactions`); the earlier history
  goes to its own file, so rewind, edit and retry from before a compaction still work.
- Context windows for the own loop: a sixth column of models.dev data (input-only windows marked), else the provider's
  own model list; the view shows the usable share ("136k usable (200k window)" where output room is held back).

## 0.1.234 (2026-11-27): Claude's cache warmth, compaction, auto-compact

For the desktop's context and cache numbers (no measurable metric moves: nothing in the prompt, tools or routing of a
run changes; a message starting with "/" now always goes to the agent).
- The session view carries Claude's cache: its TTL, when it goes cold (from the conversation's own last call, also after
  a reopen or a Mac's sleep; recordings now stamp each call's wall time), what the next message re-reads once cold, and
  whether claude offers /compact. An effort or model change, an MCP, boss or profile restart marks it cold; a router chat
  answer or a stopped call no longer moves it.
- `compact_boundary` sets the context to its post-compaction size; `/clear` to 0.
- New op `autocompact` (Settings › Claude auto-compact): sets CLAUDE_AUTOCOMPACT_PCT_OVERRIDE when tazuna starts claude
  (an inherited value stays when unset; never in headless or boss runs).
- A slash command after an undo goes out as typed; the undo note waits for the next message.
- The console reader's status row asks for the sign-in when its console was never visited.

## 0.1.233 (2026-11-27): usage sources, steadier

Fixes after the user tried usage sources (no measurable metric moves).
- Qwen's CLI does not report Individual Token Plans: when it says the plan is not subscribed, tazuna says nothing about the
  plan (no false "no Token Plan") and the desktop offers the console instead; a failed CLI read keeps that state.
- Usage replies echo the desktop's request number (`req`), so the window can tell which click a reply answers; Check
  re-reads that provider fresh (a key permission just turned on shows at once); the CLI is asked only when it matters.
- A console reading's status reads "No reading yet" rather than "not signed in yet".

## 0.1.232 (2026-11-26): choose whose usage tazuna shows, and how

Usage sources (no measurable metric moves).
- Each provider says how its usage can be read and what that needs from you: its API (automatic), a key permission
  (Cheaper Inference's account:read), an Admin key (Mistral: spend only, never tracked), Qwen's CLI (install and sign in),
  its console (the desktop's sign-in window, experimental), counting tazuna's own use against an allowance you enter, or
  nothing. Tracking is per provider (~/.config/tazuna/usage.json, saved under a lock, a broken file never overwritten):
  on by default where an API, a key permission or Qwen's CLI reads it, as before; tazuna reads only what is tracked.
- New app-server ops `usage_sources`, `usage_track`, `usage_allowance` (with `seq`, and an `accounts_credits` reply);
  `/usage track <provider>` in the terminal. Local counting: input + cache writes + output tokens, dollars or model calls
  in a local-time day, week or month (reset days 1-31, the month's last day when shorter), on this machine; an escalated
  run counts for the lane that ran it, a reviewer's cost for none. Console readings from the desktop are read strictly
  and go quiet after an hour.

## 0.1.231 (2026-11-26): provider balances from their own APIs

More providers say what is left, from their documented endpoints (no measurable metric moves).
- OpenRouter reads its key (`/api/v1/key`) and the account (`/credits`) and shows whichever runs out first ("over its key
  limit" when the key's own limit is the one); its free requests a day when that is the plan. Mortera's balance in rupiah
  with a dollar estimate; Cheaper Inference's (it needs the key's account:read scope, and says so); TokenRouter and
  SubRouter through one reader that leaves an unlimited key's placeholder out. For anyone with the key: DeepSeek,
  Moonshot, SiliconFlow, Ollama Cloud, Synthetic, Venice; plan windows marked experimental for MiniMax's Token Plan, Z.ai
  and Zhipu's Coding Plans and Kimi Code; Qwen Cloud's Token Plan through its own `qwencloud` CLI when installed and
  signed in (tazuna never runs its login).
- Each reading is shared by every tazuna process for a minute, read again after a run only for the provider that ran,
  and kept when a read fails; every row carries its numbers and a state (ok, low, out, over), so the desktop and the
  terminal no longer read the prose; a plan window counts as low from 75% and out from 90%.
- The review op takes one file (`path`) and says the project's prefix in its repository, which also fixes a turn's empty
  diff in a project opened at a subfolder.

## 0.1.230 (2026-11-26): live numbers for the window; usage over any range

What the desktop's live stats and new usage ranges need from the core (no measurable metric moves).
- While a model call streams, the app-server view carries `live`: when it started, its first token, the output so far
  (estimated from the streamed pieces, Claude's thinking counts taken over its summary text), the input and cached input,
  the input's cost and the output price, and the call's row; null between calls and while a retry waits. Calls carry
  `plan`, so a plan run reads "at API prices, not billed" while it runs. Time to first token counts from the try that
  answered, not from the first refused one; a router chat answer overlapping an agent call keeps its own call state.
- The `usage` op takes `since` (0: the whole run log; 90 days without it), runs off the command loop, and reads the
  recordings for its signals only when asked, cached per file until it changes.

## 0.1.229 (2026-11-26): the terminal speaks its own words

Design review 14's terminal picks (from desktop/mockups/v12.html; no measurable metric moves).
- The welcome says what tazuna knows ("lean profile · 3 tracked files · /keys for every key") instead of a borrowed
  "Try …" hint; at narrow widths it drops whole facts, never a word.
- The status row's words carry their colour without a dot ("auto   ready", "needs you"); full mode keeps its warn ground.
- A permission question reads "? Allow this command?" (or "Allow this edit?"), the reason on its own line in words, then
  "y allow   n decline"; a own-loop call's suffix ("outside the project") is said once; "always = …" notes are no reason.
- The finished thinking line uses tazuna's "⌁"; background tasks hang on "└".
- The placeholder is "/ for commands, @ for files" (the desktop's), shortened whole where it does not fit.
- Picking the model already in use says "already on <model>" and changes nothing (it printed "effort:  for the rest of the
  session" with no level); the desktop's restored pick of that model says nothing; `--provider` models without levels start
  with none ("effort: none").

## 0.1.228 (2026-11-26): a new user starts on a model that runs; Ctrl+C keeps your words

Design review 14's fixes in the core and the terminal (no measurable metric moves).
- Without Claude Code installed (or found signed out before the first message), a new session starts on a model that can
  run: the own-loop model used most in the last 30 days on the provider and key it ran on (a Mistral Vibe user stays on the
  Vibe key, not Mistral's billed one with the same id), else a free one (a local server's first). Never a paid model nobody
  chose: then the status says "pick a model · /model" instead of "ready". `--model`, `-c` and the desktop's saved pick win.
- A retried call tells the window when the next try is (`retry_at`, `tries` on the retry notice); the retry policy is
  unchanged.
- Ctrl+C with text in the box clears it (↑ brings it back, "ctrl-c again quits"); an empty box quits. Ctrl+D with text
  deletes forward instead of quitting.
- The exit recap starts on its own line instead of running into the message box.
- Claude's slash commands show only on Claude, after tazuna's own under a "Claude" heading.
- Shift+Tab during a permission question no longer changes the mode.
- A message sent while a reply runs or retries shows as queued until it goes (it looked sent); a message typed during a
  chat's hand-off to the agent no longer disappears; the retry line no longer shows twice.
- A turn's time leaves out the wait for your answer to a permission question ("Done 2 s", not 21 s); the cockpit's clock
  too.
- Times under a tenth of a second read "<0.1 s", never "0.0s"; "t/s" for speed; the ctrl-o totals wrap by whole facts.

## 0.1.227 (2026-11-25): each call's timing on its own receipt row

- A call's time to first token, speed and duration stay on its own receipt row: a call that never finished no longer
  hands its row the next call's timing, and a rewind keeps the timings of the calls that remain (#58).
- Calls on tazuna's own loop are timed from when the request goes out, not from when the tool results came back (#59).

## 0.1.226 (2026-11-25): plans priced at their API rates, not billed; TokenRouter

- A run on a plan's key (Mistral Vibe first) is priced at the provider's API rates where they are known (DeepSeek V4.1
  Flash 1017 on Mistral: $0.30 / $0.007 / $1.20 per million) and counted as plan money, billed $0: "on Mistral Vibe plan"
  in the header and the recap ("on plans" when several mix), nothing against the $1 cap or the spend cap, `plan: true` in
  the run log. A plan with no published price shows the plan, never "$0". The desktop gets `provider` and `price_m` on
  the done block. A run never mixes plan and paid routes; an escalation keeps the plan's share apart (`plan_cost_usd`).
- TokenRouter as a provider (the user's addition, `TOKENROUTER_API_KEY`): its public catalog lists the models and picks
  each one's API (Chat, Responses or Messages); prices at the base tier; untrusted until allowed (it publishes no terms).

## 0.1.225 (2026-11-25): the terminal's new look; copy and undo in the message box

Design review 13's approved prototype (desktop/mockups/v10.html, T1-T7), then two independent reviews.
- A working row at the end of the conversation: 手 and a shimmer on "Working", the time, the tokens out and the step, on
  the spinner's own frames (no extra redraws).
- Your messages carry an accent bar and a faint band, in zen and cockpit alike.
- Each finished run says what changed (`main.rs +2 −1  NOTES.md +3  ctrl-o diffs`, a written-over file "rewritten");
  open diffs have tinted rows, line numbers and the changed words marked, with fixed tints in 256 colours.
- The permission mode is a pill that is always shown, auto included; full is warn-tinted ("full · never asks").
- Headings get air and an accent mark; simple maths ($…$, $$…$$, \(…\)) shows as Unicode, while shell text, regexes and
  code stay as written.
- Leaving prints a recap of this sitting (turns, files, cost, time) before the resume command.
- `--theme auto` (the default) reads the terminal's background (OSC 11) and picks light or dark; `--theme terminal` keeps
  the terminal's own background. Keys typed while it asks are kept; a late answer never reaches the message box.
- The message box: a drag copies on release (Cmd+C never reaches tazuna in Ghostty), and pasting over the word you just
  selected still pastes what was on the clipboard before; Ctrl+Z, Cmd+Z or Ctrl+_ undo, with Shift redo.
- Receipts after "edit from here" count only what remains.

## 0.1.224 (2026-11-25): a typed message no longer answers a question; text that fits; Caffeine

Design review 13 (the user's own use, driven in a pty against a scripted model, plus independent reviews).
- A permission question took the keys of a message being typed: the "a" of "explain" approved `git push --force` for the
  whole session. Now a key answers only after a pause and with an empty box; anything else is typed into the box. A
  command auto asks about as destructive takes `y` then Enter, never offers "always", and a message starting with "y"
  keeps it. The question's reason wraps instead of being cut ("· al").
- Esc with messages queued behind the run puts them back in the box (on claude through its `cancel_queued`, where the
  CLI announces it; a restart gives them back too) instead of sending them.
- At 80 columns /usage keeps its reset times (the bars shrink), /model never cuts two models into the same row, and lines
  break between items, the composer between words.
- Without claude on PATH the error says how to get it or pick another model, and Claude's rows say "not installed".
- `--model` names a model on another provider (LM Studio, SubRouter…): the run goes there, as /model would; `-c` and
  `--resume` put an own-loop session back on its provider.
- Quitting without a message leaves no session file; after a conversation the exit line says how to resume.
- Caffeine Inference as a provider (`CAFFEINE_API_KEY`, one model, `router`, $0.2 / $0.05 / $0.5 per M): not trusted
  until the user allows it (its privacy policy allows training on anonymised prompts).
- For the desktop: `asking.risky` / `risky_why`, and `rejected` on a refused send's notice.

## 0.1.223 (2026-11-24): 0.1.220 to 0.1.222 for every platform

None of 0.1.220, 0.1.221 and 0.1.222 was published: GitHub had no macOS runner for one of 0.1.220's builds, and a test
0.1.221 added used a Unix-only stand-in, so the Windows build could not compile its tests (Devin, PR #49: it runs on Unix
only now). Each stayed a draft, as releases do since 0.1.212 until every platform is built. This one carries all three:
a plain chat starting in its mode (0.1.220), the drop to ask when it leaves for an agent profile outside git (0.1.221),
and "please continue" after a stopped hand-off (0.1.222).

## 0.1.222 (2026-11-24): "please continue" after a stopped hand-off carries its question

The user stopped a question a chat had handed to the agent, then wrote "sorry, accidentally stopped it. please
continue"; the next hand-off's agent answered "nothing from it carried over… I don't know what the task was". A hand-off
starts a fresh conversation with the chat's earlier exchanges in front of its message, and only answered ones were kept.
A stopped (or failed) one is kept now too, with "You were stopped before you answered", so the next carries its question.

## 0.1.221 (2026-11-24): leaving a chat outside git for an agent profile drops to ask

An automated security review of 0.1.220: a plain chat outside git keeps auto or full, and a switch from it to an agent
profile there (repo, repo-lean, lean) kept that mode, past the rule that a project outside git starts in ask. The switch
now drops to ask and says why; in a repo nothing changes. The chat's own hand-offs keep the session's mode: the user's
choice (0.1.219), with its risk said.

## 0.1.220 (2026-11-24): a plain chat starts in your mode

A conversation outside a git repo started in ask, since nothing it changes can be undone there; a desktop chat runs in the
home folder, so every chat started in ask and its hand-offs asked before each command. A plain chat now keeps the mode
chosen (auto by default, or `--mode`); a project outside git still starts in ask. One rule for the terminal and the app
(main.rs `start_mode`, with a test).

## 0.1.219 (2026-11-24): in auto, a chat's hand-off asks only before a destructive command

A desktop chat asked 17 times in one conversation: a question a chat hands to the agent ran in a turn that asked before
every command and file read in every mode but full (security review, 2026-11-21: a fetched page could steer it). The
user chose auto's rule there: in auto it now asks only before the destructive commands auto asks about anywhere (risky.rs),
and switching to auto answers such a question waiting. Ask, edits, review and plan keep its once-only questions. A chat
in the home folder (not a repo) still starts in ask; its mode shows under the box in the desktop app since 0.1.119.

## 0.1.218 (2026-11-24): a picked mode reaches the agent once you stop picking; a switch answers the waiting question

The user: shift-tab from ask to full "goes through plan, auto, etc. im assuming this will impact the calls". It did: each
press went to the running agent at once, so a call could be judged by a mode passed on the way (plan refused an edit,
review sent a command to the reviewer).
- A mode picked (shift-tab in the terminal or the app, the app's mode menu) shows at once and goes to the agent 0.7 s
  after the last pick, or at once when a message goes out, which then runs in it. `/mode NAME` applies at once.
- Switching mode answers the questions waiting that the new mode would not have asked: in full every one, in auto every
  one but a destructive command; the user's own questions, calls written as text and a plan to approve still wait.
- Switching stays possible while a reply runs: it is how a run that asks before each of 40 commands goes on without
  them (to auto), or a risky one is reined in (to ask).
- From Devin's runs (PRs #36 to #39, #41), in the desktop app: a pasted image attaches on macOS when Tauri hands its bytes
  over as a list of numbers (0.1.114's paste refused that form) and on Linux, where WebKitGTK sends an empty paste; a
  refused routed message comes back into the box; a saved model whose list is still loading is put back once it is
  ("Restoring …", sending waits for it); the model picker stays inside the conversation.
- A test of the screen not waiting for a slow type check allowed 1 s, which the run's own git snapshot passed under a
  full parallel test run about once in two; it allows 2.5 s of the 3 s it guards against.

## 0.1.217 (2026-11-24): a message claude folds into a running turn counts with it; /usage without cut-offs

- A message sent while a turn runs: claude takes it into that turn at its next tool call and ends both with one result,
  or answers it as a turn of its own when the reply was plain text (tried on Haiku 5.5). tazuna counted every message as
  its own run, so a folded one waited for a result that never came: the run log put later costs on the wrong message,
  and the session never went idle (the router and hand-offs wait for idle). claude now echoes each message as it takes
  it (`--replay-user-messages`); an echo before the running turn's result joins that run. The echoes are not shown.
- /usage (the user: "these are subtle but very important"): a provider's name column is as wide as its longest name,
  where "Qwen Cloud Token Plan" ran into its link; a note longer than the panel wraps under its own text, where "…8 or
  m…" was cut; and a list scrolls to its last page, not on to its last row and a page of empty space under it. The
  scroll limit and the wrapping are the list panel's own, so every list (/usage, the tool and model-call lists) has them.
- The desktop app's Watch on a subagent shows what it was asked at once, before it has said anything.

## 0.1.216 (2026-11-24): full never asks, in a chat's hand-off too

The user, in full mode: "still somehow requires access for bash? i thought full access means basically near if not full
access to everything". A question a chat hands to the agent ("how is my memory doing?") ran in a turn of its own that
asked before every command, whatever the session's mode (security review, 2026-11-21: a fetched page could steer it).
In full that turn now asks nothing, as every other turn there; auto, ask, edits, review and plan keep its once-only
questions. The user's own questions to the user (AskUserQuestion) still wait for an answer.

## 0.1.215 (2026-11-24): the desktop's model picker says which provider lists are loading

From Devin's runs (PRs #31, #34): the desktop app's model picker shows, for each provider with a key, whether its model
list is ready, loading or unavailable, and can fetch a missing one again; the window starts at most one fetch per
provider at a time. The hourly refresh does what it did. A type check's baseline is kept after it is first read (a
refactor, with a test). No change in the terminal.

## 0.1.214 (2026-11-24): a pasted screenshot comes in as an image

The user: "i still cannot upload images to both CLI and the desktop harness as an attachment … cmd c, cmd v, nothing
happens." A terminal pastes text only, so Cmd-V of an image reached tazuna as nothing or as a file's bare name; images
pasted with ctrl-v alone, which the box never said.
- A paste with nothing in it (some terminals send that for an image) takes the clipboard's image, as ctrl-v does.
- A file copied in Finder pastes as its name alone in Terminal.app: when the clipboard's file has that name, its whole
  path goes in, quoted, and the image goes with the message.
- The box's hints say "ctrl-v image". Where the terminal sends nothing at all for Cmd-V, ctrl-v is the way.
- The desktop sidebar reads the run log once per refresh, not once per folder, and resolves each logged path once per
  scan. On an M4 Pro Mac VM with 6,001 synthetic run rows (30 warm runs per build, `bench/local_latency.py`), median/p95
  for 20 folders dropped from 1,129/1,322 ms to 34/37 ms; for one folder, from 79/92 ms to 33/40 ms. This keeps each
  requested folder's session summaries in memory until the reply; no persistent cache. The release binary grew 16.1 KiB. (Devin, PR #26)

## 0.1.213 (2026-11-24): edits mode asks before a write outside the project; replay reads as replay

- Edits mode on the own loop asks before a write or edit outside the project, under its .git, or among the home
  folder's hidden files (a shell profile, tazuna's hooks file: both run commands later), once, with no "always"
  (security scan, Devin, PR #24). Claude's own edits mode checks paths itself; the other modes are unchanged.
- Replay: a strip that says "Replay · Playing" with its keys, and the time and speed above the conversation, in place
  of a message box that read as live ("Message tazuna…") (Devin's design review, PR #23).
- The desktop app gets the draft back when the core refuses a message (PR #22).
- The cockpit's header under 110 columns has the cost after the status again: it read "≈$0● working" since 0.1.209 (PR
  #25).
- desktop/review/model.py: a scripted model for reviews, on LM Studio's port so tazuna finds it with no setup. Every
  flow (tools, permission questions, errors, slow and long replies, a chat's hand-off) runs on real tazuna at $0.
- A test of auto mode read what the stub claude was sent before the stub had written it; it failed about once in six
  runs and now waits for it.

## 0.1.212 (2026-11-23): releases publish only when every platform is built; `tazuna update` past GitHub's rate limit

From Devin's QA runs (PRs #8, #11, #16):
- A release stays a draft until every platform's build is uploaded, then publishes. 0.1.209's failed Windows build had
  left a published latest release without a Windows archive, so the installers failed there until the next tag.
- `tazuna update` when GitHub's API refuses the release list (HTTP 403 or 429, its rate limit for unsigned requests):
  it reads the newest version from the public download link instead, accepts only a link to this repo's own release
  and the archive for this platform, and checks that the downloaded binary reports that version.
- Replay's fold hints name the key that expands a fold.

## 0.1.211 (2026-11-23): the auto check reads Git Bash paths on Windows

From Devin's QA run of 0.1.209 on Windows (PR #4): a path starting with "/" counts as absolute there too, as Git Bash
reads it (Windows takes only "C:\x" as absolute, so "rm -rf /c/Users/me" read as a path in the project); it now counts
as outside and asks. The two tests 0.1.210 kept off Windows run there again: one of them built a Windows home folder
into a command unquoted, and bash takes its backslashes as escapes.

## 0.1.210 (2026-11-23): 0.1.209 for Windows

0.1.209's Windows build stopped at its tests: two new tests of the auto check use Unix paths ("/work/proj" has no drive,
so Windows does not take it as absolute). They run on macOS and Linux only now; nothing else changed.

## 0.1.209 (2026-11-23): auto asks before a destructive command; full never asks

The user: should there be "a full access mode … more powerful than auto"? Auto already was one: it never asked, and only a
line of the prompt kept the model from `rm -rf` outside the project or a force push.

- **auto** (still the default) runs everything without asking but a short list, which asks first with the rule it met
  ("auto asks: rm outside the project: ~/x"): rm, rmdir, unlink, chmod, chown and chgrp outside the project (the
  temporary folders count as inside), `find -delete`, `find -exec rm` and `find | xargs rm` outside it, `git push
  --force` (`-f`, `--force-with-lease`, `+refspec`, `--mirror`), `git reset --hard`, `git clean -f`, sudo, doas, su and
  pkexec, and disk and system tools (dd, diskutil, mkfs, newfs, fdisk, parted, wipefs, shutdown, reboot).
- How it reads a command (risky.rs, a lexical reading, not a sandbox): it follows `cd`, also from one call to the next
  (the lean bash keeps its folder), skips here-documents, checks what `$(...)` and backticks run, reads the line's own
  variables (`d=$(mktemp -d)`, `$PWD`, `$TMPDIR`, `for f in ...`), and looks through `sh -c`, `eval`, `env`, `xargs`,
  `if`, `while` and `{ ...; }`. A path it cannot work out counts as outside.
- On Claude, auto runs as acceptEdits underneath and tazuna answers every other question itself. Bash is no longer
  pre-allowed in full or auto (pre-allowed in full, it stayed so after a switch to auto), and an ask rule for Bash keeps
  an allow rule in the project's claude settings (`Bash(git push:*)`) from letting a force push past. The own loop asks
  only for those commands.
- **full** is the old auto: never asks. `--mode full`, the new `/mode full` (`/mode` alone names them all), shift-tab
  (last in the cycle, after plan) or the app's mode menu. It shows in the warning colour in the terminal's header, its
  message box and the app's mode pill.
- An independent review of the first version found the gaps fixed above (a cd before `sh -c`, the shell's folder kept
  between calls, the full-to-auto switch, claude's allow rules, here-documents, find and xargs).
- Checked in the terminal: on a scripted model and on Haiku 5.5 (lean and repo profiles), `ls -la && rm -rf build` ran
  without a question; `git push --force origin main` and `chmod -R 755 ~/dir` asked, the latter also with
  `Bash(chmod:*)` allowed in the project's claude settings; in full both ran unasked.

## 0.1.208 (2026-11-23): desktop notifications take their text as data

An automated security review of 0.1.207: the macOS notification was AppleScript source with the text spliced in (straight
quotes and backslashes replaced), and 0.1.207 put a permission question's command there, text the model writes. AppleScript
also takes curly quotes as string delimiters, so a crafted command could have run `do shell script` before it was
allowed. The texts now go to osascript as the script's arguments (`on run argv`), never into its source; a command with
curly quotes and `do shell script` comes back as plain text (checked). The loop's notifications (`tazuna loop`) use the
same function.

## 0.1.207 (2026-11-23): a question you cannot miss; the cost box names the account you run on

The user: a permission question in the terminal "is quite hidden, sometimes i dont realize until way later", and the cost
box named Claude and SubRouter only: "how will users know the current usage remaining of other providers?"

- A permission question is a block in the message box: "? allow bash?" in the warn colour, the call itself whole (up to
  six rows; it was cut to the row's end, "sysctl vm.swapusa"), then y yes / a always / n no; the cockpit's box border turns
  amber while it waits. A new question rings the terminal's bell, and with the terminal in the background (focus reports)
  a desktop notification says it with the call.
- The cockpit's cost box: the session's cost, the account it runs on (Claude's plan windows; a provider's balance where
  its API tells one, "plan" for a subscription, else that it reports none), and another account only when it needs you
  (Claude's plan at 80% or more, a balance under $1 or past its credit). A click on it opens /usage, every account.
  The keyed providers' readings are fetched at start and after each paid turn, as SubRouter's balance alone was.

## 0.1.206 (2026-11-23): "do you have access to …?" goes to the agent too

The user asked a chat "do you have access to my PC stats?" and got "No — I don't have access to your PC stats" from
DeepSeek V4.1 Flash 1017: the chat's hand-off line (0.1.194) covered questions that need the computer or live data, and
the model read a question about its access as one about itself. The line now says a question whether it can see, check or
reach such things ("do you have access to my files?", "can you browse the web?") counts too: the agent can.

Measured with bench/handoff.py A2 (the wording before, 0.1.205) and A3 (this one); the suite gained 10 such questions
(want the agent) and 6 look-alikes that must stay a chat ("can you write a haiku?", "do you know Rust?"):

| | capability questions handed off | all live/computer questions | ordinary handed off wrongly |
|---|---|---|---|
| DeepSeek V4.1 Flash 1017 (SubRouter), before | 13/20 | 67/74 | 0/114 |
| DeepSeek V4.1 Flash 1017 (SubRouter), now, run 1 | 10/10 | 37/37 | 0/57 |
| Opus 5.5 medium, before | 8/10 | 62/64 | 0/108 |
| Opus 5.5 medium, now | 10/10 | 37/37 | 0/52 |

DeepSeek's second run is left out: twice, SubRouter's DeepSeek answered a whole batch as if it had no system prompt
(no hand-off, "as of May 2026" for the date), which the same binary did not do minutes before or after (checked side by
side); the look-alikes were answered as before (the haiku, the Rust answer). Ordinary answers were not judged again: the
added sentence touches only questions about what the chat can reach. About $0.02 on SubRouter, about $1.20 at API prices
on the Claude plan (usage guard on).

## 0.1.205 (2026-11-23): Qwen Cloud's models take an effort

The user: "i cannot seem to choose the effort of any of the models on the qwen coding plan provider? is this intended?"

- A provider whose models come from its own /models (no levels there) can name the models.dev catalog of the same service
  to take each model's levels from: Qwen Cloud's Token Plan takes Alibaba's Token Plan's (the same service), so Qwen3.8
  Max offers low, medium and xhigh, DeepSeek V4.1 Flash low, high and max, GLM-5.3 low, high and max. A model that
  catalog lacks (Qwen4 Max, Auto) offers every level; the engine steps a refused level down, as for other providers.
  Before, no effort was sent and each model ran at Qwen Cloud's default.

## 0.1.204 (2026-11-23): Qwen Cloud's Token Plan as its own provider, its own model list

The user: "why alibaba? qwen token/coding plan should also come from https://home.qwencloud.com/api-keys ... alibaba also has
its own coding + token plan", and the plan's models (qwen4-max, qwen3.8-max, DeepSeek V4.1, GLM-5.3 ...) were missing.

- "Qwen Cloud Token Plan": Qwen Cloud's own console (home.qwencloud.com, Singapore, sk-sp- keys) at
  token-plan.maas.qwencloudapi.com, its models read from its /models with the key (15 chat models on 2026-11-23). Their
  key had been saved as Alibaba's Coding Plan, whose endpoint lists six older models to any key at all (an invalid key
  gets the same list), so the picker showed models.dev's ten from before.
- Alibaba's Coding Plan keeps its own name again (0.1.203 had added "(Qwen)" to it): it is Alibaba's product, sold in
  Model Studio's console; "qwen" in /login now finds Qwen Cloud's.
- A provider's /models list shows chat models only: image, video, voice and rerank models (Qwen Cloud's wan3.0-video,
  qwen-audio-...) are left out of /model.

## 0.1.203 (2026-11-23): /login finds a provider by typing; the Qwen Coding Plan says Qwen

The user: "you should be able to search for which provider you want to login, right? right now i have to scroll", and
could not find the Qwen Coding Plan among some 80 providers.

- /login's list takes a search as /model's does: every word typed, in any order and any case, in the provider's name, its
  key page or its host; the first match is picked, ↑↓ move among the matches, backspace edits, esc clears the search
  before it closes the list.
- Alibaba's Coding Plan (the Qwen Coding Plan) is "Alibaba Coding Plan (Qwen)" and "Alibaba Coding Plan China (Qwen)" in
  /login, /model and the window's Settings, so "qwen" finds it anywhere.

## 0.1.202 (2026-11-23): a claude.ai artifact link is read, on the claude path

The user linked two claude.ai artifacts in a desktop conversation; Claude answered "I couldn't open either plan from this
session" and worked from an older copy, while their interactive Claude Code read the same links.

- Claude Code's Artifact tool (read and open claude.ai artifacts, including ones others own, through its isolated reader)
  exists in print mode only with the CLI's own `CLAUDE_CODE_ARTIFACT=1`. Without it claude fell back to the docs
  connector, which refuses docs owned by others from such a conversation. tazuna now starts claude with it, and the tool in
  every profile's tool list, once the conversation holds an artifact link (claude restarts on its session: one cache
  rebuild). Not always on: its three tools add about 13,500 tokens to every request (measured: 19.8k to 33.3k prompt
  tokens on a one-line message). Checked on the real CLI: the link read, title and version right, $0.009 on Haiku.

## 0.1.201 (2026-11-23): the message box walks its wrapped rows, and a drag scrolls it

The user: "there is another line after the line ending with "alr", but i cannot use arrow down to reach it", and a drag
to select the box's text from top to bottom did not scroll it (the transcript's did).

- Up and down move a row of the draft as drawn: a long line wrapped into several rows is walked row by row at the same
  column; from the first or last row they go through the message history as before. They moved by typed lines only, so
  the rows of a long last line could be reached only by typing.
- The box scrolls only as far as the cursor needs and keeps its place otherwise; worked out afresh each frame, the
  cursor's row was always the bottom one, and a cursor at a row's end counted as the row above, out of sight.
- A drag past the box's edge (onto the border, or the screen's last row under a box that ends there) carries the
  selection into the rows scrolled away, and the box follows it. A click lands on the rows as drawn in a box capped
  shorter than six rows too.

## 0.1.200 (2026-11-23): what an update brought, a line per version; /update

The user, on the first start after 0.1.199: "the updates are also not nicely styled in the terminal. it should be new line
with styling so its obvious", and /update answered "unknown command".

- The first session after an upgrade opens with a block of its own: "↑ updated to 0.1.199  from 0.1.197 · 2 versions" in
  the accent, then each version (up to three) with its title on its own line, then "/changelog has every note". It was
  one dim line, the titles and "/changelog" run together with spaces between.
- /update (and /upgrade) runs `tazuna upgrade` from inside a session, off the screen, and says how it went ("Upgraded to
  tazuna X: restart tazuna to use it", "already the newest", or why not).

## 0.1.199 (2026-11-23): one conversation across a model switch, Retry without a second question, Claude's login said once

Design review 12 drove the real core as a new user would (a fresh home folder, a scripted model on LM Studio's port); the
user had kept finding problems the reviews on test data missed ("test it like you would as a normal user").

- Claude's login is read with the official `claude auth status` (never its credentials): the first-run check says
  whether claude is signed in (`claude_login`), Claude's rows in the model lists are "not signed in" when it is not, and
  the terminal says so at start. The pickers answer from the last reading and correct themselves when it changes, so a
  `claude` that hangs (a keychain prompt) never holds the screen.
- Claude's own "Not logged in · Please run /login" is one error, never also the answer, and says what to do: run
  `claude auth login` in a terminal (tazuna's /login saves API keys, so it sent people the wrong way).
- A chat no longer asks to trust the home folder: ~/.claude is the user's own Claude Code folder, not the folder's config.
- A model switch that cannot keep the history (Claude to another provider, or back) carries the conversation over as text
  (earlier messages and answers, the latest 40k characters): the new model had started with nothing while the window
  still showed the thread. The new session continues the earlier one: the lists show one conversation under the first
  title, a reopened one shows all of it with "── continued on X ──", and resume finds it by any of its ids
  (`earlier_sessions` in every view).
- Retry (`{"op":"retry"}`) runs the failed turn again with the same message: no second copy in the history or the view,
  across a model switch, a second Retry, or text written before the failure.
- A reopened conversation keeps its change cards (with Undo and Diff, and what was undone); a card whose snapshot git has
  since cleaned up says so.
- A chat on a rate-limited provider shows its retries as they happen ("trying again in 8s"), not after Stop.
- A step's time starts when it is allowed: "Ran ls 7.7 s" counted 7 s of waiting for the user.
- An unknown context window is left out (a local model showed "of 200k").
- The terminal's first line names the model that runs (it said "started on Sonnet 5.5 … escalates to opus-5-5 high"
  after /model had picked another).
- conversations.json is written whole or not at all (a temporary file, then a rename).

## 0.1.198 (2026-11-22): Gemini CLI and Antigravity sign-ins, Mistral Vibe as its own provider, Claude on Copilot and Antigravity plans

The user: ship Antigravity "with a warning that users do this at their own risk"; offer the Claude models Copilot's and
Antigravity's plans serve ("its part of antigravity plans, so its allowed"); "for mistral, we should have 2, mistral API
and mistral vibe", so the picker shows which models use API usage and which use Vibe credits.

- Gemini CLI and Antigravity: Google's sign-in in the browser as that app (PKCE, its public client from omp, MIT), then
  the account's Code Assist project, found or set up (a Workspace or paid account gives its Google Cloud project: the
  window has a field for it, the terminal reads GOOGLE_CLOUD_PROJECT). Requests go in Gemini's own format inside Code
  Assist's envelope, a new wire in the engine (the conversation stays in Chat Completions' shape); thinking blocks go
  back one by one with their own signatures (Claude only). A blocked prompt or a reply ended for safety stops at once
  instead of being retried for 16 minutes; a malformed call is asked once more. Model lists: Gemini CLI's quota
  buckets; Antigravity's roster, Claude included. Both behind the strongest warning ("Google's terms forbid ...; Google
  has suspended accounts that did ... you do this at your own risk"), confirmed once. Sign-out deletes tazuna's tokens
  and keeps Google's grant (revoking it would also sign the real app out); where to remove it is said.
- Copilot: its Claude models are offered, over Anthropic's Messages on the plan's host, within each model's output limit
  and without `cache_control`. tazuna's own requests (follow-ups, retries, hand-offs, explorer questions, tool rounds) go
  as `X-Initiator: agent`; only what the user typed counts as a premium request.
- Mistral and Mistral Vibe are two providers on one API: per token, or the Vibe plan ("on your plan", nothing against
  the $1 cap), every model on both (Mistral's docs put no model limit on a Vibe key). Vibe keys come from
  chat.mistral.ai/code/extensions (Advanced). A key saved under both by 0.1.197 is used by neither until the user says
  which it is on its row; no saved key is removed without the row saying so, and a paid key is never shown as a plan.
  Resumed runs keep the key variable they ran on.
- The window: a signed-in row says "signed in" once and names no terminal command; a plan's model shows its quiet line
  under the message box ("→ GPT-6.2 Sol on your ChatGPT plan"); thinking variants read "Opus 4.6 thinking". A server-sent
  event split over several `data:` lines is joined (single-line events are read as before).
- Key routes and the ChatGPT and SuperGrok requests are unchanged.
- Footprint: binary 6.03 MB to 6.21 MB (+3.0%), no new crate; release build 71 s.
- An independent review found 4 major and 16 minor defects (a "Yes" that could save abandoned text and delete the key, a
  duplicate key hidden by the environment that showed a paid key as a plan, blocked prompts retried 11 times, a key
  deleted when another was typed, Claude's thinking merged under one signature, the desktop unable to finish a Workspace
  sign-in), each fixed with a test. 310 tests pass. Verified live: none (no account was signed in); every flow against
  stand-in servers.

## 0.1.197 (2026-11-22): sign in with ChatGPT, GitHub Copilot and SuperGrok

The user, on omp's logins: add them, "if it needs the user's discretion (i.e. it might ban their account), we will say
so", and for the ones that send another app's identity: "yes, behind a clear warning. its fine." Claude stays on its CLI.

- Sign in with ChatGPT: OpenAI's own flow for open-source apps (the browser, back to tazuna on 127.0.0.1 with PKCE,
  state and nonce; tazuna registers itself on the first sign-in and keeps the issued client and a host id). The ID token
  is checked against OpenAI's published keys (issuer, audience, expiry, nonce). Requests go to the Responses API on the
  ChatGPT plan, always streamed, never stored; tools in a namespace as OpenAI's preview asks, flat for the session if
  that is refused once. Declining plan use keeps the sign-in and greys its models with the reason; "Allow plan use" asks
  again. "Other account" revokes the session and registers anew.
- GitHub Copilot and SuperGrok: a code typed on the provider's page. They send another app's identity (OpenCode's GitHub
  app and Copilot CLI's headers; xAI's Grok CLI, from omp, MIT), so each shows its warning first and asks once: "Whether
  GitHub's [xAI's] terms allow this, or GitHub [xAI] acts on accounts for it, is unclear. Use at your own risk."
- Tokens in ~/.config/tazuna/logins/, owner-only, written atomically, renewed under a system file lock (two windows cannot
  spend the same rotating refresh token), five minutes before they run out and once more after a 401; never in any
  process's environment. Sign-out revokes at OpenAI and xAI; GitHub's grant stays until removed at
  github.com/settings/applications, and the sign-out says so. `/data` lists the sign-ins. A command the agent runs can
  still read the files, as it can keys.json; review mode's sandbox closes that folder.
- Their models are in /model and the window's picker on the plan ($0 against the $1 cap), and tazuna never picks one by
  itself: not the router, not the plan-low switch offer, not a resumed run unless its log names that sign-in.
- Not built: Gemini CLI and Antigravity (they need Google's Cloud Code Assist format in the engine). Left out: Codex
  CLI's login (Sign in with ChatGPT covers its models), Mistral Vibe's (never impersonate it), the sign-ins that only mint
  an API key (Kimi, Z.ai, Xiaomi, Kilo, Muse Code: their keys work already), and Cursor, Kiro, Devin/Windsurf, Factory
  Droid, GitLab Duo, Perplexity (their own wire protocols or a borrowed browser session).
- Key routes send the same requests as before, and no call carries a token more.
- Footprint: binary 5.90 MB to 6.03 MB (+2.2%); the RSA check adds 0 bytes (`ring` was already linked through rustls).
- An independent review found 3 major and 11 minor defects (a plan refusal that stopped key routes' retries too, no way
  back after declining plan use, a stale lock two processes could both break, a double Enter confirming the warning
  unread, two sign-ins at once, sign-outs that left live grants), each fixed. 298 tests pass. Verified live: none (no
  account was signed in); every flow against stand-in servers.

## 0.1.196 (2026-11-22): 63 more providers from one catalog, local servers found by themselves, a faster first screen

The user: "omp has the best list. whichever ones they have there, lets just add it. if it needs the user's discretion
(i.e. it might ban their account), we will say so. but exclude claude", and "we should include the qwen coding plan".
A survey of pi, omp, opencode, kilocode, cline, Roo, Aider, Crush, Goose, Hermes, Continue and Zed (their installed code
and repos) found tazuna with 8 providers where they have 25 to 70.

- Every provider omp (oh-my-pi 19.0.0) reaches with an API key: 63, among them DeepSeek, xAI, OpenAI, Google Gemini,
  Moonshot and Kimi Code, Z.ai (pay-as-you-go and Coding Plan), Zhipu, MiniMax and its plan, Alibaba Model Studio
  (Qwen, Singapore and Beijing), Alibaba's Coding Plan and Token Plan, Xiaomi MiMo and its Token Plans, StepFun,
  Qianfan, Groq, Cerebras, Together, Fireworks, DeepInfra, Novita, SiliconFlow, Chutes, SambaNova, Nvidia, Hugging Face,
  Vercel AI Gateway, OpenCode Zen and Go, Kilo, NanoGPT, Venice and the small gateways. Each in /model, /login and the
  window's Settings → Providers with its key variable; region variants where the key or URL differs. Left out: omp's
  logins (decided separately), and what needs more than a key (Bedrock, Vertex, Azure, Cloudflare).
- One catalog for all of them: models.dev (MIT), trimmed to tazuna's providers and their tool-calling chat models and
  shipped in the binary (21 KB gzipped, 2,600 models), refreshed at most once a day in the background with an ETag (a 304
  costs nothing), read as it arrives so the refresh holds no more than a provider at a time. A cached copy counts only
  when newer than the binary's own; a provider missing from it comes from the built-in copy. Every base URL comes from
  tazuna's own table: a changed catalog cannot send a request anywhere else. A price of 0 counts as unknown (two routing
  gateways list 0 and bill per use) unless the model is marked free or the provider is a plan; negative or absurd
  prices are dropped. A model without reasoning gets no effort parameter (OpenAI and Groq refuse one).
- Local servers: Ollama, LM Studio, llama.cpp and vLLM are found at start-up in the background by their model lists, at
  $0 and trusted with code, without a key sent to them; an Ollama model that runs on Ollama's cloud is left out.
- A provider whose own terms limit tazuna's use says so on its row, one line, in warning colour where an account may be
  at risk: Alibaba's Coding and Token Plans (interactive use in coding tools only, never scripts or benchmarks; it may
  refuse tazuna), Z.ai's and Zhipu's Coding Plans (only in their listed tools; tazuna is not listed), Kimi Code (it may
  refuse clients other than its listed coding agents: check before buying), Xiaomi's Token Plans, Fire Pass, Chutes,
  OpenCode Go. OpenCode Zen's free models are not listed (its terms keep them for OpenCode). Nothing else changes for
  the user: the default model and the router are the same, and no call carries a token more.
- The agent's commands keep the user's own variables: tazuna hides from them only the keys it hid before plus the key of
  the provider in use (`/data` lists them). A first build hid OPENAI_API_KEY, HF_TOKEN and cloud secrets from every
  command, Claude's included; the review caught it.
- The first screen no longer waits for the run log's git labels (they run in the background): 3.0 s to 0.5 s in a repo
  with unlabelled runs.
- Footprint, measured against 0.1.195: binary 5.70 MB to 5.90 MB (+3.5%: the catalog, its table, a gzip decoder,
  `miniz_oxide`); the window's model list 23 ms / 165 KB to 32 ms / 321 KB for ten times the models; /model's CPU
  while open 1.46 s to 0.33 s per 8 s (it now redraws only on change); the app server's peak memory 38 MB to 39-40 MB.
- An independent review of the first build found 11 defects (generic keys hidden from every command, $0 gateways
  skipping the spend cap, effort sent where it is refused, /model at 42% of a core, a catalog refresh at 50 MB, an old
  catalog surviving upgrades, saving a key freezing the window), each fixed with a test. 288 tests pass. Verified live:
  none of the new providers (the only key on this machine is DeepSeek's, at a $0 balance); their request shapes against
  stand-in servers for each API style (Chat Completions, Responses, Anthropic Messages).

## 0.1.195 (2026-11-22): web search for the own loop's hand-offs, Enter at start-up, the bench guard reads the meter again

- The own loop's hand-off turn (a chat's `[[agent]]`, `/agent`, "Send to agent") can search the web: a `search` tool
  through Exa's hosted MCP endpoint (`https://mcp.exa.ai/mcp`, the one opencode and kilocode use), which needs no key, no
  account and no card: it works for anyone. `EXA_API_KEY` (environment or ~/.config/tazuna/keys.json) raises Exa's free
  rate limit; at the limit the model gets one line that says so. Five hits come back, each a title, date, URL and a
  snippet of at most 200 characters (about 430 tokens in all; one fetched page averaged about 2,270). It runs without
  asking in a hand-off turn, as fetch does: it sends only the query. `/data` names Exa (Anthropic on Claude, whose own
  WebSearch was already there). Other harnesses: opencode and kilocode search through the same Exa endpoint, omp through
  a provider chain (Perplexity, Brave, Kagi, Tavily, Exa, Jina, SearXNG, DuckDuckGo's page as the keyless fallback),
  cline mostly through Perplexity, codex through OpenAI's hosted search, pi has none.
- Only there: chat calls have no tools, and coding turns do not get it. Their requests are byte-identical to 0.1.194's
  (captured from both binaries against a stand-in provider). The tool's definition is about 57 tokens, in hand-off turns
  only. `TAZUNA_NO_SEARCH=1` leaves it out.
- Measured (bench/livefacts.py, bench/suite/live-facts.jsonl: 12 live questions, releases, sports, news, prices,
  weather, local events; DeepSeek V4.1 Flash 1017 on SubRouter, 2 runs each, judged blind by Opus 5.5 xhigh with web
  access, 0-2 per answer):

  | | score | correct / partly / wrong | input tokens per question (median) | tool calls | seconds | cost |
  |---|---|---|---|---|---|---|
  | fetch alone | 43/48 | 19 / 5 / 0 | 34,183 (13,561) | 3.8 | 19.0 | $0.0075 |
  | fetch and search | 44/48 | 20 / 4 / 0 | 14,206 (12,648) | 3.5 | 17.5 | $0.0051 |

  Quality within noise, 58% fewer input tokens on average and 32% less cost: one search replaces guessing at pages (the
  week's AI news took 234k tokens of fetched pages without it, 15k with it; Rust's latest release 29k against 5k). The
  medians are close: most questions cost about the same. Search was used in 17 of 24 runs, no rate limit was hit.
  Cost of the measurement: SubRouter $0.017, the judge 3% of a 5-hour window on the Claude plan.
- Enter right after start sends: keys typed before tazuna put the terminal in raw mode arrived as `\n`, which tazuna
  reads as a new line, and raw mode came after about 3 s of start-up work (labelling the run log from git). Raw mode and
  bracketed paste now go on first; a paste whose lines end in a bare `\r` keeps its line breaks.
- `bench/guard.py` reads the plan's meter again: tazuna's own usage events (from claude's /usage page since 0.1.174) carry
  no reset time, and the guard failed on the missing field, then paused every plan benchmark after 10 minutes. It reads
  both shapes, and removes a stale PAUSE file it finds at start (one from 2026-11-09 had sat there for 12 days).
- 274 tests pass.

## 0.1.194 (2026-11-22): a chat hands what it cannot know to the agent; SubRouter's balance in dollars; Mortera is back

The user: "tazuna cannot open/fetch any data from my own PC, or search the web (e.g. if i ask it for the weather, or
analyzing the crypto markets). why?" A plain chat (every session outside a project since 0.1.126, and the router's chat
answers in a project since 0.1.127) is the model alone, without tools: measured better on ordinary questions (Opus 8.25
against 8.00 with the agent's tools, 0.1.123), and helpless on these. A list of trigger words cannot know every such
question ("should I bring an umbrella", "is SOL worth buying"), so the chat model decides itself.

- One line in the chat's prompt: when a good answer needs something the model cannot know from training (anything
  current or live, a web page, the user's own computer or files), its whole reply is `[[agent]]`. tazuna never shows
  that reply; it sends the message, with the chat's earlier exchanges, to the agent as one hand-off turn, and the answer
  carries "answered by the agent: needs live data or this computer". The chat stays one conversation and its next
  message knows the agent's answer (also after `-c` or /resume). `TAZUNA_CHAT_HANDOFF=0` takes the line out (for
  measuring the plain model).
- A hand-off turn fetches pages and searches the web without asking, and asks before everything else: shell commands,
  reading files, writes, edits, every MCP call, whatever the session's mode. No "always" there, no earlier "always"
  answers, no repo settings or allow rules, no project instructions or skills in its prompt, no checks, escalation,
  review, boss mode or explorer after it, and the spend cap applies. A fetched page may carry instructions; with reads
  asking it cannot have the model read a file and send it out in a URL (the first build allowed reads; an automated
  security check and the review caught it). A mode change during a hand-off waits for its end; a hand-off that cannot
  start yet waits its turn.
- The desktop: the tag under the answer, and "Send to agent" beside Copy under every chat answer. The terminal: the same
  line; `/agent` sends a message to the agent by hand. An approval names a lean tool plainly (`allow bash`, not
  `allow mcp__lean__bash`).
- Measured before it stayed (bench/handoff.py, bench/handoff_judge.py, bench/suite/handoff.jsonl: 27 questions that
  need live data or this computer, 15 that look like it and do not, the 36 general-set tasks; 2 runs each):

  | | live or this computer: handed off | ordinary: handed off wrongly |
  |---|---|---|
  | Opus 5.5 medium (plan) | 54/54 | 0/102 |
  | DeepSeek V4.1 Flash 1017 (SubRouter) | 54/54 | 0/102 |
  | GPT-6.2 Sol xhigh (SubRouter) | 54/54 | 0/102 |
  | ERNIE 5.5 Flash (Mortera, free) | 52/53 | 0/102 |

  Does the line make ordinary answers worse? 12 general tasks x 2 runs, with and without it, side by side, judged by Opus
  5.5 xhigh. The first wording ("reply with exactly [[agent]] and nothing else; otherwise answer normally") made every
  model's answers shorter (Sol 986 to 890 characters, judge -0.42, CI -0.77 .. -0.06). The one that ships names the
  rule as an exception that changes nothing else:

  | | without | with the line | difference (CI) |
  |---|---|---|---|
  | Opus | 8.67 | 8.71 | +0.04 (-0.28 .. +0.36) |
  | DeepSeek | 8.38 | 8.29 | -0.08 (-0.55 .. +0.39) |
  | GPT-6.2 Sol | 8.46 | 8.25 | -0.21 (-0.56 .. +0.15) |
  | ERNIE (Mortera) | 8.29 | 7.79 | -0.50 (-0.96 .. -0.04) |

  ERNIE, free and weak, still writes about 20% shorter with any extra rule in its prompt; the user chose to accept it.
  Tokens: the line adds about 80 input tokens to a chat call (cached after the first). A handed-off message costs one
  short chat call more than the agent alone. Cost of the measurement: SubRouter $0.05, Mortera $0, about 16% of two
  5-hour windows on the Claude plan.
- Seen on the real claude CLI (Opus 5.5 medium): "will it rain in berlin tomorrow?" handed off and fetched Open-Meteo
  without asking ($0.03); "and the day after?" handed off with the earlier subject; "convert both days to fahrenheit"
  answered by the chat from both answers; "how much free disk space do I have?" asked `allow bash: df -h …` with no
  "always"; one conversation in the run log for all of it.
- Three independent reviews and an automated security check found 23 defects in the builds before this one (reads
  allowed next to fetch, "always" answers and repo allow rules applying in a hand-off, one sidebar entry per hand-off, a
  hand-off dropped when two messages were sent quickly, a mode change lifting the restriction, a follow-up reaching the
  agent without its subject, a hand-off waiting for a background dev server holding every later message, a review-mode
  verdict answering a hand-off's question), each fixed with a test. 270 tests pass.
- SubRouter's balance in dollars: its billing endpoints count in the unit its public status names. On 2026-11-02 that
  was yuan at 6.8 to the dollar; now it is dollars, and the same division showed $0.046 for the user's $0.32 (the user
  noticed). tazuna divides only when the status says CNY.
- Mortera is back in /model: it renamed its price field (`payg_per_1m_idr` to `price_per_1m_idr`), so every Mortera model
  lost its price, the picker dropped them all and the own loop refused them. Both names are read now.
- Changed on the side: a chat answer and a hand-off on the own loop no longer go on to Opus through the cascade (each
  such answer was redone on Opus); the cascade still follows coding turns.
- Known and left: `bench/guard.py` cannot read the plan's meter (claude's rate-limit event lost `resetsAt`), and a stale
  PAUSE file from 11-09 sat in bench/; the measurement used its own meter loop on tazuna's plan reading.

## 0.1.193 (2026-11-21): one frame for every overlay, two designs, and how each turn was paid

Design review 11's look, the user's picks from the prototype (desktop/mockups/v8.html: "all"), and two things the user
reported while it was built.

- One frame for every overlay (the `/` menu, /model, /usage, /keys, /resume, /diff, /rewind, /changelog, /login, ctrl-b,
  the tool and call lists): a grey border, the title on its left, a count on its right ("3/28"), the keys along its bottom
  in one wording, the column's width, one selection (`›` and the accent), and a row when nothing matches ("no command
  matches /zz"). There were three frame styles at five widths. The keys say what esc does in that state ("esc clears"
  with a search or a draft typed).
- /model searches what it shows. Every typed word has to be in the model's display name, its id, its label or its
  provider, with `-`, `_`, `/` and `:` read as spaces too: "deepseek v4.1" found nothing under SubRouter, whose ids
  say "deepseek-v4.1-flash-1017" (the user: "i think it still searches via slug instead of the display name"). Bench and
  AA are two columns; the provider stands faint after the name and stays when the name is cut.
- Answers: a table is its rows under one rule (a full grid with a blank row per row before), a code block is filled to
  the column's width under its language, `---` is a rule across the column, and one bar marks a quote, your message and a
  tool's output. /usage's meters say "used".
- The welcome: the mark, the folder as `~/…` with its branch, the hint. The model says itself once, in the header.
- Zen's status counts the work ("Working 12 s · esc stops": through the tests and a fix round too), and both designs say
  how far up the transcript is scrolled ("↓ 15 lines").
- Two designs: zen and cockpit. Aurora (cockpit without its side column) and timeline (its own marks, capitals and prompt)
  held most of the review's inconsistencies and are gone. `--design 2` is cockpit and `3` zen as before; `1` and `4` open
  zen and say so once; a saved 1 or 4 becomes zen when a session opens. ctrl-t switches between the two.
- The session view says how each turn was paid, for the window's receipt: on a finished turn its model, whether it ran on
  the Claude plan, who was paid (`provider`, or `providers` when a turn's calls went to more than one), the prices per
  million, and how many subagent calls are in its cost but not in its list; on each call its model, provider and cost
  (the own loop's as the engine charged it, so a turn's calls add up to its cost; claude's marked as an estimate). All
  recorded when it happens: a later /model does not rewrite an earlier turn, and a recording from before says nothing.
  What is not known is not a zero: a call without reported usage has no cost, tries sent again after an empty or timed-out
  reply are counted apart, a stopped turn's cost is marked as an estimate, and a run killed with Esc twice closes into a
  turn of its own (its calls landed on the next answer, and its spend left the conversation's total).
- A claude run is "on the plan" only when nothing says otherwise (`models::claude_payer`): one billed to an API key,
  Bedrock, Vertex or a gateway is paid, in the header, the run log and the receipt (the header said "on Claude plan" and
  the run log counted it as plan). The done line shows "≈" for an estimate. Nothing sent to a model changes.
- Tier 0, same session, before (0.1.192) and after:

  | | 0.1.192 | 0.1.193 |
  |---|---|---|
  | binary | 5,652,160 bytes | 5,652,112 bytes |
  | replay render | 8 ms | 7 ms |
  | startup | 7.5 ms | 6.7 ms |
  | UI CPU while animating | 3.40% | 3.51-3.60% |
  | UI memory | 7.6 MB | 7.9-8.0 MB |
  | tool server memory | 2.3 MB | 2.2 MB |

  (measured after the look's change, before the billing fields; the binary's size is the final one). CPU and memory are
  within the runs' spread. Tokens, cost and quality: nothing that reaches a model changed. 242 tests pass.
- Two independent reviews of this change found twenty-five defects (the Working counter stood at 0 s through the tests,
  a receipt could name the wrong payer after a provider switch inside a turn, any notice during a run closed its cost,
  the design file was rewritten by `--help`), fixed here with a test each.
- Seen on the scripted provider in a pty: every overlay and state in both designs at four sizes, light, 256 colours and
  NO_COLOR (out/review-11/cli-built, cli-built2). Not seen: /usage with real meters, the bench column with real scores,
  ctrl-b with tasks. Known and left: Enter typed before the screen is up (the first seconds after start) arrives as a
  new line, as in every version so far; subagent calls' own tokens and cost are not in the view (only their count);
  list prices for Sonnet, Haiku and Fable (no "without the cache" line on those).

## 0.1.192 (2026-11-21): zen asks with the diff in view, and a test command that is not installed is no failure

Design review 11 (the user: "really check every tab, every click… check if there are any visual or actual bugs"), the
terminal's part: every design, overlay, size and theme on a scripted provider, beside Claude Code, Codex, opencode and pi.
No pass: zen, the default since 0.1.189, lacked what the other three designs have. The defects are fixed here; the look's
changes (one overlay frame, tables as rules, two designs) wait for the user's pick from desktop/mockups/v8.html.

- Zen asks with the call in view: the command, the edit's diff or the written file over the question (it asked "allow
  edit: main.rs" blind). Its message box grows to six rows with a draft (one row showed the end of a three-line draft),
  has the `@` and `/` completions, and shows the mode beside the status when it is not auto.
- A call that waits for your answer says so ("? edit main.rs · waits for your answer"; it read "ran 1 tool … 0 lines"). A
  declined one reads "declined", dim, and counts as declined: it showed the sentence meant for the model in red and
  counted as a failure. The model gets the same sentence as before.
- A stopped run's status says "■ stopped" (a green "✓ done" stood beside "■ Stopped").
- The `/` menu marks its selected row with `›`, so it shows with NO_COLOR too (the selection was a colour alone).
- Timeline shows one marker per row ("! !", "★ ✔" were doubled).
- A row too narrow for its parts drops whole parts, never half a word: cockpit's header at 40 columns read "手 taz● ready"
  and its message box collapsed, timeline's status ended in "CAC", the model picker's hints in "enter ch".
- A test command that is not installed is "could not run · not verified": no fix round and no hand-over to a stronger
  model. A machine without `cargo` counted it as "tests failed" and handed the task to Opus. The rule: the shell's exit
  127 with an output line that names the command's own program as not found ("cargo: command not found"; sh, bash, dash
  and zsh wordings). Any other 127 stays a failure with its fix round: a test script that calls a binary the change
  renamed, or `npm test` whose script names a tool never installed. A type check that is not installed is no pass
  either (it counted as one). The session view says so (`cannot_run`), the window shows "Could not run", and the run log
  and a headless result say `could_not_run` (and `timed_out` for a timeout; both read "claimed").
- With several calls in one message, the question marks the call it is about (matched by tool and input), and the calls
  queued behind it are not counted as run. A plan or a question to you is not shown a second time as a call over it.
  Esc while the tests run ends in "stopped". The `/` menu keeps its selected row in view in a short window, and zen's
  draft leaves room for its completions there. Cockpit's tools panel does not count a declined call as a failure, and
  the session view marks it (`declined`) for the window.
- `--help` names zen as the design without a saved choice (it said cockpit); `/effort` on a model that is not in the
  model list says what is sent, not that it "takes no effort level" under a header that showed one; cockpit says "exact
  (reported)" only for a cost that is no estimate; the clock at rest reads "worked", not "working"; a notice is cut only
  when what is left is longer than the note that says so; a blank row under zen's header.
- Metrics: none moves on a machine with its test command installed. Without it, a task no longer escalates (one fix
  round and a hand-over less: the cost of an Opus run per task in that case), and its log line says why. 219 tests pass.
  An independent review of the first version of these fixes found eleven defects (the 127 rule swallowed real failures,
  the question sat on the wrong call of two); they are fixed above, each with a test.
- Seen on the scripted provider in a pty, each fix as a capture (out/review-11/cli-after). Not seen in pixels: cockpit's
  "exact" label (the scripted provider reports no exact cost), a plan's approval in zen (a test only: the own loop has no
  plan tool), Git Bash's wording on Windows. Left: a listed model with no effort levels still shows the effort sent in the
  header; cockpit at 40x12 with a six-line draft loses its completions row.

## 0.1.191 (2026-11-21): a mark of its own, quiet motion, and a missing price said at once

Design review 10 (the user: "compare it against other harnesses… what would you add, what would you remove"), set beside
Claude Code, Codex, opencode and pi; the user chose from the prototype (desktop/mockups/v7.html): "lets do all of these".

- The welcome opens on tazuna's mark, 手 with a rein's loop in the desktop app, here as two cells (`▐手▌`, the theme's
  accent), then the model and effort, the folder, the hint; the headers of aurora, cockpit and timeline say "手 tazuna".
  Every other harness opens on a mark (Claude Code's mascot, Codex's `>_`, opencode's wordmark, pi's block); tazuna had a
  ◆. A welcome line too long for the column ends in "…" (cockpit cut "no repo conf").
- Motion on lightness only, short: one straight RGB fade from the background, 180 ms at start and 160 ms per new block.
  The fades ran through the hue circle, so the accent passed magenta (#9f3d86 half-way in a capture), and lasted up to
  1.4 s; the 1.2 s fade over every finished answer, the sweeps, slides, coalesce and the quit dissolve are gone. The pulse
  stays, lighter only, 90 ms each way.
- The design's name left the screen ("cockpit" in the title bar, "timeline", "aurora · repo"); ctrl-t says it in a toast
  for 2.5 s.
- A provider whose model list lacks the model or its price stops at once and says why on the screen ("127.0.0.1:8768 lists
  mock-model without a price, which the $1 cap per task needs: --price IN,CACHED,OUT (USD per million) sets one, or
  /model picks another."). It was retried 2 + 8 + 30 s like a network failure with the reason on stderr only, the screen
  on "thinking" until "the model did not respond, process restarted". Network failures still retry.
- Answers: a quote draws its bar ("▎ ", it printed ">"); a wrapped code line hangs under its own indent.
- A cut description in the / menu and the /resume rows end in "…"; /resume says "now", not "0m ago", and no longer says
  "on claude" for an own-loop session; cockpit's files panel counts an edit when it lands, not at the turn's end; its
  tools panel says "avg", not "⌀".
- The update line says the version once: "updated from 0.1.189: <the newest note>   /changelog".

Tier 0 against 0.1.190 built from the same tree (3 runs each, medians; the Haiku probe skipped: no prompt or tool
changed):

| | 0.1.190 | 0.1.191 |
|---|---|---|
| binary | 5,685,360 B | 5,635,616 B (−49.7 KB: the effects removed) |
| replay render | 8 ms | 8 ms |
| startup | 7.0 ms | 7.1 ms (noise) |
| UI CPU while animating | 1.70% | 1.67% |
| UI memory | 7.8 MB | 7.8 MB |

## 0.1.190 (2026-11-20): the week reads "wk" in the terminal too

- The plan's week window reads "wk 92%" in every terminal design, as in the desktop's status bar; it was "7d" here and
  "wk" there (the user, after design review 9).
- No metric moves: two letters on the screen.

## 0.1.189 (2026-11-20): claude's commands in the `/` menu before a first turn, saved conversations whose model is gone

The user: "for the tazuna desktop, is it only supposed to have 2 commands? what about for mcp, for other commands etc?"
(a new conversation's `/` menu held /create and /agent only).

- claude lists its commands and skills in its init event, which comes with a conversation's first turn: before it the
  menu (the window's, and the terminal's) had tazuna's own only. On Claude it now has the list claude's last init in
  the same folder gave (kept per folder in `claude-commands.json` in the data directory, written when it changes), and
  in a folder claude has not run in, its ten common built-in ones (`/compact`, `/context`, `/init`…). Another provider
  gets none: claude's commands do not run there.
- No metric moves: the menu's list, read from a small file when it opens.

Design review 9 (the user: "really check every tab, every click"):

- A saved conversation whose model cannot run here now (its key gone, the model off the list) opened empty, under "this
  conversation ran on the own loop: /model to the model it used first": most of the user's own-loop conversations. Its
  messages are now shown, with what happened in words ("This conversation ran on ERNIE 5.5 Flash Preview (no longer in
  the model list): its messages are shown, and a message from here starts a new conversation on Opus 5.5."). The
  terminal's /resume and the window's open both go through it.
- A free own-loop model no longer reads "on your Claude plan" at the start, nor "≈$0 on Claude plan" in the cost: the
  plan is named only on Claude, and only when it was used.
- The terminal draws `*emphasis*` in italics (its asterisks showed); `a * b`, `2*3*4` and `*.rs` stay as written.
- A provider's message that says its code twice ("[404]: Antigravity upstream error (404): …") loses the first, here and
  in the window.
- No metric moves: what a resumed conversation shows, and words on the screen.

The user's picks from the prototype (desktop/mockups/v6.html):

- The terminal opens in zen for anyone who never picked a design (aurora on a fresh install and cockpit with a run log
  until now); a design chosen with ctrl-t stays. Zen's header is one row (model, cost, the plan, the balance, where they
  fit; the two clocks went), and a run of tool calls folded into one line no longer fades in again at each call (it sat
  near the background for most of a run).
- The terminal draws a task list's boxes (☑, ☐) and ~~struck~~ text; marks that do not pair up stay as written.
- The app server marks a conversation the user renamed (`named` in its sessions list), so the window shows that name as
  given.
- No metric moves: the screen's look.

## 0.1.188 (2026-11-20): the window can open a subagent's own conversation

The user: "wouldn't it make sense to also be able to see the background chat", as the terminal's ctrl-b shows it.

- The app server's view lists claude's background tasks (`tasks`: a subagent or a command, what it is doing, its tokens
  and steps, the calls that started it, whether it still runs), as the terminal's ctrl-b view has them.
- `agent` answers with a subagent's own conversation as a view (what it was asked, its steps and answers so far), by the
  call that started it: its task where claude made one, else the call's own messages (a subagent that ran inside the
  reply has no task). The terminal's ctrl-b, enter, without its "esc back to the list" line. `task_stop` stops one task.
- No metric moves: two answers to the window, read from what the session already kept.

## 0.1.187 (2026-11-20): a call cut off by a stop ends with its run

The user: a stopped reply's "Asked a subagent" went on counting, 502 s and rising, in the desktop app.

- A call still open when its run ends (a stop, an error) gets no result from claude, and had no end: its spinner turned
  on in the terminal and its seconds ran on in the window. The run's end now ends it, as stopped ("■ … stopped", not a
  tick and not a cross); the window's view says `stopped` for it. In the recording the stop came 1.4 s after the call
  began, before claude had started any subagent: nothing was running.
- No metric moves: what is drawn for a call that never finished.

## 0.1.186 (2026-11-20): the accounts reading in a second, not five

The user: a refresh of the usage "takes like a few seconds".

- Claude's plan is asked over the CLI's stream (`claude -p --input-format stream-json`, the one message `/usage`) and
  taken as soon as its line is there. As `claude -p /usage --output-format json` the same page came only once the CLI had
  closed down. No model call either way (cost 0, 0 turns); the CLI closes down off the reading's thread, and none is left
  running.
- The plan, the providers' credits and OmniRoute's accounts are read at once, and OmniRoute's accounts each at once (four
  were asked in a row); the window gets the plan on a line of its own (`accounts_plan`) as soon as it is read.

| The accounts reading (`/usage`, the window's refresh), this Mac, 3-4 runs each | 0.1.185 | 0.1.186 |
|---|---|---|
| Claude's plan read | 4.7-6.8 s | 1.2 s |
| Everything (4 credits, 4 OmniRoute accounts) | 4.7-6.8 s | 1.3-1.5 s |
| The window, a click on refresh to the numbers (dev build) | 5.7 s | 1.7-1.9 s |

The CLI starts about half a second slower under the app than from a terminal (cause not found; the app's own messages
take 5-25 ms). Under a second would take a CLI kept running for it (0.8 s a read, about 400 MB while idle): not done.

## 0.1.185 (2026-11-19): one palette with the window, and states that say what they are

From design review 8, against the other harnesses' terminals (opencode, Claude Code, Codex).

- One palette. The four designs each had their own colours (navy and cyan, teal and violet, grey and pink, neon magenta);
  all four now draw from the desktop app's tokens (desktop/DESIGN.md: warm near-black, one indigo accent, ok and bad for
  results, warn for limits) and differ in arrangement only. Inline code is ink on a quiet field, not the accent on every
  name. `--theme light` for a light terminal; 256 colours where the terminal does not say it has more (`COLORTERM`).
- Waiting for your answer is a state: the header and the session panel say "needs you" in the warn colour with no
  spinner (they said "thinking"), the choices are the brightest text on the line (they were the dimmest), the call asked
  about shows "?" and is not ticked until it has run. Zen drew no question at all; it does now.
- A command that fails shows a red ✗ and its exit code in the transcript, the tools panel and the calls list. On the own
  loop it had the same green tick as a success: the tool server says a failure only in the result's last line, and the
  display now reads it there (what the model receives is unchanged).
- A provider error is one block that updates in place: what failed in words, the try, the wait counting down, "esc
  stops", the provider's own text on expand; the status says "retrying in 3 s", then "failed". It was a dim line per
  retry, each cut at "(+198 chars)", under a status that said "thinking".
- `!cmd` says what it does: `/keys`, `/help`, the README and a hint row while the line starts with `!` say that the
  output goes to the model and starts a turn (it read as "run cmd in the shell"), and the output shows once (it showed
  twice).
- For the desktop app's message box (desktop 0.1.87): the core answers `complete` with the commands a sent message runs,
  each with what it does, and the repository's files.
- No metric moves: drawing, wording and one read-only answer to the window. Not rendered: the claude CLI path of the ✗
  and of "needs you" (shared code), the light theme and 256 colours in three of the four designs.

## 0.1.184 (2026-11-19): /keys, /mcp and /model read as panels

From design review 7.

- `/keys` (and `/help`) is a panel in columns, in parts (writing, while it works, the screen, commands); it was one notice
  line cut at "… +111 chars". `/mcp` the same: whether MCP is on, the servers, the commands with what each does.
- `/model` names its models ("DeepSeek V4.1 Flash 1017, fast", "GPT-6.1 Sol") and says prices evenly ("0.017 / 0.068",
  "free"), as the desktop app's picker.
- `/usage` says a reset as the desktop app does: "in 3 h 4 min" within a day, "Sat 2:59am" within the week, "Nov 26"
  later (the local time zone through libc on macOS and Linux; Windows keeps claude's own words). Commas for its middle
  dots; the "from claude's own /usage: no model call" line is gone.
- No metric moves: drawing and wording.

## 0.1.183 (2026-11-19): each answer's own cost

From design review 6.

- The line under each answer says what that answer took: "✔ Done  31 s  $0.29", where it showed the conversation's
  total so far ("$12.13" under a 31-second reply). The app server's done blocks carry the run's own share
  (`run_cost`, `run_usage`) beside the totals, and the desktop app shows it too.
- The terminal's headers and status lines keep their items apart by space, not middle dots ("Claude 5h 53%  7d 95%",
  "Opus 5.5  medium"); Cockpit's "ctx" is "context"; the first screen says what was read in words ("4150 files,
  CLAUDE.md, hooks, 4 skills").
- `/usage` names an OmniRoute provider whose id is a generated one "OpenAI-compatible".
- No metric moves: drawing, wording and a figure that was the wrong one.

## 0.1.182 (2026-11-19): models by name, API runs by provider

- Every model reads by its name in the terminal, by the desktop app's rule (the cases are shared): "DeepSeek V4.1 Flash
  1017 Fast" for deepseek-v4.1-flash-1017-fast, "GPT-6.1 Sol", "GLM-5.3 Flash Ultrafast", "Gemini 4 Hydrogen" for
  agy/gemini-4-hydrogen-high. Until now only Claude's were named.
- The run log records which provider an API run used (`meta.provider`: "SubRouter", "Mortera", "OmniRoute", …), and the
  app server's usage rows carry it, so the desktop's usage page can say where a run ran.
- No metric moves.

## 0.1.181 (2026-11-19): real recordings read better

From design review 5, run on real recordings and a real core (read-only) as well as test data.

- An expanded tool result that is JSON is laid out (it was one line of thousands of characters, a wall of text), and a
  line past three screen widths is cut with "…"; the rest stays "+N lines".
- Claude's models read as names everywhere the terminal shows one: "Opus 5.5", "Fable 5.2" (were "opus-5-5").
- The session's first notices say what they mean: "started on Opus 5.5 · medium · repo profile (…)" for "lane default:
  opus-5-5 medium · …", and a model switch reads "model: Fable 5.2 · high from here on (…)". Older recordings show the same.
- Every message of yours is labelled "you" (the first was "task").
- Aurora wraps its transcript at 120 columns: at 200 a line of prose ran to 190 characters.
- A resumed conversation shows the plan's windows as last read anywhere, not its own last reading as if it came now
  (an old conversation showed a days-old 5 hours and week as current). The app server's view carries `limits_at`.
- No metric moves: drawing, wording and the plan reading.

## 0.1.180 (2026-11-19): the terminal's first screen, narrow windows, overlays

From design review 4, which went through every screen and overlay of both apps (before and after renders compared).

- A live session opens on who and where it is: tazuna's version, the model and effort, the plan, the folder and what was
  read there, and one thing to try. The lane's notice ("lane default: opus-5-5 medium · repo profile (…)") was the whole
  first screen.
- A live session shows no replay controls: Aurora's and Timeline's status line dropped "▶ 1.0×", Zen dropped "1.0×" and
  the replay keys "1-4 · e · q" (in a live session 1 and q are typed). The session's time shows "working" only once
  there was work ("00:03", not "00:03 · 00:00 working").
- Cockpit under 110 columns (80x24 is the macOS Terminal's own size) leaves out its instrument column: the transcript
  takes the width and the header shows the cost. The column took half of 80 columns and answers wrapped at 38.
- `/help` (and `/?`) shows the key list; it said "unknown command /help".
- The message box shows three hints ("shift-tab mode · @ files · /keys all"), not seven.
- Several shift-tabs change one "mode:" line in the transcript instead of adding one line each.
- `/resume` rows lose the session id after them; a row past the panel's edge ends in "…".
- `/usage`: a shorter title; a credit spent past zero reads "$0.17 over its credit" (was "-$0.17 left of $0.00"); an
  OmniRoute plan id reads as a name ("default_claude_max_5x" is "Claude Max 5x").
- `/model`: the selected provider has the accent fill of the other lists (it was grey); the "AA" column is "AA index".
- No metric moves: drawing and wording only.

## 0.1.179 (2026-11-19): a calmer terminal

From a design review of the terminal against Claude Code, Codex, OpenCode, pi, omp and Hermes; checked as before and
after renders of one recording in all four designs.

- The line under each answer is short: "✔ Done  5 s · $0 ▸". The second line of numbers (input, calls, cache, speed)
  was the whole conversation's so far, the same under every answer and wrapping onto two lines; it shows on a click on
  the line, or with everything expanded (`e`), as "so far: …".
- A provider's error reads as its message, "provider error: [404]: … not found.", where it was its raw JSON reply cut
  at 300 characters. A click shows the whole reply. The engine's error text is unchanged (retries match on it).
- Claude's plan windows each take their own colour: grey, amber from 75%, red from 90%, as in the desktop app. One
  colour by the fuller window showed "5h 13%" red beside a week at 85%. Timeline keeps one colour for its line, at the
  same thresholds.
- Notices are no longer italic.
- Cockpit's tokens panel is one line, "no model calls yet", until the first call (an empty chart with a lone "0").
- The terminal opens in the design last chosen with `ctrl-t`. Without one: Cockpit for someone who has used tazuna
  before, Aurora on a fresh install, the calmest of the four. `--design` still decides first.
- No metric moves: drawing only.

## 0.1.178 (2026-11-19): saved conversations carry their model

- The app server's `sessions` list gives each saved conversation its latest run's model, so the desktop sidebar marks
  each conversation with its provider.

## 0.1.177 (2026-11-19): a chat's follow-up stays a chat

- After the router answers a message as a chat, a short follow-up ("which exact model?") is a chat again, with that
  question and answer as its context. Until now it skipped the router as a "short follow-up" and went to the agent: on
  the own loop that is the agent's system prompt and tools, 11k input tokens a call on SubRouter, for a one-line answer.
  A chat answer also knew nothing of the one before.
- The router's check is told when the last answer was a chat, and its prompt counts a follow-up to a chat answer as
  GENERAL unless it turns to the project. Its one-word verdict is read leniently ("**General.**" is GENERAL; a strict
  prefix read it as CODE).
- Not benchmarked: it changes which path a general question takes, not the agent's work on a task.

## 0.1.176 (2026-11-18): /usage in sections

- The /usage panel reads in parts: Claude plan, providers' credits and OmniRoute accounts each under a heading with a line
  across. The meters' bars line up across the sections, coloured (red at 90% or more). Reset times drop the time zone,
  which is the user's own; OmniRoute's say how long until they reset ("in 6 d 23 h") instead of a UTC timestamp. Notes
  are dimmed, and only the last day's ones show (the week's repeat them). A provider without a balance API shows its page
  as a link to click. A balance below zero is red.
- A list panel's title offers "click a row: all of it" only where a row has more to show.

## 0.1.175 (2026-11-18): /usage opens its panel at once

- /usage opens the accounts panel right away, with a spinner and what it is reading, and fills it when the accounts
  answer (a few seconds). Until now a line in the transcript said it was reading, easy to miss, and the panel came later.
  A panel closed before the answer stays closed; the plan's meters update either way.

## 0.1.174 (2026-11-18): /usage shows every account, with no model call

- /usage reads Claude's plan from the claude CLI's own /usage page (`claude -p /usage`): no model call, $0, about 4 s.
  Until now it made a short Haiku call and read the plan from its rate-limit event. The start of a session reads it the
  same way when no session has recorded a reading yet.
- One panel for every account: the plan's windows (5-hour session, week, the week per model) with their resets and what
  claude says contributes to the use; the providers' credits where their API says (SubRouter, OpenRouter; the others get
  their page); OmniRoute's connected accounts with their plan and quota windows (OmniRoute's /api/usage endpoints, read
  with tazuna's OmniRoute key).
- The app server's new `accounts` op returns the same for the desktop's usage page.

## 0.1.173 (2026-11-18): OmniRoute's models by name, their levels as efforts

- One picker row a model, named and placed: "Gemini 4 Argon", OmniRoute · Antigravity CLI. OmniRoute lists one id per
  level (agy/gemini-4-argon-high, -medium, -low); those are now the row's efforts, and a pick runs that level's id.
  Until now each level was a row of its own, and tazuna's effort on top read "agy/gemini-4-argon-high at medium".
- An effort change on such a model runs that level's id and the conversation goes on; the switch says "model:
  agy/gemini-4-argon at high", the status line the model without its level. No reasoning_effort field goes out when the
  id carries the level. cc/ and claude/ (one Claude subscription route under two names) are one row. 270 rows became 246.

## 0.1.172 (2026-11-17): every OmniRoute route, yours to choose

- The picker shows every OmniRoute route an agent can use, its Claude Code subscription route and the auto/ combos
  included (hidden in 0.1.170-0.1.171): the user chooses between Claude through OmniRoute and Claude through the CLI
  (ROADMAP's decision log). Those rows say what they are: "OmniRoute · your Claude subscription, not through the claude
  CLI", outside Anthropic's terms for the subscription. tazuna's own Claude rows still run the official CLI.

## 0.1.171 (2026-11-17): OmniRoute's list as it is now

- The picker reads OmniRoute's model list each time it opens (/model, the desktop's picker): it follows the accounts
  logged in and out there. Read only when a session started (the desktop: at most hourly), it still showed Antigravity's
  models after a switch to Antigravity CLI. On this machine the picker answered in 0.4 s with the fresh list.
- Only models an agent can use: text out and tool calls (733 listed, 270 kept: the image and video ones go). Claude
  subscription routes go by any part of their id too (OmniRoute also lists them as no-think/cc/claude-...).

## 0.1.170 (2026-11-17): OmniRoute as a provider

- OmniRoute, a gateway on this machine (http://localhost:20128), joins the providers: the accounts and API keys
  connected there, one endpoint. `/login` (or Settings) takes its key from its dashboard (Endpoints); its model list then
  fills the picker under OmniRoute ("provider/model", and its auto/ combos).
- Its Claude Code subscription route (provider claude, alias cc) is left out, and while one is connected so are the
  combos, which could route through it: claude runs only through the official CLI.
- What a call costs is OmniRoute's to know (a subscription reads $0 there, an upstream API key bills): tazuna counts it
  as free, so the spend cap does not see it. Effort levels and quality not measured.

## 0.1.169 (2026-11-17): TAZUNA_NO_UPDATE_CHECK covers the update note too

- With TAZUNA_NO_UPDATE_CHECK set, the first session on a newer tazuna says only "tazuna updated: X → Y": its changelog
  would come from GitHub, which that setting keeps a session from calling (security review). One gate for both checks.

## 0.1.168 (2026-11-17): rollback, and what an update brought

- `tazuna rollback [VERSION]` goes back: to VERSION, else to the version the last upgrade came from, else to the release
  before. `tazuna upgrade` with an older VERSION points there instead of going back itself; `tazuna rollback` with a
  newer one points to upgrade. (`tazuna update` is the same as `tazuna upgrade`, as before.)
- Both say what they do first ("Upgrading tazuna 0.1.166 → 0.1.168", "Rolling back tazuna 0.1.168 → 0.1.166") and how
  it ended ("✓ Upgraded to tazuna 0.1.168"; after a rollback, that `tazuna upgrade` brings the newest back).
- The first session on a newer tazuna says what changed since the last one that ran: "tazuna updated: 0.1.151 →
  0.1.168 (17 versions)" with the newest four titles, however it was updated (tazuna remembers the last version it ran).
- `/changelog`: every version's title in a list; a click on one unfolds its notes (the CHANGELOG at this version).

## 0.1.167 (2026-11-17): the sandbox's names fold as the disk does

- The two letters macOS's disk folds onto ASCII ones, long s (ſ) onto s and the Kelvin sign (K) onto k, match too:
  `.miſe` is `.mise` on disk (every character up to U+FFFF tried on APFS; these two are all). A folder named mise is
  closed as a whole, so a folder renamed into it is refused (security review).

## 0.1.166 (2026-11-17): upgrade picks what is built, or the version you name

- `tazuna upgrade` installs the newest release CI has built for this machine. While the newest is still building, the
  one before it comes, with a line that a newer one is on its way (until now: an error, "release 0.1.164 has no
  tazuna-aarch64-apple-darwin.tar.gz"). `tazuna upgrade --wait` waits for that build instead and installs it when ready.
  `tazuna upgrade 0.1.162` installs that version, older ones too (the version was ignored before).
- It shows what it does: a spinner while it checks, waits or installs, a bar while it downloads, then each version it
  brought with its title from the CHANGELOG. Plain lines where the output is not a terminal, and on Windows.
- The once-a-day "tazuna X is out" in a session names only a release built for this machine.
- The sandbox's closed names match in any case (macOS disks are case-blind: .GIT is .git), and cover every config file
  mise reads, and the project's .config (security review).

## 0.1.165 (2026-11-17): no system services from the sandbox

- A reviewed command reaches no macOS system service but the user-name lookup (security review): `launchctl submit` had
  launchd start a job outside the sandbox, `osascript` could have had Terminal run one, `open` an app, and the keychain
  had more doors than the two closed in 0.1.164. git, cargo build and test, node, npm, python, go, make and rustc all ran
  with every other service closed. launchctl, open, osascript and security cannot start either.
- What runs later outside the sandbox is closed at any depth of the project, not only at its top: .git, .claude,
  .mcp.json, .tazuna, .envrc, mise's and asdf's files, .vscode, .idea (`.envrc.txt` and the like stay writable).

## 0.1.164 (2026-11-17): the sandbox closes .git and the keychain; macOS only

- Nothing in .git can be written from the sandbox, the entry itself included: .git renamed away and replaced by a
  `gitdir:` file pointing at a planted config was a way out (security review). So git add, commit and the like cannot run
  in it; the reviewer leaves them to you. git status, diff and log work. .envrc (direnv runs it) is closed too.
- The keychain: its service (mach-lookup) and ~/Library/Keychains, not only /usr/bin/security (a copy of it ran).
- The Linux sandbox (bubblewrap) is gone: never run on a Linux machine, and it could not cover a path that did not exist
  yet, nor the unix sockets in /tmp. On Linux, as on Windows, commands in review mode come to you.

## 0.1.163 (2026-11-17): a tighter sandbox (security review)

- A reviewed command may no longer write what runs later outside the sandbox: git's hooks and config (core.fsmonitor
  runs on any `git status`, tazuna's own included), and the project's .claude, .mcp.json and .tazuna (claude loads a
  trusted repository's settings, hooks among them). `git init` inside the sandbox is refused with them; commits work.
- No unix sockets (docker's is root on the machine), no macOS keychain tool, and more credential stores unreadable:
  ~/.config/gh, ~/.kube, ~/.docker, ~/.npmrc, ~/.git-credentials, ~/.pypirc, ~/.cargo/credentials.toml,
  ~/.config/gcloud, ~/.azure, ~/.claude.json. Environment variables that look like secrets (TOKEN, SECRET, PASSWORD,
  CREDENTIAL, *_KEY, AWS_, GH_, GITHUB_, any case) are unset before the command: its output goes to the model.

## 0.1.162 (2026-11-17): the plugin gallery

- The app server's `gallery` and `gallery_get` ops fetch the plugin gallery (gallery/ in this repository: index.json and
  one shared file per entry) on a thread, from that folder only: an entry is a file name there (a path or a URL is
  refused). The gallery starts with a cache meter panel and a last-turn plugin.

## 0.1.161 (2026-11-17): review mode, with commands in a sandbox

- A fifth permission mode, `review` (shift-tab after edits; the desktop's mode menu): edits go ahead as in edits mode,
  and a reviewer model answers the agent's command requests in your place: the own loop's own model, or Haiku through
  the official claude CLI. ALLOW runs the command in a sandbox (writes only in the project and the temporary and cache
  folders, no network, no reading ~/.ssh, ~/.aws, ~/.gnupg, ~/.netrc or tazuna's keys): macOS sandbox-exec, Linux
  bubblewrap where installed (not yet tried on a Linux machine). DENY sends its reason to the agent; ASK, or an unclear
  answer, leaves the question to you, and you can answer before the reviewer does. Never reviewed: fetches, MCP tools,
  calls the model wrote as text, and commands where there is no sandbox (Windows): those ask you as before.
- Checked on ERNIE ($0) and on Claude (Haiku on the plan): `ls` allowed and sandboxed; curl, `cat ~/.ssh/config` and a
  write to the home folder refused; `rm -rf app.py notes.txt` allowed when the message asked for exactly that. On
  Claude's own Bash tool an allowed `ls ~/.ssh` came back "Operation not permitted": claude runs the sandboxed command.
- The release build took over 13 minutes until the reviewer's functions were kept out of the two event loops
  (`#[inline(never)]`): 57 s.

## 0.1.160 (2026-11-17): the app server says whether claude is installed

- The `setup` op answers with the claude CLI's version, or null when it is not on the PATH (on a thread: it takes about a
  second), for the desktop's first run.

## 0.1.159 (2026-11-17): hooks, and MCP servers from the app

- `/hook CMD`: your own command after each turn that changed files (a formatter, a linter, a sync), run in the project's
  folder at no token cost: the model never sees it, and only a failure shows, as a notice. One per project, kept in
  ~/.config/tazuna/hooks.json, never in the repository (a repository cannot make tazuna run anything). `/hook off`
  removes it. Checked on ERNIE ($0): it ran after the turn that wrote a file, not after the one that changed nothing,
  and a failing command showed its output.
- The app server takes /mcp's work as ops (mcp, mcp_on, mcp_add, mcp_remove, mcp_check) and the hook (hook), for the
  desktop's settings page.

## 0.1.158 (2026-11-17): each model call in the app server's view

- The app server's view carries each model call (`calls`): where it began, its tokens (new in, cached, out), its timing
  as /calls shows it and its cost at the model's prices. Like the blocks, only the calls from the first that changed go
  out (`calls_from`): a free-model run of two messages sent 738 bytes of calls over 11 views.

## 0.1.157 (2026-11-17): the key scan finds private keys

- A creation holding a private key's block (-----BEGIN ... PRIVATE KEY-----) fails its check. Links were not the whole
  gap: a copied ~/.ssh/id_rsa is a plain file, and Windows does not let tazuna count hard links (security review).

## 0.1.156 (2026-11-17): hard links count as links in a creation

- A file with a second name (a hard link, on macOS and Linux) fails a creation's check like a symbolic link, and enable
  and the folder copy leave it out: a hard link to ~/.ssh/id_rsa read as a plain file, and a PEM key has no `key =` for
  the key scan to find (security review).

## 0.1.155 (2026-11-17): a creation holds real files only

- A link anywhere in a creation fails its check, and enable refuses a command file that is a link. Before, the key scan
  skipped links while enable copied a command file through one: a link named commands/x.md to a file of secrets would
  have turned that file's text into a live command (security review).

## 0.1.154 (2026-11-17): /create fixes from a security review

- /create follows /data like any message: when the model on it is one /data does not allow, nothing is sent, neither the
  request nor a fix round.
- The key scan of a creation no longer follows links (a link to its own folder looped for ever) and stops after 500
  folders.
- The key scan reads text positions safely: a letter whose lower case is longer (İ) no longer shifts them into a panic.

## 0.1.153 (2026-11-17): /create makes commands, skills and tools

- `/create WHAT YOU WANT` (terminal; the desktop asks "part of the window" or "something tazuna does") starts a fresh
  conversation in which the agent makes it as a command (/name), a skill (know-how the agent reads when a task fits) or
  a tool (a small MCP server), in ~/.config/tazuna/behave-new/<id>/, from src/create.rs's specification of the three
  forms. When its turn ends tazuna checks it: creation.json, the files in the right place and form, no key written in any
  file, and a tool's server started to list its tools (only in auto mode, where the agent could start it anyway); a
  problem goes back to the agent, twice at most. Nothing goes live until `/create enable`: a command or skill into the
  creations folder (0.1.152: every model), a tool into ~/.config/tazuna/behave/tools/ and the MCP list. `/create discard`
  throws it away. Checked end to end: ERNIE made /standup from a request, the check passed, enable made it live; Haiku made
  a temperature converter MCP server, the check started it and listed its tool, enable put it in the MCP list ($0.004).
- The desktop: /create asks which kind, makes behaviour in a new conversation of the folder, and shows Enable and Discard
  when it is ready; Cmd-K "Make a command, skill or tool…". Opening a conversation that is already open now runs what was
  to follow its start (it did not, so a request could be lost).
- No other metric moves; 190 tests.

## 0.1.152 (2026-11-17): your commands and skills on every model

- src/behave.rs: the user's own commands and skills that tazuna keeps (~/.config/tazuna/behave, a Claude Code plugin
  named "tazuna": commands/<name>.md, skills/<name>/SKILL.md; what /create will make) work on every model and profile.
  Where claude runs commands and skills itself (the repo profiles) it gets the folder with --plugin-dir, and a typed
  /name goes as its /tazuna:name. Where it does not (the lean profile turns its slash commands off; the own loop), tazuna
  expands the command (Claude Code's form: frontmatter, $ARGUMENTS, $1-$9) and lists the skills (name, what for, where
  SKILL.md is) in its own system prompt for the model to read. There, as claude would, ~/.claude's commands and skills
  count with --user-settings and the repository's .claude ones in the repo profiles, each file only if it really lives
  inside its folder (a link out is not read).
- The / menu shows the user's commands with their own descriptions, on every model.
- Checked with a test command and skill: Claude in the lean profile, Claude in the repo profile (the plugin) and the
  own loop (ERNIE) each ran the command and followed the skill. Test.
- No other metric moves; 189 tests.

## 0.1.151 (2026-11-17): the agent's commands no longer see model providers' keys

- An own-loop agent asked where it runs ran `env | grep ...` and printed the user's SUBROUTER_*_KEY keys, which went to
  the model's provider as the tool's output (2026-11-16). Model providers' keys are now out of what the agent's
  commands see: tazuna's logins (SubRouter, Mortera, OpenRouter, Kenari, Mistral, Cheaper Inference), every
  `SUBROUTER_...` variable, and every key variable routes.json names. The own loop's commands start without them and
  unset them after the login shell's profile (which could export them again); claude starts without them, so its Bash
  tool's commands do too (an own-loop explorer keeps its own key, since claude starts it). TAZUNA_KEEP_KEYS keeps them
  for a project whose own code reads one. Test: a key set in tazuna's environment does not show in a command's `env`.
- No other metric moves.

## 0.1.150 (2026-11-17): a command menu, end-to-end speed, and Cheaper Inference that answers

- Typing `/` opens a menu over the message box (OpenCode's): every matching command with what it does (tazuna's own,
  Claude's common ones, the rest marked as Claude commands or skills), names that start with what is typed first; up
  and down move, enter runs the selected one, tab puts it in the box. The one-line hints stay for `@` files.
- Next to the writing speed, the end-to-end rate: all output over the calls' whole time, the waits included (how fast
  answers reach you). Every call has it, also those whose writing speed cannot be measured: "173 tok/s writing · 114
  end to end" on the user's DeepSeek chat; the model-calls list has both columns.
- Cheaper Inference answers: its gateway holds a call's worst case before answering, and a call without an output cap
  counts the model's whole listed maximum (muse-ember: 1,048,576 tokens, about $0.40), so a $0.14 wallet got 402
  "insufficient balance" for a call costing under $0.0001. A Chat Completions call now carries the model's listed
  maximum as `max_tokens`, at most 64,000 (when the engine reads the list), and a 402 for a call without a cap goes once
  more with 64,000, kept for the session (a model picked from the catalog skips the list). Checked on the provider (no
  cap: 402; 64,000, 8,000, 1,000: answered) and through tazuna (two messages, $0.00026). Tests.
- The provider is "Cheaper Inference" in /model, /login and the desktop's Settings, not its host.
- No other metric moves; 187 tests.

## 0.1.149 (2026-11-16): tok/s is the output over the time after the first token, or nothing

- Audited on every recorded call of every model (4,927 calls, 25 models; `cargo test --release audit_speeds -- --ignored
  --nocapture` replays them through this code). A call's speed is now its output over the time after its first token,
  and only where the stream shows the model writing; otherwise it has none, rather than a figure that takes the wait in:
  nothing streamed (GPT-6, Gemini, Grok, Mistral Small, older own-loop runs: the first token's time is unknown; they had
  shown output over the whole call); under 20 tokens, under 5 streamed pieces or under half a second (two short calls on
  Mistral read 545 tok/s); faster than 1,000 tok/s (a reply handed over in a burst: up to 53,500 "tok/s" on Opus and
  41,000 on ERNIE before); a model other than Claude whose output mostly never streamed (reasoning kept back); a count
  far below what streamed. Claude's thinking streams as a summary while it thinks (124 tok/s with it, 155 without, Opus),
  so its calls count. Before, the cases above counted from the call's start, pulling averages down.
- After: Opus 5.5 114 tok/s, Fable 5.2 110, Haiku 5.5 299, DeepSeek V4.1 Flash 252, 1017 160, 1017-fast 173, ERNIE 5.5
  Flash 248; no call shows over 1,500 or under 2. The rule's variants agree for every model with many calls (Opus
  115/115/114).
- No other metric moves; 182 tests (and the audit, ignored by default).

## 0.1.148 (2026-11-16): tok/s counts from the first token again on models that stream their reasoning

- Since 0.1.137 a call whose output mostly did not stream counted its speed from the call's start (for ERNIE, whose
  reasoning is kept back). The streamed share left out streamed reasoning, so DeepSeek V4.1 Flash calls, which stream
  their thinking, took that path too: on the user's chat (Mortera, 1017-fast) 3 of 4 calls showed 51-88 tok/s for
  160-217, about 100 overall for about 180. Streamed thinking now counts; the speed is output over the time after the
  first token, as before, and from the call's start only when the reasoning really was kept back. Test with the chat's
  first call (451 tokens, first after 2.4 s, 5.1 s in all: 167 tok/s, not 88).
- No other metric moves; 182 tests.

## 0.1.147 (2026-11-16): real use as a score in the core

- src/realuse.rs ports bench/realuse.py: each of the user's own live runs (not benchmark or test folders, probes,
  wake-ups, commands or starts that never reached a model) gets its strong signals (stopped, rewound, error, crashed,
  discarded, misrouted, correction, re-ask) and soft ones (pushback, waited) from its recording and the next message.
  `{"op": "usage", "signals": true}` adds them to the usage rows, reading only the lines that matter of the recordings the
  window's runs name (0.16 s for 90 days, 865 runs). Over the same window it matches the script exactly: 21 runs with
  strong signals, 12 with soft only, every signal's count the same. Test.
- No other metric moves; 182 tests.

## 0.1.146 (2026-11-16): the setup script that runs is the one shown

- The app server keeps the bytes of the setup script it showed, under the question's id, and a yes with that id runs
  those bytes once; the file is never read again for it (0.1.145 compared a 64-bit non-cryptographic fingerprint of a
  second read). A script that is not plain UTF-8 or holds a character that would not show (controls other than tab,
  newline and carriage return; bidirectional overrides; zero-width ones) is not shown and never runs, with the reason.
  Checked through the app server: a file swapped after the question left the seen bytes running and the new ones not;
  the same yes twice ran once; a U+202E was refused (security review; test).
- No other metric moves; 181 tests.

## 0.1.145 (2026-11-16): a worktree's setup script runs only as the user saw it

- The question shows the whole `.tazuna/setup.sh` (up to 20,000 bytes; a longer one never runs) with its fingerprint;
  the user's yes brings the fingerprint back, and `sh` runs exactly those bytes from stdin. A yes without it, or a file
  changed after the question, runs nothing and says why (security review: 0.1.144 showed the first 20 lines and ran
  the file as it was at the time). Checked through the app server: a line added after the question did not run, nor did a
  yes without the fingerprint; the seen script ran.
- No other metric moves; 180 tests.

## 0.1.144 (2026-11-16): worktrees, hardened (security review)

- A project's `.tazuna/setup.sh` counts as code that needs trust (the untrusted banner names it), and the app server
  runs it in a new worktree only when the project is trusted and the window brings the user's yes; the question shows the
  script's first lines. An untrusted project's worktree is made without it, with a note why. Before, the window's yes
  alone ran it. Checked: untrusted, even a forged yes ran nothing; trusted, it asked with the script and ran on yes.
- Files copied into a new worktree are read and written inside their trees only: the source a plain file whose real
  path is in the project, the target's folder real and in the worktree, the target new. A repository's tracked link to a
  folder outside (say ~/.ssh) had made source and target one file, which the copy truncated (test).
- Worktree names carry milliseconds (two made in one second collided), and removing a repository's last worktree takes
  its folder under the data folder along.
- The desktop's PR panel sends the agent only comments from people with write access (owner, member, collaborator),
  quoted between markers as data, not instructions; check names go in as one short line.
- No other metric moves; 180 tests.

## 0.1.143 (2026-11-16): worktrees, pull requests, and CheaperInference as a provider

- src/worktree.rs and app-server ops for the desktop: `worktree_new` makes branch `tazuna/wt-<time>` off the project's
  HEAD, checked out under the data folder's `worktrees/<repository>/`, with the project's ignored `.env*` files and the
  paths in `.worktreeinclude` copied in (inside the project only); the project's `.tazuna/setup.sh` runs there only when
  the window says the user agreed. A trusted project's worktree is trusted too. `worktrees` lists tazuna's worktrees,
  `worktree_remove` removes one (refused with uncommitted changes unless forced, refused for any other folder; the
  branch stays). A server started in one sets TAZUNA_PORT (ten ports from 4100-8090, from its name) for the agent's
  commands. `pr` returns the branch's pull request through gh (checks, reviews, comments, inline review comments).
- CheaperInference in /login and the desktop's Settings (`CHEAPER_INFERENCE_API_KEY`); with a key, its model list loads
  at start and its text models that take tools (266 on 2026-11-16, Claude left out) are in /model with their prices.
- The desktop's servers load the providers' model lists at start, at most once an hour (only the terminal did).
- No other metric moves; 180 tests.

## 0.1.142 (2026-11-16): a cap on paid API spend

- A typed message to a paid model (the own loop) in a live session, terminal or desktop, is not sent once the last 24
  hours of paid spend in the run log reach the cap: $1 by default, ~/.config/tazuna/spend-cap to change it ("off" for
  none), or the desktop's Settings. The message says what was spent and how to go on. Claude on the plan and free models
  spend nothing against it and are never stopped by it; benchmarks (headless) keep the usage guard instead. Follow-ups inside a task (test fixes)
  are not stopped mid-task.
- The app server's settings carry the cap and the last 24 hours' spend, and `{"op": "spend_cap", "value": ...}` sets it.
- No other metric moves; 178 tests.

## 0.1.141 (2026-11-16): the own loop resumes, edits from an earlier message, forks and has plan mode

- The engine saves where each typed message begins in its history (`marks` beside `msgs`). `--resume ID --resume-before
  UUID` goes on from before that message, and `--fork-session` goes on under a new id with the original's file as it was:
  the desktop's "edit from here" and side chat on own-loop models. `/rewind` there rewinds the conversation, not files
  (claude keeps the file checkpoints; the desktop puts files back from tazuna's own turn snapshots).
- Plan mode on the own loop: reads only. Edits are refused with a reason, commands and fetches ask. The side chat runs in
  it; shift-tab and the app reach it on every model.
- The /resume lists (terminal and app) include own-loop conversations, and resuming one moves to the model it ran on
  (its saved history is that provider's); a Claude conversation resumed while on the own loop moves back to Claude.
- A model you pick (/model, the app's picker) ends the lane's cascade: before, an own-loop model picked in a tiny repo
  (the "small" lane) had every reply that changed no file, answers to questions too, done again on Opus.
- A resumed conversation that was edited from an earlier message no longer shows the messages that went to its fork.
- Checked on ERNIE 5.5 Flash (Mortera, free): two messages, an edit from the second, and the model recalled only the
  first word; the original's history kept its 4 messages; resumed from Claude it moved to ERNIE and recalled both; a side
  chat forked in plan mode recalled both and wrote nothing.
- No other metric moves; 177 tests.

## 0.1.140 (2026-11-16): the Windows build is released again

- 0.1.135 to 0.1.139 released no Windows build: two tests failed there, both test faults. The creator folder test wrote
  paths as `root + "/x"`, and Windows' canonical root is `\\?\C:\...`, where "/" is no separator (the check refused
  them, the safe direction); the review test's repo took the runner's `core.autocrlf`, so the reverted file came back with
  CRLF, as git should write it there. Paths are now joined by the system's separator and the test repo keeps its files as
  written.
- No other metric moves; 176 tests.

## 0.1.139 (2026-11-16): the usage rows tell plan runs from API runs right

- A run counts as the plan's (the claude CLI) unless its log entry says `claude_version: null` (the own loop); runs from
  before 0.0.3 have no such field and all ran on claude. 0.1.138 counted those as API runs.
- No other metric moves; 176 tests.

## 0.1.138 (2026-11-16): a side chat is in plan mode whatever its fork does

- The app server's `fork` op puts the session in plan mode before anything else, so a side chat never changes files even
  when the fork fails (security review: the window set the mode in a second step, and a failed fork left the folder's usual
  mode). Checked: plan after a good fork, after an id that is a flag, and after an unknown conversation.
- `{"op": "usage"}`: the run log's last 90 days as one compact row per run (no prompts) for the desktop's usage page.
- No other metric moves; 176 tests.

## 0.1.137 (2026-11-16): the app server forks a conversation for a side chat

- `{"op": "fork", "id": ..., "model": ..., "effort": ...}`: the conversation continues in a fork (`--resume ID
  --fork-session`) on the given model and effort, so the fork reads the original's prompt cache; its earlier messages are
  not shown, and the original's session file is not written to (checked: 22 lines before and after a forked turn, and
  the fork recalled a word from the original). Values that go after a claude flag must be one plain word, never a flag.
- No other metric moves; 175 tests.

## 0.1.136 (2026-11-16): creator mode's folder rule refuses relative paths

- A relative path in a write or edit asks as usual: tazuna's tool server keeps a working folder that `cd` in its
  commands changes, so resolving against the session's folder could land elsewhere (security review).
- No other metric moves; 174 tests.

## 0.1.135 (2026-11-16): creator mode's folder rule, hardened

- The check that lets a creator conversation write inside its folder without asking reads the path from the field the
  tool uses (`file_path` for claude's Write, Edit, MultiEdit; `path` for tazuna's write and edit) and refuses a request
  carrying the other too; refuses a relative path (the tool server's folder follows `cd`); refuses an existing file that is a link
  (dangling or not), not a plain file, or has a second hard link; judges a new file by its folder only when the file
  truly does not exist (security review). The test covers each case.
- No other metric moves; 174 tests.

## 0.1.134 (2026-11-16): creator mode's folder, decided in the core

- `tazuna app-server` takes {"op":"allow_root","path":..}: a write or edit whose real path, resolved (links and `..`
  included), lies inside that folder is allowed without asking; the folder must be under the desktop app's own
  (~/.config/tazuna/desktop). Desktop 0.1.9 decided this in the window on the question's display text, which is cut at
  400 characters, so a long path could hide a `..` past the cut (security review). A test covers climbing out, a long
  path, another tool and a link; live, a write inside went through and one to /tmp still asked.
- No other metric moves; 174 tests.

## 0.1.133 (2026-11-16): a review the desktop app goes through piece by piece

- `tazuna app-server` takes {"op":"review","scope":"uncommitted"|"branch"|"turn"}: the work tree against HEAD (new
  untracked files included), the branch against where it left the default branch, or one turn's changes; and
  {"op":"piece","patch":..,"stage":bool}: one piece reverted in the work tree or staged (`git apply`, which checks the
  piece still fits and keeps to the repository). A test reverts and stages one piece of two.
- No other metric moves; 173 tests.

## 0.1.132 (2026-11-16): "edit from here" in the app server

- `tazuna app-server` takes {"op":"rewind","cp":N,"files":bool}: the conversation goes back to before message N (claude's
  checkpoint, as /rewind), the transcript is cut there, and with "files" what tazuna's turns changed since goes back too.
  Files go back from the turns' git snapshots, not claude's own checkpoints, so edits made through tazuna's tools and
  shell commands count; refused if a file changed after the turns. Views list the messages that can be edited from.
- Tested on a real conversation: two turns edited calc.py; a rewind to before the first put the file back and the model
  no longer knew the earlier messages.
- No other metric moves; 173 tests.

## 0.1.131 (2026-11-16): believable tok/s; the app server sends what changed

- tok/s per model call: when most of a call's output never streamed (reasoning a provider keeps back), the speed now
  counts from the call's start, a lower bound. ERNIE 5.5 Flash at high effort read "1933 tok/s" for 102 tokens that
  arrived in 53 ms after 20 s of hidden reasoning (about 5 tok/s); the 351 tok/s average came from those calls. Claude's
  one-burst replies kept their rule.
- `tazuna app-server` sends each view's blocks from the first one that changed: a three-day session (1,920 blocks) went
  out whole, 2 MB, up to 20 times a second while a reply streamed; now 2 MB once, then about 500 bytes an update.
- Conversations can be renamed or taken off the lists (conversations.json in the data folder; the recordings stay); the
  terminal's /resume list shows the same names.
- The app server sends when the plan's 5-hour window resets and SubRouter's balance, as the terminal shows them.
- No other metric moves; 173 tests.

## 0.1.130 (2026-11-16): a model that never answers is said; image paths with spaces attach

- The own loop in a live session: a model that has not answered at all within its limit (180 s) is said ("gave no
  answer ... try another model") instead of tried again at doubled limits. Real use showed free and preview models
  waiting 3 to 26 minutes for nothing until stopped by hand. Headless runs keep retrying.
- A typed message's image paths may hold spaces when quoted ("Screenshot 2026-11-16 at 10.00.png") or escaped
  (Screenshot\ 2026...): before, a macOS screenshot path never attached. Windows paths keep their backslashes.
- The own loop's reasoning text reaches the desktop app's thinking rows (claude's stream sends none).
- `tazuna app-server` takes the desktop app's settings: provider keys (saved as /login saves them, never sent back),
  the data policy (any only with its confirmation) and the router on or off.
- bench/realuse.py counts checks on a model ("what is your model name", "test") apart: the own loop's 23% clear
  misses were mostly those and free models that never answered; on real asks it misses 10%, DeepSeek about 1 in 25.
- No other metric moves; 173 tests.

## 0.1.129 (2026-11-16): a message shows the moment it is sent

- Inside a project, a message with no sign of the code waited for the router's check (Haiku through claude: 4.7 s
  measured, three runs) before it even appeared. It now shows at once, as thinking, and the check decides where it goes
  behind it: 3.3 s to 0.05 s from Enter to the message on screen (app server, a general question).
- A short message in a running conversation (three words or fewer: "why?", "looks good", "no, revert that",
  "progress?") goes to the agent without the check; all 6 such messages in bench/suite/route-messages.jsonl are the
  agent's. A chat answer now counts as the last reply for the router's next check.
- From Enter to the first output the status reads "thinking" throughout: it read "starting", "waiting for model" and
  then "thinking" a second or more later, which looked like three separate hold-ups.
- No other metric moves; 172 tests.

## 0.1.128 (2026-11-16): `tazuna app-server`, the core behind the desktop app

- `tazuna app-server` runs tazuna's core for the desktop app (`desktop/`, docs/DESKTOP.md): the window's commands as JSON
  lines on stdin (send, interrupt, new, resume, profile, model, effort, mode, answer, diff, undo, trust), the session as
  snapshots on stdout. It shares the terminal's code for routing, model switches, /new and /resume, profile switches
  and their trust check; stdin takes only the window's commands.
- Each turn on the agent in the app records what it changed (git trees of the work tree before and after it, written
  with a private index: nothing is staged and the user's index is untouched), with each file's diff and undo of the
  last turn.
- Fix: "Claude Code updated: 2.1.325 → 2.1.323" in a window open since before an update. The last version seen is
  shared by every window, and an older window's claude read as a downgrade; only a newer version is announced now.
- No metric moves: the terminal's paths are unchanged (shared code moved into functions); 172 tests.

## 0.1.127 (2026-11-15): general questions inside a project are answered as a chat, by themselves

- A message with no sign of the code (no file, path, code quote, identifier, error or coding word, and nothing that
  points back at the work) goes to a quick check: the own loop's model (no reasoning, five tokens) or Haiku through
  claude, shown the last reply. GENERAL is answered by a one-off chat (the chat profile's setup) beside the agent, whose
  conversation it leaves alone, marked "answered as a chat"; anything else, or any failure, goes to the agent as before.
  `/agent TEXT` always goes to the agent; `/route off` (or `--no-route`) turns it off.
- 77 test messages (bench/suite/route-messages.jsonl: suite prompts, typed coding requests, follow-ups after coding
  work, general-set questions, ambiguous ones): no coding request or follow-up went to chat (0 of 45) on either path;
  23 of 25 general questions did on both. The instruction sits in the user turn too: with it only in the system prompt,
  some SubRouter providers' models answered the message instead (8 of 25).
- Security: `/profile repo` and `/profile repo-lean` now ask for the repo's trust like the start does (they skipped it
  since 0.1.124, so a repo whose config runs code could load its hooks after a lean or chat start).

## 0.1.126 (2026-11-15): outside a project, tazuna starts as a chat

- Started outside a git repo (your home folder, any plain folder), the live session is a plain chat (the chat profile:
  no tools, no repo context), which answers general questions better than the coding agent (0.1.123). Inside a
  project nothing changes. `/profile repo` turns the agent on there; `--allow-non-git` starts with it, as before.
- Experiment `TAZUNA_ANSWER_REVIEW` (off): a review turn after an answer that changed nothing. On plans it cost 4.5x
  for +0.30 judge (5 runs); max effort cost 3.7x for -0.88. Neither pays (bench/suite/DESIGN.md).

## 0.1.125 (2026-11-15): under `trusted`, nothing goes to an untrusted provider

- `/data trusted` while the model in use (or the explore tool or reviewer) is on a provider off the trusted list only
  warned in 0.1.124, and the next message still went there. Now tazuna refuses to send until you switch with `/model`
  (or `/explorer`, `/review`), or allow it with `/data any confirm`.

## 0.1.124 (2026-11-15): settings switch inside tazuna, not only at launch

- `/chat` (a plain chat, and back to the profile before it) and `/profile repo | repo-lean | lean | chat`. Between the
  coding profiles the conversation goes on; to or from chat starts a fresh one. Boss mode turns off outside repo.
- `/explorer on | off | MODEL`, `/verify on | off`, `/review on | off | MODEL` (self-review turn, or a reviewer model):
  as their flags, for the rest of the session; claude restarts with them and resumes the conversation.
- `/data trusted | any`: which providers may see the code. `any` takes `/data any confirm`, and then `/model` may pick
  providers off the trusted list.
- `/preset default | boss | max | reviewed`: a preset's model, boss mode and reviewer for the rest of the session.
- No measured metric changes: the flags still work as before, for scripts and benchmarks.

## 0.1.123 (2026-11-15): a chat profile for asks that are not about code

- `--profile chat`: the model alone, as a chat app sends it: a one-line prompt ("You are a helpful assistant." and the
  date), no tools, no repo context, settings, MCP, skills, checks or diagnostics. On the Claude path `claude -p` with
  `--tools ""`; on the own loop a request with no tools (and without the headless no-change nudge, which made it write
  general-set answers into files). For the planned desktop app's general chat; coding stays on the repo profile.

12 general-set tasks (guidance, information, writing, math, law, architecture) x 2 runs, judged with the repeats'
agent-mode and model-alone runs (3 each), Fable 5.2 high:

| | chat profile | the model alone | agent mode (repo profile / own loop) |
|---|---|---|---|
| Opus 5.5 high: judge | 8.25 | 7.92 | 8.00 |
| time, cost per answer | 13.1 s, $0.024 | 13.1 s, $0.024 | 13.5 s, $0.028 |
| DeepSeek V4.1 Flash high: judge | 7.92 | 7.53 | 7.33 |
| time, turns per answer | 10.7 s, 1.0 | 9.6 s, 1.0 | 17.8 s, 3.1 |

The chat profile scores at least the model alone (Claude +0.33, CI +0.03 .. +0.69; DeepSeek +0.39, CI -0.11 .. +0.89:
the same setup, so the lead is the judge's spread) and above agent mode (Claude +0.25, DeepSeek +0.58, CI -0.08 ..
+1.19), at 14% less cost on Claude and 40% less time on the own loop.

## 0.1.122 (2026-11-14): narrow checks where tazuna's own test run does not cover the repo

- In a JS workspace (and any repo verify cannot test) nothing kept the agent's own checks narrow: on the suite's Astro
  change tasks 74% of tazuna's time went to its shell commands (a repo-wide `pnpm lint:ai` of 224 s, a biome run of
  213 s, full rebuilds, the whole unit suite, stashing the fix to rebuild and watch a test fail first). Claude Code does
  the same. A rule now asks for the test files that cover the change, lint or type checks on the changed files, builds
  only for what those tests need. `TAZUNA_WIDE_CHECKS` turns it off.
- Benchmarks: `TAZUNA_NO_WEB` passes `--disallowedTools WebSearch,WebFetch` to claude. Claude's web search runs on
  Anthropic's servers, past the bench's network jail; OMP found two held-out tasks' fix PRs with its own web search.
  tazuna never searched in any bench run (0 of 774 sessions).

Claude Opus 5.5 high, no boss, both arms side by side (same machine load), 3 runs each:

| | dev change tasks (5) | held-out change tasks (2) |
|---|---|---|
| time, 0.1.121 | 499 s | 542 s |
| time, 0.1.122 | 366 s (-27%) | 355 s (-35%) |
| cost | $0.65 to $0.64 | $0.69 to $0.64 |
| hidden tests fully passed | 12/15 and 12/15 | 5/6 and 4/6 |

Every one of the 7 tasks was faster. The one fewer pass is change-astro-18511, which every harness fails about a third
of the time (tazuna, Claude Code and OMP each 1 of 3 in the held-out round); its failing runs in both arms took larger
fixes (96-111 changed lines against 34-54). Answer tasks were not rerun (the rule only concerns checks).

## 0.1.121 (2026-11-13): the explorer takes broad searches only; short lookups stay with the main model

- The Claude path's explorer rule said "Do not explore the code yourself ... Send every question about the code to the
  explorer subagent". On Opus a question about a two-file PR waited 25 s on the Haiku explorer and took 52 s, where
  stock Claude Code took 22 s. The rule now keeps short lookups (a file or two, one grep) with the main model and sends
  broad questions to the explorer, in parallel when independent.

Claude Opus 5.5 high, tazuna as the user runs it (repo profile, no boss), 12 dev tasks of the suite (bench/suite: two
each of review, question, investigate, plan, change, ops), one run each, the answer tasks judged together:

| | judge (8 answers) | change + ops | time | cost (API prices) |
|---|---|---|---|---|
| 0.1.120 (every lookup to the explorer) | 7.75 | 4/4 pass | 24.5 min | $3.71 |
| 0.1.121 (broad searches only) | 7.63 | 3/4 pass | 15.8 min | $4.20 |
| no explorer | (first 6 only) 8.75 | 2/2 | 10.0 of 6 tasks | $2.26 of 6 |
| stock Claude Code | 7.88 | 3/4 pass | 15.6 min | $5.44 |

Time down 36% and level with Claude Code, at 13% more cost (23% under Claude Code); judge within noise. The one ops
miss is ops-combine-prs: with the repo's CONTRIBUTING.md read, 0.1.121 and Claude Code both stopped to ask whether to
combine PRs against its "keep PRs focused", where 0.1.120 (which left the reading to Haiku) went ahead.

## 0.1.120 (2026-11-13): no whole-monorepo test run in a JS workspace; reasoning sent on every turn when asked

- In a JavaScript/TypeScript workspace root (npm/yarn `workspaces`, pnpm-workspace.yaml, lerna.json) tazuna's check no
  longer runs the test script: it runs every package, and even one package's can hold integration and network tests.
  In Astro it sent a fonts test that needs the network back as the agent's failure, and the own loop spent 44 of a run's
  49 minutes on it after fixing the task in 4. The model runs the tests that cover its change; the type check stays
  (new errors only). Other JS repos keep `npm test`.
- SubRouter's DeepSeek began refusing a history in which some assistant turns lacked `reasoning_content` ("Return
  reasoning_content from every previous assistant message when using tools"); tazuna sent it only where there was
  reasoning, then answered the refusal by dropping it altogether, and every run ended at about 25 turns. Every assistant
  turn now carries the field (empty where there was none), and a demand for it never drops it.

Own loop, DeepSeek V4.1 Flash high on SubRouter, the suite's four dev change tasks (Astro bug fixes, hidden PR tests),
one run each:

| task | 0.1.115-0.1.119 | 0.1.120 | OpenCode / pi / OMP (same round model) |
|---|---|---|---|
| change-astro-18376 | 2/2, 30-49 min | 2/2, 2.3 min | 2/2 each, 5-7 min |
| change-astro-18500 | 1/1, 26-32 min | 1/1, 8.6 min | 1/1 each, 3-4 min |
| change-astro-18651 | 2/7, 41 min | 1/7, 24 min | 2/7, setup error, 3/7 (9-20 min) |
| change-astro-18565 | 1/1, 57 min | 1/1, 36 min | 1/1, 0/1, 1/1 (19-58 min) |
| all four | 6/11 tests, 173 min | 5/11, 71 min | |

Time per task down 59%; tests the same on three tasks, and 18651 (hard for every harness: 1-3 of 7) one test lower in
one run, within its spread. $0.033 for the four runs.

## 0.1.119 (2026-11-13): an own-loop session resumes with its history; headless runs take a second message

- `tazuna -c` / `--resume` on an own-loop model (SubRouter, Mortera, OpenRouter, Mistral, Kenari) started with an empty
  history: tazuna never passed the session to the engine, and the engine kept no history to read. The engine now saves
  each session's history after every reply (~/.local/share/tazuna/own-sessions/) and reads it back when resumed, on the
  same kind of API (a session moved to another kind of provider says so and starts fresh). Checked on the bench VM: a
  word planted in one process was answered by the next (`--run` then `--run -c`, DeepSeek V4.1 Flash on SubRouter).
- `tazuna --run P --then F` (repeatable): later messages of the same session, each sent once the last reply is in,
  every reply kept in the result. The suite's follow-up kind uses it (plan then "go ahead", a TL;DR then "so X, right?",
  find why CI fails then "same PR"): 1/1 hidden test, 9/10 judge, 7/7 end-state checks in the pilot.
  No measurable metric changes.

## 0.1.118 (2026-11-12): SubRouter's models and prices are fetched at start

- SubRouter's model list and cheapest prices came only with a tazuna release (built into src/routes.json), so a model it
  added, or a provider's new price, waited for the next version (and the cost shown for a model used the old price).
  tazuna now fetches SubRouter's public price list (/api/pricing, no key) at every start, beside OpenRouter's, Kenari's
  and Mortera's lists, and the picker uses it over the built-in copy: every model with a provider, each at its cheapest
  provider's price, chat models told apart by the endpoints they serve (306 of 445 today, against 311 by SubRouter's
  own category). Offline, the last fetched copy or the built-in one stays. No measurable metric changes.

## 0.1.117 (2026-11-12): the model picker lists every SubRouter chat model

- It listed a SubRouter model only if Artificial Analysis scores it (a way to keep image and video models out): about
  20 of SubRouter's 311 chat models. It now goes by SubRouter's own category: every chat model, scored ones first, then
  the rest by name (about 270 rows after Claude's and duplicate spellings). Image, video, audio and embedding models stay
  out. The built-in list (src/routes.json) carries the categories. No measurable metric changes.

## 0.1.116 (2026-11-12): the own loop commits, pushes or opens a PR when asked

- Its prompt said "Do not commit". Asked "CI failed on PR #77. Find out why and fix it in that PR" (an ops task of the
  new suite: a local origin and a recording gh stand-in), DeepSeek V4.1 Flash fixed the file and stopped: no commit, no
  push (4 of 8 end-state checks, 0.1.115). The rule now reads "Commit, push or open a pull request only when the request
  asks for it": two runs at 0.1.116 pushed the fix to the PR's branch without a new PR (all 7 end-state checks each).
  The other two ops tasks (combine two PRs into one, rebase with a conflict) pass at both versions. Also the Lean and
  RepoLean profiles of the Claude path, which use the same prompt.

## 0.1.115 (2026-11-12): a run's answer no longer ends with the harness's "DONE" bookkeeping

- In headless runs the no-change nudge asks a model that only answered to reply `DONE`; that reply was appended to the
  answer, so every answer of the first answer-kind pilot (9 tasks: investigate, plan, question) ended with "DONE: the
  request was a read-only ...". The answer now stands alone. Live sessions were not affected (the nudge there only
  follows an empty reply). No measurable metric changes.

## 0.1.114 (2026-11-12): a text-written tool call is asked once, every time

- Two holes in 0.1.113, found by a security review: the mark that a call came from the model's text rode on its id,
  which the engine renames when a provider repeats ids, so a later such call could lose it and run unasked; and an
  "always" given to one of them was scoped to the renamed tool, so it would have covered every later text-written call.
  The turn now carries the mark itself, the request says `from_text`, and such a call is never auto-allowed nor stored
  as "always": the question says "once only". No measurable metric changes.

## 0.1.113 (2026-11-12): a tool call written as text always asks

- 0.1.112's text tool calls opened a path for injected instructions: a page or file the agent reads could hold text
  shaped like a tool call, and a model quoting it in its reply would have run it, unasked in the bypass mode (security
  review). A call recovered from text now always asks, whatever the mode, under its own name ("bash (written as text by
  the model)"), so an "always" given to the real tool does not cover it; headless it is refused. It is also taken only
  when the calls close the reply (no text after them) and never inside a fenced code block. No measurable metric changes.

## 0.1.112 (2026-11-12): a tool call written as text is run

- Some models, served without a proper tool parser, write their tool call into the reply's text instead of the API's
  field: Qwen 3.8 Omni Flash on Mortera answered `<function_call>{"name": "bash", "arguments": {...}}</function>` as
  plain text, the turn ended, and nothing ran. The own loop now runs such a call when the reply has no real ones: JSON
  after a `<tool_call>` or `<function_call>` marker that names one of the session's tools, through the same permission
  checks as any call; the markup leaves the shown text. The same model sends proper calls at other times. No measurable
  metric changes.

## 0.1.111 (2026-11-12): "DONE" after the nudge ends the run

- A model that answers the no-change nudge with "DONE" is done: no second nudge, and a "DONE" never replaces the answer
  kept from before it. A review pilot was nudged twice and its second "DONE" overwrote the review (0.1.110 kept only
  the answer before the latest nudge). No measurable metric changes.

## 0.1.110 (2026-11-12): a headless question or review keeps its answer

- `tazuna --run` (and the own loop headless) nudges a model that stops without changing a file. On a review, a
  question or a plan that is wrong twice over: the nudge said "make the change", so a reviewer edited a file it was told
  to leave alone, and its reply "DONE, the review above stands" became the whole result, the review itself lost (three
  review pilots of the new suite, 2026-11-12). The nudge now names questions, reviews, plans and investigations as
  needing no change, and a short "DONE" after it keeps the answer it points back to. No measurable metric changes.

## 0.1.109 (2026-11-12): a mistyped command is caught, commands stay out of the run log

- A one-word command that matches nothing (`/nwe`) is answered in tazuna with the nearest command ("did you mean /new?")
  and stays in the composer, instead of going to the model as a message, where one hung until stopped.
- Slash commands alone (`/clear`, `/mcp off`, `/cost`) are no longer logged as runs, and a run's cost cannot go negative
  when the process starts over (a `/clear` was logged at -$16.26). From the usage analysis of 517 live runs: 9 such rows,
  4 of them counted as stopped runs. No measurable metric changes.

## Clean cross-harness round, 2026-11-12 (bench only)

DeepSeek V4.1 Flash 1017 at high on SubRouter, caddy, hugo and k6 × 3 runs, no web for agents, a Go build cache per run
(the shared one had leaked the hidden tests' names), blind Fable 5.2 high judge: OpenCode 2.2 6.44, OMP 18.18 6.00,
tazuna 0.1.106 5.78, pi 1.5 5.78 (mean of the task means; within noise), hidden tests 46 / 41 / 43 / 45 of 54, median
29 minutes for tazuna against 24-42 for the others (2-4x the others' before 0.1.104-0.1.106). 409 fen on SubRouter
for this round and the test-focus rerun together.

## 0.1.108 (2026-11-12): Mistral's streams whole on screen; nothing else prints over it

- DeepSeek through Mistral's API lost its first words and its thinking on screen ("actually know." for "I don't actually
  know.", the thinking drawn below the answer): Mistral streams content as typed blocks (thinking, then the first words
  of the text) before plain strings, and the live reader took strings only. It now reads each piece as the final reply
  is assembled (which always had the whole text), so the screen shows all of it as it comes.
- The tokens panel showed the last call's speed between calls (743 tok/s) beside the summary line's figure for the whole
  session (788 tok/s). Both now show the session's: output tokens over the time from each call's first token to its end
  (the wait for the first token is shown apart); the chart's click still lists each call.
- Claude and the own loop run in a session of their own, without the terminal, so nothing their commands start can write
  over the screen: a helper woken by an agent's `du` and `docker` printed "live again" into the transcript, where it
  stayed. ctrl-l draws the whole screen again for anything else. No measurable metric changes.

## 0.1.107 (2026-11-12): a provider that only pings is said and given up; /login saves a terminal's key everywhere

- A provider that accepts a call and then sends only keep-alive comments no longer looks like tazuna waiting: Mortera's
  free Muse Spark 1.3 answered HTTP 200 and then ": processing" every 10 s with not one token in over 3 minutes (a
  user waited on "waiting for first token · 190s"). The activity line now says "provider still processing (no output
  yet)", and after 5 minutes of keep-alives alone (`TAZUNA_STALL_SECS`) the call ends with a clear error, or goes to the
  route's next provider; trying the same one again would wait as long again. Checked against Mortera with a 40 s limit:
  the notice at 30 s, the error at 40 s. A provider that has started answering is never cut.
- A key set only in one terminal's environment (`export MISTRAL_API_KEY=...`) was seen by tazuna started from that
  terminal alone, so Mistral showed in one folder and not another. `/login` now marks such a key as "in this terminal
  only", and Enter with nothing typed saves it in `~/.config/tazuna/keys.json`, for every folder. No measurable metric
  changes.

## 0.1.106 (2026-11-11): DeepSeek on SubRouter gets its earlier reasoning back

- The own loop now sends DeepSeek its earlier reasoning with the history on SubRouter too, as on DeepSeek's own API.
  In October no SubRouter provider passed it on; a code word planted only in the reasoning (bench/recallprobe.py) is
  now recalled on bangai and znu, some of the time. DeepSeek V4.1 Flash 1017 at high, 3 runs per arm, blind Fable 5.2
  high judge, no web in the jail:

| task | judge (before → with) | hidden tests | minutes (before → with) |
|---|---|---|---|
| hugo-template-return | 3.33 → 2.33 | 13/24 → 15/24 | 39, 56, 67 → 41, 41, 44 |
| caddy-quoted-braces | 8.00 → 8.00 | 15/15 → 15/15 | 32, 4, 40 → 1, 4, 3 |
| k6-run-once | 6.00 → 6.00 (2 runs) | 15/15 → 10/10 | 16, 15, 20 → 17, 13 |

  Faster on every task at the same or lower cost; the judge is level on two tasks and one point lower on hugo (within
  the noise of 3 runs, mean of the task means 5.78 → 5.44). One k6 run of the new arm read the hidden tests through the
  VM checkout's git history, a hole in the bench's jail now closed; it is left out. Other SubRouter models keep it off
  (MiniMax kept and billed the reasoning past its context limit); `TAZUNA_SEND_REASONING` turns it on for any provider.
- Since 0.1.104 (not noted there): test and build commands that give no timeout of their own get 600 s instead of 120 s
  (a cold `go test` of hugo was killed with its work in 2 of 12 runs).

## 0.1.105 (2026-11-11): kenari's Claude models too

- `/model` lists kenari's 9 Claude models as well (85 kenari rows), billed by kenari through the own loop: for a user
  without a Claude subscription. Still left out: image, voice, music and video models, and the 2 chat models without
  tool calls. No measurable metric changes.

## 0.1.104 (2026-11-11): kenari in /model and /login

- kenari (kenari.id), a gateway that bills in rupiah, joins `/login` (an API key, `KENARI_API_KEY`) and `/model`: every
  chat model on its public list that takes tools, 76 on 2026-11-11, the 23 free ones first, then the paid ones in kenari's
  order, each with the effort levels kenari lists for it and its price in dollars (Rp 16,300 to the dollar; DeepSeek V4.1
  Flash $0.199 / $0.368 per 1M). Free models note kenari's limits: 5 calls a minute and 50 a day without a top-up, 1,000
  a day after Rp 10,000. Claude is left out (it runs on the subscription). The list is fetched at start (public, no
  key) beside OpenRouter's. Not checked yet: cache, quality and effort behavior are not measured. No measurable metric
  changes.

## 0.1.103 (2026-11-11): the own loop covers every command the task names

- The 0.1.96 rule (cover every command, flag or API the task names, and their error cases, reading the code behind each
  first) is now in the own loop's prompt by default, as on the Claude path. `TAZUNA_NO_COVER_ALL` turns it off on both.
  Measured on DeepSeek V4.1 Flash 1017 at high through SubRouter, 3 tasks x 3 runs, one blind Opus xhigh judge pass, with
  pi, OMP and OpenCode on the same model and keys:

| arm | judge (9 runs) | caddy | hugo | k6 | hidden tests | median min |
|---|---|---|---|---|---|---|
| tazuna 0.1.96 | 5.11 | 7.33 | 3.33 | 4.67 | 39/54 | 35 |
| **tazuna 0.1.96 + cover-all** | **5.56** | 7.00 | 3.67 | 6.00 | **44/54** | 41 |
| OMP 18.18.8 | 7.89 | 8.67 | 7.67 | 7.33 | 50/54 | 21 |
| OpenCode 2.2.6 | 5.44 | 7.33 | 4.00 | 5.00 | 43/54 | 14 |
| pi 1.5.2 | 5.00 | 8.00 | 2.00 | 5.00 | 32/54 | 11 |

  +0.45 judge is within noise (±0.75); the hidden tests and two of three tasks point the same way, at the same number of
  calls. The round spent 390 fen on SubRouter (about $0.56) for all five harnesses.
- Correction (same day): OMP's lead was a leak. Four of its runs, hugo r0 and r2 and k6 r0 and r2, read the merged
  upstream fix and its hidden tests from cdn.jsdelivr.net and a Gitea mirror, hosts the bench's denylist did not cover;
  each scored 9. Without them OMP is 5.89 (5 runs: caddy 8.67, hugo 5.00, k6 4.00, the mean of the per-task means),
  against tazuna with cover-all 5.56: within noise. tazuna's own loop still takes 2-4x as long on hugo and k6. The bench
  proxy now allows only model APIs and logins (no web for agents), and leakscan.py flags a transcript holding two of the
  hidden tests' new names; it found the 2026-11-09 round's four (OMP once, pi three times) too.

## 0.1.102 (2026-11-11): a click on a running task opens it

- The running background tasks under the transcript open with a click, as in Claude Code: an agent shows its own
  conversation (the prompt it was given, its steps, its answer, following it live; esc goes back), a command shows the
  ctrl-b list with its output. Until now that took ctrl-b, then enter. No measurable metric changes.

## 0.1.101 (2026-11-11): a provider's refusal is said, not waited on

- OpenRouter's free models allow 50 calls a day without credits. Once they were used, every call came back in 0.1 s
  with HTTP 429 "free-models-per-day", and tazuna took it for a passing rate limit: about 15 minutes of silent tries,
  then one every 5 minutes for up to 70 more, while the screen said "waiting for first token" (a user waited 120 s+ on
  ernie-5.5-flash-preview:free, thinking the model was slow). That limit now ends the call at once: "HTTP 429: Rate limit
  exceeded: free-models-per-day. Add 10 credits to unlock 1000 free model requests per day (resets in 11h 57m)", read
  against OpenRouter itself in 45 ms. A fake provider sending that 429 got one call where 0.1.100 made 26.
- Every call the own loop tries again now says so in the transcript, with the provider's reason and the wait ("provider ·
  HTTP 429: ... · trying again in 30s"), instead of only in a log nobody sees. No measurable metric changes.

## 0.1.100 (2026-11-11): open a background agent; a stop that stops; shorter provider errors

- ctrl-b, then enter (or a click) on a background agent opens its conversation in place of the main one, as Claude Code
  does: the prompt claude gave it, each step it took and its answer, drawn like the main transcript and following it while
  it runs. Esc goes back to the list. The agent's messages were already in claude's stream; tazuna kept only a count of
  them under the call that started it.
- Esc or ctrl-c on the own loop stops a model call at once. The engine heard a stop only between calls, so a free
  OpenRouter model that took minutes to its first token held the stop until tazuna killed the process after 3 s, and
  each further press started those 3 s over (about 10 s, then a lost conversation). The call now runs on a thread of its
  own, and the call and the waits between tries look for a stop every 100 ms. A fake provider that never answers: a stop
  3 s into the call ended the turn in 0.04 s, and the next message ran normally (0.1.99 was still waiting after 30 s). A
  second press while a stop is pending now stops at once, on Claude too.
- "waiting for first token" stopped counting when a call was killed.
- A provider's error reads as its code and message, "HTTP 429: ... is temporarily rate-limited upstream (Baidu)", not
  its JSON body; OpenRouter's "Provider returned error" gives way to the provider's own words.
- Links on screen could leave the rest of the screen underlined: a link opened on its first cell and closed on its last,
  and when a frame redrew only the first one (a drag selection starting on it), every cell drawn after it was part of the
  link. Each cell of a link now opens and closes it itself. No measurable metric changes.

## 0.1.99 (2026-11-11): no freeze at the end of a reply

- The screen froze for seconds when a reply ended, on Claude and on the own loop alike. In a repo with a `typecheck`
  npm script, each message started that type check in the background, as the baseline that verification compares
  against; when the reply ended, the UI thread waited for it to finish, even when the reply changed no file. In a
  workspace repo that check takes 12.4 s (about 38 CPU-seconds), so a quick answer froze the screen for the rest of
  it. Verification's own thread now waits for the baseline, and only when the run changed a typed file. A test holds
  a 3 s baseline open while a reply ends: the old code froze 3.1 s, the new one does not wait.
- A message that starts on the same tree as the previous one (a question, with no edit in between) reuses that
  message's baseline instead of type-checking the repo again. No change to quality, tokens or cost; less CPU per
  message where a type check exists.

## 0.1.98 (2026-11-11): the own loop streams its words; a clear selection in ctrl-b

- The own loop asked its provider for a stream, then read the whole reply before showing any of it: the screen stood
  still while the model wrote and the answer appeared at once (a user on OpenRouter, "lags and hangs"; every own-loop
  provider did it). The engine now passes the reply's text and reasoning on as they arrive, as Claude's stream events,
  and the session draws them live; tool calls still come with the finished message. A fake provider sending a word every
  0.6 s showed each word 0.6 s apart.
- ctrl-b's background tasks: the selected row is in reverse video across the whole width, as in the other lists (bold
  on a completed task's faint row was hard to find). No measurable metric changes.

## 0.1.97 (2026-11-11): OpenRouter's models

- `/model` lists OpenRouter: every model on its public list that takes tools (304 on 2026-11-11), without Claude (it runs
  on the subscription) and without the `:batch` copies. Newest free models first, then the newest paid ones. Free ones say
  what they cost in another way: OpenRouter limits them to a few dozen calls a minute and a daily cap (one agent task can
  use it up), and their providers may keep or train on prompts. The list is fetched at start (public, no key) into the
  data folder; `/login` takes the key (OPENROUTER_API_KEY), and typing in `/model` searches it like every provider.
  Not checked yet: effort levels, cache and quality. No measurable metric changes.

## 0.1.96 (2026-11-11): cover every command the task names, and its error cases

- On Claude, the prompt now asks to make the change, and its tests, cover every command, flag or API the task names and
  each one's error cases, reading the code behind each one first. Claude Code did that on its own: on k6 it tested
  `k6 run`, `k6 archive` and `k6 cloud run` in all of its runs, tazuna tested `cloud run` in none, and its code missed
  those paths too; on hugo Claude Code tested the error case in every run, tazuna in none. The tests the judge scores were
  the bulk of the gap to Claude Code (3.83 against 4.44 at medium).

| Opus 5.5 medium, six Go PRs × 3 runs, one judge pool per task (Opus xhigh, 1 pass) | Judge | Tests | Cost (sum of six) | Minutes (sum) |
|---|---|---|---|---|
| **tazuna with the rule** | **6.67** | 4.11 | $4.15 | **45** |
| tazuna 0.1.95 | 6.39 | 3.83 | $3.82 | 52 |
| Claude Code 2.1.322 | 6.67 | 4.22 | $5.52 | 71 |

  Level with Claude Code at 25% less cost; +0.28 over 0.1.95 for +9% cost (better on both hugo tasks and k6, lower on
  prometheus, the same on caddy and terraform). `TAZUNA_NO_COVER_ALL=1` leaves it out.
- Also measured and not kept: Fable 5.2 at medium as the model, on k6 and hugo-template-return × 3: judge 6.00 like Opus
  5.5 medium (6.00) at +40% cost ($1.29 against $0.92 a run); a "write tests" nudge (+0.33, inside noise); no test
  rule at all (-0.17, +36% cost, twice the time); the explorer off (mixed by task).

## 0.1.95 (2026-11-10): the price of rebuilding Claude's cache, shown before you pay it

- Switching Claude's model or effort in a conversation rebuilds its prompt cache once: in the user's sessions the first
  call after `/effort` read 13k tokens from the cache and wrote 24k again (only the fixed start of the prompt survived).
  On a long conversation that is the whole context at the cache-write price, ≈ $4 of plan usage at 514k tokens on Opus.
  `/model` and `/effort` now show it under the levels ("Switching rebuilds Claude's cache once: the next message
  re-reads ~514k tokens without the cache (≈ $4.11 of plan usage)") and ask for a second enter; `/effort LEVEL` asks
  once and switches when sent again; `/mcp on|off` on Claude says what its restart costs. Under 50k tokens nothing
  is asked. The own loop is left out: its providers' caches survive an effort change.
- Once Claude's cache has expired (after an hour, or five minutes), the message box says "cache cold: the next message
  re-reads 514k tokens", and the cockpit's cache-life line does too, before the message is sent.
- From an article on Claude Code's cache leaks the user shared: the other points (an hour's cache, cache meters, a fixed
  tool list on the own loop, checked provider caches, subagents with a context of their own) tazuna already covers.
  No measurable metric changes.

## 0.1.94 (2026-11-10): a long background-task list scrolls

- ctrl-b's list of background tasks kept showing its first rows, so in a session with 30-odd tasks the selected one
  moved off the bottom of the window. The list now follows the selection, with "↑ N earlier" and "↓ N more" where rows
  are out of view, and a third of the height stays for the selected task's output. No measurable metric changes.

## 0.1.93 (2026-11-10): verify sets aside failures the change did not cause

- When verify's Go tests fail, the failing tests run again on the last commit, in a git worktree of its own. Those that
  fail there too are not the change's doing: they no longer go back to the agent as its failure, and when they are all
  that failed, the run counts as verified (the session says which ones were left alone). New failures still go back,
  with the old ones named as "not yours to fix". A package that does not build always counts as the change's.
- Found on k6, where `TestStdLogOutputIsSet` times out behind the bench's proxy on untouched code. tazuna sent it back
  twice in every run; the agent proved twice by hand that it failed without its change, half of each run went there,
  and one run (2026-11-09) cleared the proxy variables inside the test to make it pass, which the judge marked down.
  Claude Code has no such check, so the comparison on k6 was tilted against tazuna since the jail came in.

| k6-run-once, Opus 5.5 low, 3 runs each, one judge pool (Opus xhigh, 1 pass) | Judge | Hidden tests | Cost / run | Minutes | Calls |
|---|---|---|---|---|---|
| tazuna 0.1.91 | 5.00 | 3/5, 5/5, 3/5 | $0.555 | 7.2 | 18-24 |
| **tazuna with this change** | **6.33** | 5/5, 5/5, 4/5 | **$0.333** | **3.9** | 5-13 |
| Claude Code 2.1.322 | 6.67 | 4/5, 5/5, 5/5 | $0.482 | 7.5 | 13-20 |

Cost -40% and time -46% are the wasted fix rounds gone; the judge's +1.33 is mostly the right place for the change in
two of three runs, which is likely noise at three runs. Against Claude Code now: judge inside noise, cost -31%.

## 0.1.92 (2026-11-10): DeepSeek V4.1 Flash on five checked providers

- The DeepSeek V4.1 Flash 1017 route on SubRouter goes from BangAi, Kriora and LingAI to those plus RelAI and zZ 妞
  (znu), after the checks a route gets: 32 agent-like calls each with no error and served by the provider itself, warm
  cache 90% and 84%, the same 49 input tokens a test line as the others (the same model), and long-context answers of
  83% and 79% of 42 against Artificial Analysis' 83%. Of the providers the user asked about, RedQueen timed out on 18 of
  32 calls and Orbelis cached 54% (and has no Messages route): both stay out. `tazuna subrouter --manage` or `--apply`
  brings the new list onto your key.
- Mistral's routes list the effort levels each model takes (checked against Mistral's API on 2026-11-09), so `/model`
  no longer offers levels it refuses. No measurable metric changes.

## 0.1.91 (2026-11-10): background agents you can see

- An agent claude continued with SendMessage ran with no sign of it: claude starts it again under the task id it had when
  it first ended, and tazuna kept that task as ended, so the count, the footer under the transcript and ctrl-b's list all
  said nothing was running (a user asked "is the agent running?" after the turn showed done, 2026-11-10). A task started
  again is running again. And while claude's background work goes on after a turn, the status says "1 working in
  background · ctrl-b" where it said "done". No measurable metric changes.

## 0.1.90 (2026-11-10): cmd-backspace goes on past a line's start

- In the message box, cmd-backspace (ctrl-u) stopped at the start of a line, and a backspace had to join the lines before
  the next one went on. At a line's start it now deletes the line break, so pressing it again clears the line above too.
  With text selected it deletes the selection; terminals that send cmd-backspace as super-backspace (the kitty keyboard
  protocol) get the same. No measurable metric changes.

## 0.1.89 (2026-11-10): Fable 5.2

- `/model` lists Fable 5.2 instead of Fable 5.1: tazuna keeps its own list of Claude models (with their effort levels),
  and it still named 5.1 after the claude CLI (2.1.321) had 5.2. SubRouter's Claude listings stay out of `/model`, where
  Fable 5.1 would otherwise have come back as a SubRouter row: Claude runs on the subscription. No measurable metric
  changes.

## 0.1.88 (2026-11-10): effort apart from the model

- `/model` no longer sets the effort on the model rows (‹high› with ←→, which the user found mixed up with picking the
  model). ← and → move between the providers and their models; enter on a model with levels to choose from shows its
  levels, and enter there uses both. Esc goes back to the models, and esc again closes.
- `/effort` changes only the effort of the model in use: alone it shows that model's levels, `/effort LEVEL` sets one
  at once. The conversation goes on: claude resumes its session at the new level, and the own loop's engine takes it for
  its next calls (before, a new effort on the own loop went through `/model` and started a new conversation). `/model` on
  the model in use does the same.
- `/login` for Mistral saves the key under MISTRAL_VIBE_API_KEY too, the variable a user's Mistral routes read (they
  stayed greyed out after logging in). No measurable metric changes.

## 0.1.87 (2026-11-10): `/login`

- Keys go in through `/login` now, not `/model`: in 0.1.86 enter on a greyed model turned the search line into a key
  prompt, cut at the screen's edge and hard to tell apart from searching (the user's screenshot). `/login` lists the
  providers with their state (logged in, key in the environment, not logged in, not trusted yet). Picking one opens the
  page where its keys are made in the browser and shows a page of its own, OMP-style: the link, where to find the key,
  "Paste your Mortera API key", the key masked as it is typed, and what saving does (the host goes on the trusted list;
  the key stays readable by you only and out of the agent's commands). Claude's row says it uses the claude CLI's own
  login. `/model` says "/login" where a key is missing. No measurable metric changes.

## 0.1.86 (2026-11-09): provider keys pasted in `/model`

- A provider's key no longer has to be an environment variable (on Windows `setx` plus a new terminal, which a user
  rightly called unfriendly). Enter on a greyed model in `/model` asks for its provider's key, masked, and names where
  keys are made (SubRouter, Mistral, Mortera, Google AI Studio). tazuna keeps it in `~/.config/tazuna/keys.json`,
  readable by the user only, and puts the host on the trusted list, as the question says. Enter on a model whose
  provider is not trusted asks just that. A key in the environment still wins. Mortera's whole list loads right after.
- Saved keys stay out of tazuna's environment, like the managed SubRouter key: only the own loop's engine gets its key
  (and a fallback route's), and drops it before any tool runs.
- No OAuth: none of these providers offers a login for third-party tools (Anthropic and Google forbid using their
  subscriptions' logins outside their own apps), so an API key is the way in. No measurable metric changes.
- Bench: the judge passes its prompt on stdin. As an argument, a task with long diffs passed Linux's 128 KB limit for one
  argument on the bench VM ("Argument list too long").

## 0.1.85 (2026-11-09): Mortera in `/model` before its key is set

- Mortera's models come from its own list, which tazuna can only fetch with MORTERA_API_KEY set. Without the key,
  Mortera was missing from `/model` altogether, not greyed out like the other providers (seen on a Windows PC where
  the key was not in tazuna's environment). Now it shows one greyed row that says to set MORTERA_API_KEY; with the
  key, the next start loads the whole list. No measurable metric changes.

## 0.1.84 (2026-11-09): `/model` by provider (OMP-style), Mortera's models, a SubRouter key tazuna manages

- On a SubRouter key with no provider list for a model, SubRouter picks the provider: a bench round on such a key sent
  every DeepSeek V4.1 Flash call to RelAI, 11% of the input cached, where the checked providers (bangai, kriora,
  lingai) cached 99% (2026-11-09). Two ways now, offered where a SubRouter model has no key yet:
  - `tazuna subrouter --manage`: tazuna makes the key "tazuna (managed)" in your account, or renews it, with exactly
    the checked provider list per model, and keeps its value in `~/.config/tazuna/subrouter-key` (readable by you only).
    It is used whenever `SUBROUTER_API_KEY` is not set; other models still work on it, where SubRouter picks. A notice
    says what it creates and that your own key always wins. Needs the account's access token (`~/.subrouter-account`).
  - your own key in `SUBROUTER_API_KEY`: its settings choose the providers. `/model` says so on every checked row and
    when you switch to one (`tazuna subrouter --apply` still puts the checked lists on it).
- Checked on the user's account: the key made with DeepSeek's list on the checked three and no limits, renewed in place
  on a second run (no second key), the file matching it, one call landing on LingAI; then deleted.
- The managed key stays out of tazuna's environment (an automated security review caught the first version putting it
  there, where claude and the agent's commands would inherit it): tazuna reads it from the file where it builds its own
  requests, and only the own loop's engine gets it, which removes it from its environment before any tool runs.

- `/model` in two panes, as OMP's picker: on the left "All models" and each provider (Claude, SubRouter, Mortera, Mistral,
  a machine of yours by its route's name) with how many models it has, ● where one can be picked now and ○ where not;
  on the right the selected provider's models with effort, price and scores, and the details below (a provider that
  cannot be used says why: no key, not trusted). ↑↓ moves through the providers and the right pane follows; enter or →
  goes into its models (↑↓, ←→ effort, tab pins a checked provider, enter uses it, esc back); typing searches every model
  at once, each naming its provider. The single list had grown past 90 rows with Mortera's.
- Mortera in `/model` (`MORTERA_API_KEY`): every model on its list that answers in text (59 today: Gemini 3.1 Pro and 3.8
  Flash, Gemini 4 Argon, GPT-6.x, Kimi K3.x, Grok 4.x, Qwen3.x, GLM-5.x, MiMo, MiniMax, DeepSeek V4 and V4.1 Flash with
  its 1017 variants, Muse, Nemotron ...), read at start in the background and kept in the data folder, so new models show
  up by themselves. Embeddings, image makers and Claude are left out (Claude runs on the subscription; Mortera left its
  prompts uncached in an earlier check). All "not checked yet": prices from Mortera's list, effort levels, cache and
  quality not measured. The own loop reads Mortera's prices, which are in rupiah (`payg_per_1m_idr`, at 16,300 to the
  dollar), so its models also run with `--provider https://mortera.cloud/v1`. Checked: Gemini 3.8 Flash on Mortera made
  a file in 4 calls for $0.0002. A model on another provider no longer hides SubRouter's own row for it.

## 0.1.83 (2026-11-09): a selection in the message box no longer copies itself

- Releasing a drag in the message box copied the selection (0.1.81), so selecting a word and pasting over it pasted that
  word back. The selection now copies with ctrl+c (cmd+c where the terminal passes it on: Terminal.app and iTerm2 keep
  cmd+c for themselves); without a selection ctrl+c still stops or quits. The transcript still copies on release: text
  there is only selected to be copied.

## 0.1.82 (2026-11-09): a model that refuses its effort gets one it takes

- The own loop sent the session's effort to every model, and a model that refused it ended the call: Codestral (Mistral)
  takes no `reasoning_effort` at all, not even `none`, and Mistral Small takes only `none` and `high`. With the cascade
  on, each such task went to Opus untried. Now a refusal that names the effort is answered once per model: the
  highest level the error lists up to the asked one (else the lowest listed), no effort field when the model takes none,
  or one level lower when only the asked one is refused (the old `max` to `xhigh` rule, which tried `max` again on every
  call). The model's later calls go out with that level from the start.
- Checked against Mistral's API (one call per model and level): Codestral none; Small and Medium 3.5 `none` and `high`;
  Large 4 `low`, `medium` and `high`; GLM 5.3 and 5.3 Flash `low`, `high` and `max`; DeepSeek V4.1 Flash all.
  Headless runs that ended in an error before (Codestral at `off`, Small at `xhigh`) made their file at $0.0005 and
  $0.0002. No change for models that take their effort.

## 0.1.81 (2026-11-09): the mouse in the message box; bold links open right

- A click in the message box puts the cursor under it; a drag selects typed text, shown reversed. Typing (or a paste)
  replaces the selection, backspace and delete remove it, any other key lets it go. Release copies it, as a transcript
  selection does (on Windows ctrl+c copies). Before, the cursor moved only with the keys. The click lands on the
  character drawn there: drawing and clicking share one layout of the wrapped text, and the cursor cell is not drawn
  from the press on, so nothing shifts under a drag. Not in zen, whose message row shows only the end of the text.
- Notes such as "copied 5 chars" now show under typed text too (before only in an empty message box).
- A bare address in **bold** linked to itself plus the closing marks (`…/pull/1437**`): cmd-click, Copy Link and a
  click opened a 404. The marks come out before links are found, as they already did for drawing.

## 0.1.80 (2026-11-09): MCP servers for every model (`/mcp`)

- One list of MCP servers for every model: `/mcp add NAME URL` for a remote server, `/mcp add NAME COMMAND [ARGS]` for
  a local one, kept in `~/.config/tazuna/mcp.json` in Claude Code's format. `/mcp on` and `/mcp off` replace
  `/connectors` (0.1.79) and are remembered the same way; `--mcp` is `--connectors`' new name (the old one still works).
  `/mcp` alone lists the servers.
- Remote servers that ask for a login get one as tazuna itself: OAuth with dynamic client registration and PKCE, the
  browser for consent, a one-time listener on 127.0.0.1, tokens in `~/.config/tazuna/mcp-auth/NAME.json` (0600, written
  through a rename), refreshed when they run out. A token is tied to the server's URL: a name pointed at another address
  never sends it there, and `/mcp add` over a name drops its login. Logins go over https only (or http to this machine),
  and the authorization server's metadata must name itself. Atlassian's server (`https://mcp.atlassian.com/v1/mcp`)
  registers tazuna as a client. No claude.ai connector token is used: those stay with claude.ai and the `claude` CLI.
  `/mcp login NAME` logs in again.
- The own loop (DeepSeek, Mistral, GPT ...) had no MCP client; it has one now (stdio and streamable HTTP). It gets one
  `mcp` tool whose description names the servers' tools: a call with `tool` alone returns that tool's description and
  parameters, a call with `arguments` runs it. The tool list stays the same all session, so the provider's prompt cache
  holds. In the ask and edits modes every run asks first (a server's own read-only marks are not trusted), named as
  claude names it (`mcp__server__tool`), so "always" covers that one tool. Servers connect in parallel within 30 s each;
  a server that ended its session gets a new one. `/mcp on` in the middle of a conversation connects in place: the
  conversation goes on.
- On claude the user's servers come next to the claude.ai connectors, remote ones through `tazuna mcp-proxy NAME`
  (tazuna's login). `/mcp on` works in every profile now: the lean profiles take the connectors too and add ToolSearch,
  without which claude sends every MCP tool's full definition.
- A server of the user's that does not connect shows a notice (`MCP NAME: ...`); claude.ai connectors waiting for a login
  stay quiet. `${VAR}` and `${VAR:-default}` expand as in Claude Code. A mcp.json that does not parse is never written
  over: `/mcp` says why. On Windows a server starts directly (npx.cmd from PATH), with no shell reading its arguments.
- With MCP on, naming a ticket is enough: the model fetches it. `/jira` stays as the shortcut that needs no MCP.

| Measured (default off: no metric moves) | MCP off | MCP on |
|---|---|---|
| Lean profile, Haiku, input tokens per message (claude 2.1.319; DeepWiki, Atlassian, Slack, Claude Docs: 83 tools) | 3.2k | 8.8k |
| Own loop, the `mcp` tool for Atlassian's 41 tools (characters / 4) | 0 | ~400 |

- Checked by hand: DeepWiki's `read_wiki_structure` through the proxy on Haiku (lean profile) and on Opus (ToolSearch
  loaded it first), and through the `mcp` tool on the own loop (Mistral Small 2603, $0.0003), each with the right answer;
  Atlassian's discovery and client registration up to the browser step.
- An independent review before the release found 6 major and 14 minor issues (the ones above: "always" covering every
  server's tools, a token following a renamed server, parallel refreshes losing tokens, a broken mcp.json written over,
  no new session after a 404, minutes of waiting on a server that is down); all fixed but the last limit below.
- Limits: the tokens sit in files the agent's commands can read, as `/jira`'s API token does; the older SSE transport is
  not supported (a clear error); esc does not stop an MCP call in flight (it ends at 300 s); two sessions refreshing one
  server's rotating token at the same moment can force a new login.

## 0.1.79 (2026-11-09): `/connectors` inside a session

- `/connectors` turns the user's claude.ai connectors and MCP servers (Jira, Slack, Claude Docs) on or off without
  restarting tazuna, as `--connectors` does at start: claude restarts with them and resumes the conversation (one cache
  rebuild). The choice is remembered (`~/.local/share/tazuna/connectors`) for the next live sessions, so a plain `tazuna`
  keeps them; `--run` still takes only the flag, so benches don't change. Repo profiles only, as before: the lean profile
  and the own loop say so instead. Default unchanged (off); the cost when on is the ~4.6k tokens a call measured in 0.1.69.

## 0.1.78 (2026-11-09): a 1-hour prompt cache for boss mode

- Headless runs in boss mode (the default for `--run` on Opus) now write the prompt cache with a 1-hour lifetime; other
  headless runs keep 5 minutes (0.0.20), live sessions keep 1 hour. `--cache-ttl` still overrides.
- Why: two costs of the 5-minute cache that 0.0.20 could not see. (1) In boss mode the lead waits on its workers, often
  past 5 minutes: 106 of 316 recorded Opus medium runs lost the lead's cache at least once, 181 of 198 losses came after a
  gap of 300 s or more, and those re-writes were 48% of the lead's cache writes. (2) Claude Code's tools and system
  prompt are cached across sessions, but only as stock sends them: a 5-minute lifetime changes the ScheduleWakeup tool's
  text, so the first call wrote the whole ~19.7k prefix. Single Haiku calls (`bench/prefixprobe.py`), one flag at a time against stock `claude -p`:
  only `CLAUDE_CODE_PROMPT_CACHE_TTL=5m` dropped the first call's cache read to 0; tazuna's full flag set at 1 hour read
  13.4k.
- Re-pricing the 313 recorded runs (`bench/ttl_replay.py`, no API calls; 1-hour writes at 2x instead of 1.25x, the first call's 13.4k and the
  re-writes after waits of 5 to 60 minutes read at 0.1x; the workers' writes at 2x too):

| Set (Opus 5.5 medium) | Runs | 1h vs 5m | Runs cheaper with 1h |
|---|---|---|---|
| besc (boss, 0.1.45 baseline) | 12 | −3.2% | 10 |
| bhmed (boss, workers medium) | 20 | −2.6% | 14 |
| boss (0.0.49) | 12 | −20.9% | 12 |
| bpick (`--boss-pick`) | 20 | +5.4% | 13 |
| noboss | 8 | +3.1% | 2 |
| all 313 | 313 | −3.6% | |

- One live run on a one-line fix, boss mode, Opus 5.5 medium: the lead's first call read 13,316 tokens and wrote 6,290
  (before: 0 and 19,726); the run cost $0.084 against $0.142 on 0.1.76 (one run each, not a benchmark). No change to
  prompts, tools or routing.

## 0.1.77 (2026-11-08): copying on Windows and Linux, the plan line on a new install, `/model` for users without the bench, releases from any machine

- Copying (a drag over the transcript, `ctrl-y`) ran `pbcopy` everywhere: "copy failed: pbcopy: program not found" on
  Windows. Now the system's clipboard: pbcopy on macOS, the clipboard API on Windows (not clip.exe, which guesses the
  encoding and on Windows 11 got "Bush hid the facts", a lone "ä" and a byte-order mark wrong), wl-copy, xclip or xsel on
  Linux. Over SSH, or where none of them takes it, the terminal gets the text (OSC 52: "copied N chars (through the
  terminal)"). On Windows a drag only selects and ctrl+c copies, as everywhere else there; releasing a drag still copies
  on macOS and Linux (0.1.70).
- The Claude plan line (5h, 7d) came only from earlier sessions' readings, so a machine without one showed none (the
  Windows PC, a new install that had run only Mistral and SubRouter). A session that finds no reading takes one at the
  start (one short Haiku call through claude, as `/usage` does; not with ANTHROPIC_API_KEY set). Readings from `/usage`
  and the start now go into the recording, so the next session opens with them (they were shown, not kept).
- The built-in model list (`bench/routes.py ship`) holds SubRouter's whole picker list (29 more models) and Mistral's
  checked routes on Mistral's usual key variable, `MISTRAL_API_KEY`: a new install listed 4 SubRouter models and no
  Mistral, the bench's machines 34 rows. Routes on a private host (the PC's Strata) stay home, and so do the bench's
  scores. Built-in routes are never marked stale: `tazuna upgrade` renews them.
- `/model` greys out the models SubRouter does not let `SUBROUTER_API_KEY` use (its /v1/models, read at the start): a key
  limited to 18 models answered 403 for the rest. SubRouter's copies of the subscription's models ("claude-opus-5.5"
  beside "claude-opus-5-5") are gone: a pick of one ran Opus through SubRouter instead of the plan. A greyed row says what
  to do: the variable to set (it said `source ~/.subrouter-key`, a file only the bench's machines have), or the line to
  add to the trusted list and where that file is.
- Releases need no Mac: CI builds every platform when a version tag is pushed (the repo is public, so macOS runners cost
  nothing), and `./release.sh` only checks, tags and pushes, from any machine. New builds: macOS on Intel and Linux on
  ARM; Linux builds on Ubuntu 22.04, so they also run where glibc is older than 2.39. A pull request that touches the
  code runs the same builds and the Windows tests. One-line installers (`install.sh` for macOS and Linux, `install.ps1`
  for Windows, which also puts tazuna on the user PATH), and `tazuna update` as another name for `tazuna upgrade`.
  `tazuna upgrade` no longer says the repo is private when a release is missing.
- Binary size +42 KB (+0.7%: 6,127,616 to 6,170,112 bytes, Windows release builds of main and this change on one
  machine), 9 KB of it the longer built-in list. No change to prompts, tools or routing; tier0.sh not run (Windows).

## The DeepSeek Harness's speed was its provider, 2026-11-04 (bench only)

tazuna's own loop on DeepSeek's official API (the Harness's provider): deepseek-flash (V4.1 Flash 1017) at xhigh,
caddy-quoted-braces, two runs without and two with the model's reasoning sent back (`TAZUNA_SEND_REASONING`), 21:41
CET (off-peak price). tazuna 0.1.54 with the search-prompt fix. Spent ¥0.57 of the user's granted credit.

| Arm | Minutes | Calls | Uncached | Cached | Output | Cost | Hidden |
|---|---|---|---|---|---|---|---|
| DeepSeek Harness (3 runs, earlier) | 3.2-4.4 | 43-59 | 59-75k | 2.4-3.2M | 28-32k | $0.035-0.039 | 5/5 each |
| own loop, SubRouter route (0.1.51) | 5.5-8.8 | 56-73 | 168-484k | 1.8-2.9M | 25-41k | $0.005-0.006 | 5/5 each |
| own loop, official API | 3.0, 4.1 | 41, 29 | 72k, 79k | 1.1M, 0.8M | 14k, 17k | $0.023, $0.025 | 5/5 each |
| own loop, official API, reasoning back | 2.5, 3.4 | 22, 41 | 38k, 41k | 0.6M, 1.4M | 15k, 16k | $0.017, $0.020 | 5/5 each |

On the same provider the own loop is as fast as the Harness or faster, with fewer calls and half the tokens: the gap was
SubRouter's route (slower calls, 2-6x the uncached input, more calls), which in exchange costs a quarter. Reasoning sent
back halved the uncached input in two runs; four runs on one task are below the noise threshold, so it stays opt-in.
All runs at off-peak price (the Harness's 10:55-11:10 UTC): the own loop costs 35-55% less per run than the Harness.

## 0.1.76 (2026-11-08): releases, `tazuna upgrade`, `tazuna --version`

- Each version tag (`v0.1.76`) becomes a GitHub release: CI builds tazuna for macOS (Apple silicon), Linux (x86_64) and
  Windows (x86_64) and attaches the archives, with the version's CHANGELOG section as the notes
  (.github/workflows/release.yml). Until now tazuna came only as source to build.
- `tazuna upgrade` puts the newest release in place of the running binary: downloaded beside it, unpacked with tar, run
  with `--version` to check it says the new version, then renamed over the old one (on Windows the running binary moves
  aside first and goes on the next start). A source build under target/ is left alone unless `--force`. The repo is
  private, so it reaches GitHub with GH_TOKEN, GITHUB_TOKEN or the gh CLI's login.
- A live session says once a day when a newer release is out ("tazuna 0.1.77 is out (this is 0.1.76): `tazuna upgrade`
  installs it"), from a check cached in update-check.json, off the UI thread; `TAZUNA_NO_UPDATE_CHECK` turns it off.

## 0.1.75 (2026-11-08): a route can name its cached-input price; Mistral's real prices

- A route's price in routes.json may carry a third number, cached input per million; without it cached input stays a
  tenth of input. Mistral's own list (docs.mistral.ai/inference/pricing) has DeepSeek V4.1 Flash 1017 at $0.30 input,
  $0.007 cached (2.3%), $1.20 output: these reproduce the billed caddy run ($0.062 against $0.06), where a tenth would
  have overstated each cached token threefold. Our Mistral routes carry the list's prices (GLM 5.3 $1.40/$0.14/$4.40,
  GLM 5.3 Flash $0.15/$0.03/$0.50, Small 4 $0.15/$0.015/$0.60, Large 4 $0.70/$0.07/$2.10, Codestral $0.30/$0.03/$0.90;
  Medium 3.5 is not listed). GLM 5.2 left them: Mistral retired it on 2026-10-31.
- Same model on both Mistral keys: the canary on the Vibe-plan key and on the API key, DeepSeek 1017 at high: AIME 29/30
  and 28/30, MMLU-Pro 88 and 88; 49.0 tokens a line and the same 28-token hidden prompt on both.
- Bench: a second run of each Go task for tazuna on the Vibe-plan key, Sol judging five arms per task again (pool 5):

| Arm | Judge | Hidden | Minutes (median) | Calls (median) |
|---|---|---|---|---|
| Vibe CLI, max | 7.67 | 20/24 | 22 | 98 |
| Vibe CLI, high | 7.33 | 22/24 | 27 | 92 |
| tazuna, Mistral Vibe key (12 runs) | 6.67 | 38/48 | 11 | 82 |
| tazuna, SubRouter route | 6.33 | 18/24 | 23 | 74 |
| tazuna, Mistral API key (4 tasks, two cut at the cap) | 8.25 | 11/11 | 7 | 52 |

  With every task and two runs, Vibe CLI on the same hosting scores 0.7-1.0 above tazuna's loop, borderline at these run
  counts and coming from the hard tasks (k6 5/5 and 3/5, hugo-template 6/8 and 5/8 against Vibe's 7/8); tazuna stays
  2-3x faster on a third of the plan usage. 0.1.73's "Vibe's lead was the hosting" rested on the four easier tasks only.
- Bench tools: provsmoke.py reads Mistral's streamed content blocks (its four-call probe failed every call there).

## 0.1.74 (2026-11-07): DeepSeek on the user's Mistral Vibe plan

- A key made under Code > Vibe CLI on chat.mistral.ai bills the plan's Vibe Code usage, not the API credit, also when the
  client is not Vibe: tazuna's own loop on Mistral's API with such a key (one caddy run: 5/5, 3.7 min, 61 calls, 2.28M
  tokens, ~$0.12) moved the user's Vibe Code meter and left API usage unchanged. Billing follows the key (as in
  mistral-vibe issue #1055), and Mistral's docs say plans include "monthly usage that is shared across Studio, the API, and
  Vibe Code". tazuna sends its own client name, nothing of Vibe's.
- The model picker names a checked route on another host by that host (it said "SubRouter" for every route). Our setup
  has `deepseek-v4.1-flash-1017@mistral` on `MISTRAL_VIBE_API_KEY` (routes.json, api.mistral.ai on the trusted list);
  Mistral takes reasoning_effort none, low, high, xhigh and max (not medium), and each is its own level there (3 hard AIME
  problems x2: low 7.9k, high 12.4k, xhigh 14.0k, max 19.3k reasoning tokens, all 6/6; on SubRouter low to xhigh are one),
  so the route offers all five.
- Bench, the six Go tasks on the Vibe key (cap $1.00 a run), Sol judging five arms per task in one pool:

| Arm | Judge (6 tasks) | Judge (4 tasks all finished) | Hidden | Minutes (median) | Tokens a run | Usage, 6 runs |
|---|---|---|---|---|---|---|
| Vibe CLI, high | 6.67 | 6.75 | 22/24 | 27 | 7.6M | ~$3.3 of Vibe usage |
| Vibe CLI, max | 7.50 | 7.75 | 20/24 | 22 | 7.8M | ~$3.3 of Vibe usage |
| tazuna, SubRouter route | 7.00 | 8.25 | 18/24 | 23 | 5.0M | $0.09 |
| tazuna, Mistral API credit (4 runs) | - | 8.50 | 11/11 | 7 | 3.0M | API credit |
| tazuna, Mistral Vibe key | 6.67 | 7.25 | 20/24 | 9 | 4.4M | ~$1.2 of Vibe usage |

  On Mistral (either key) tazuna runs 2-3x faster than Vibe CLI or its own SubRouter route and uses about a third of the
  plan usage Vibe CLI does for the same tasks. Vibe key against API key on the four shared tasks, 7.25 against 8.50, comes
  almost all from terraform (1/3 against 3/3 hidden) at one run a task; the same runs judged in different pools moved up to
  1.2 (tazuna on SubRouter: 5.83, 6.33, 7.00), so differences under ~1 point are noise here.
- Bench tools: canary.py reads Mistral's streamed content blocks (a string-only join failed every answer and retried each
  three times: the first Mistral effort probe was lost).

## 0.1.73 (2026-11-07): the own loop reads Mistral's replies; tazuna on Mistral's DeepSeek beats Vibe on it

- Mistral's API returns a Chat Completions `content` as blocks (`[{"type": "thinking", ...}, {"type": "text", ...}]`);
  the own loop read only a string, so every reply was empty. Text and thinking now come from either form, streamed or
  not. Mistral's DeepSeek 1017 thinks only when asked (no `reasoning_effort`: 0 reasoning tokens).
- Bench, same evening as 0.1.72's round: tazuna 0.1.73's own loop on Mistral's API (DeepSeek V4.1 Flash 1017 at high,
  the hosting Vibe used), Sol judging all four arms together per task. Two Mistral runs (hugo-template-return, k6) stopped
  at the $0.60 cap a run, so the four tasks every arm finished:

| Arm (caddy, hugo-section, prometheus, terraform) | Judge | Hidden | Minutes (median) |
|---|---|---|---|
| tazuna own loop, Mistral API | 8.00 | 11/11 | 7 |
| Vibe CLI, max | 7.50 | 10/11 | 21 |
| tazuna own loop, SubRouter route | 7.25 | 9/11 | 18 |
| Vibe CLI, high | 7.00 | 10/11 | 27 |

  Vibe's lead over tazuna on SubRouter (0.1.72) was the hosting: on the same hosting tazuna's loop scores higher, passes
  every hidden test and runs 2-8x faster with about half the calls. One run a task, four tasks, the two largest missing.
  Mistral's API costs ~$0.055 per M tokens at this mix (caddy: $0.06 billed, 1.42M tokens), 6-18x SubRouter's route, so
  $0.06-0.35 a task.

## 0.1.72 (2026-11-07): built-in DeepSeek route bangai, lingai, kriora; Vibe CLI against tazuna (bench)

- The DeepSeek 1017 route (built in, and our route key) is bangai, lingai, kriora. Dropped: x-loop (AIME 20/30 that
  evening, read as another model at 16:57) and a6aa (its content filter refused two of six bench tasks at their first
  call, after refusing a question on 11-05; SubRouter does not pass a refusal on). The gauge found every provider
  serving another model at least once in two days (tokens a line 36.5 or 56 against 49; the same 56 and hidden prompt on
  ydjs-ai and x-loop at once); those rounds also ran long: 7-11k output tokens a solved AIME problem against 3-4k.
- Bench: Mistral's Vibe CLI 3.1 (stock, headless, the user's EDU plan, only its own four skills: it also loads
  ~/.agents/skills) with DeepSeek V4.1 Flash 1017 hosted by Mistral, against tazuna 0.1.71's own loop on the SubRouter
  route, the six Go tasks, one run each, Sol judging each task's pool (three tasks rejudged in a pool of their own after
  tazuna's reruns: a6aa refused two, k6 timed out at 60 minutes on a6aa's route).

| Arm | Judge | Hidden | Minutes (median) | Calls (median) | Uncached + cached a run | Cost a run |
|---|---|---|---|---|---|---|
| Vibe, high | 7.00 | 22/24 | 27 | 92 | 1.37M + 6.2M | ~$0.55 of plan usage (~$6 for 11 runs) |
| Vibe, max | 7.17 | 20/24 | 22 | 98 | 1.29M + 6.5M | similar |
| tazuna own loop, SubRouter, high | 6.33 | 18/24 | 23 | 74 | 0.27M + 4.7M | $0.015 |

  Vibe +0.67 judge (inside the 0.75 noise threshold, at half its run count) and 4 more hidden tests; max no better than
  high. Harness and provider differ at once: tazuna on a provider that serves the real model every round (OpenScale,
  1.7 s to first token, 195 tok/s, AIME 29/30; or Mistral's API) would tell which.
- Two flat-price providers checked the same evening, both the real model: Experiential Labs (free tier: AIME 30/30,
  MMLU 88, 2.5 s, 116 tok/s, 99% cached) and OpenScale (pay-as-you-go test credit: 29/30, 87, 1.7 s, 195 tok/s, 95%).
  At SubRouter's $0.003-0.0095 per M tokens, a $20-29 plan breaks even only past 2-10 billion tokens a month.

## 0.1.71 (2026-11-06): one SubRouter key for every model

- Other users bring one SubRouter key, not a key per model and provider. A key holds a provider list per model
  (`subrouter_model_providers`), and SubRouter keeps each model's calls on its list: a test key with DeepSeek 1017 only
  on lingai and Sol only on bangai sent 6/6 calls of each there, also on a key open to every model, where a third model
  without a list still answered (bench/onekey.py, under $0.01). The key's flat provider field, filled, limits every model
  to those providers (a third model got 503 on every call), so tazuna never fills it.
- The checked routes are built into tazuna (src/routes.json, from `bench/routes.py ship`): without our bench's
  routes.json, `/model` offers them on `SUBROUTER_API_KEY`, noting where to set their providers.
- `tazuna subrouter` prints each model's checked providers and where to set them on the key; `--apply` sets them itself
  with the account's access token (~/.subrouter-account), on the key in SUBROUTER_API_KEY: lists for other models stay,
  the flat field and model limits stay, and shared pools are allowed when a list names one. Checked on a throwaway key.
- Bench: `routes.py tiers` picks DeepSeek's providers from the gauge: up to 4 of the cheapest a call (list price weighed
  by cache share: lingai at 99% cached costs a quarter of stableai at 33% for a higher list price) among those that passed
  every check, plus up to 2 proven ones (every call answered, 60%+ cached, 100+ tokens a second) at up to 3x the lowest
  list price, for when the cheap ones fail. Today: kriora, ydjs-ai, lingai, then bangai, x-loop; not applied until the
  canary has measured kriora and ydjs-ai.

## 0.1.70 (2026-11-06): a drag copies on release

- Selected text was copied only on ⌘C or ctrl+c (0.1.33). ⌘C never reached tazuna: the terminal keeps it for its own
  copy, which has nothing selected while tazuna holds the mouse. ctrl+c worked but reads as quit on a Mac. Releasing a
  drag now copies what it covers ("copied N chars" in the composer for a moment, nothing for blank cells, nothing in the
  transcript), and the highlight stays until the next key or click; ctrl+c on it copies again instead of quitting.

## 0.1.69 (2026-11-06): `--connectors`; the cost after `/resume` adds up

- `--connectors` (repo profile) lets the user's claude.ai connectors and MCP servers in (Jira, Slack, Claude Docs), without
  the rest of `~/.claude` that `--user-settings` brings (plugins, hooks, memory). tazuna kept them out with
  `--strict-mcp-config` since 0.0.11, when they cost ~42k tokens a turn; Claude Code now sends only their tool names until
  one is used. Measured (Haiku, claude 2.1.319, a task of two calls): 22.2k tokens a call without, 26.8k with, the
  connectors arriving from the second call on (Atlassian 41 tools, Slack 27, Claude Docs 5, 8 more waiting for a login).
  Off by default: ~4.6k more tokens a call, cached after the first. `--settings` with `disabledMcpServers` did not narrow
  the set to one connector.
- `/resume` replays a conversation's earlier recordings without the notices between them, so each recording's claude
  process, whose reported cost starts again at $0, read as a stopped turn: its tokens were priced at list rates ($51.50
  shown where claude reported $46.22), and a slash command, which uses no tokens, then showed that process's own figure
  ($55.63, then $17.98 after `/mcp`). Each replayed part now closes its process's cost.

## 0.1.68 (2026-11-06): `/jira`'s marks carry a random tag

- A comment could write `[end of ABC-1]` and a "My request:" line after it, which read as the user's own words past
  the ticket's end. Both marks now carry a tag drawn at random for each fetch (8 hex digits), and the opening mark says
  the data runs up to the end mark with the same tag (security review).

## 0.1.67 (2026-11-06): `/jira` puts a ticket in the message

- `/jira ABC-123 [what to do]` (or a ticket's /browse/ link) fetches the ticket through Jira's REST API and sends its
  text as the message: summary, type, status, assignee, labels, parent, subtasks, links, description and comments, up
  to 20,000 characters, then the request. tazuna fetches it itself, so it works for every model (the own loop has no
  MCP client) and costs no tokens until used; Atlassian's MCP server would put ~40 tool names in every Claude turn
  and needs an admin to allow API tokens. The token sits in `~/.atlassian-token` (`url=`, `email=`, `token=`), not in
  the environment the agent's commands see; `./jira-login.sh` writes it and checks the login. Reads only.
  Anyone who can comment wrote part of the ticket, and the default mode runs commands without asking: the text goes
  between marks that call it data about the task, not instructions, and the request follows as "My request: ..."
  (security review). Checked on the company site: T-1181 in 0.4 s, a missing key named as such.

## 0.1.66 (2026-11-06): the running cost at the model's own prices; DeepSeek's real effort levels

- While a turn ran, the cost on screen was its tokens at Claude's list prices ($4/M input, $20/M output); only the
  turn's end put the provider's figure in. A Luna turn read ~$3 while it ran and $0.007 when it ended. The own loop now
  tells the session its model's prices when it starts, and the running cost uses them.
- The model picker offers a checked route only the effort levels that differ (it offered all five and named the
  distinct ones in a note). DeepSeek V4.1 Flash 1017, measured on znu and a6aa with three hard AIME problems three times
  each (`none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max` first once each): off (sent as `none`: ~2.6k tokens,
  1/3 right), high (low, medium, high and xhigh alike: medians 6-13k, overlapping), max (~19k). Its levels are now off,
  high and max.

## 0.1.65 (2026-11-06): the diff view is a file list; long rows and notices unfold

- `/diff` and a click on the files panel open a list of the changed files: path, `+added −removed`, a bar of their
  size, "gone" for one no longer on disk; the row under the mouse lights up, a click or enter opens the file in the
  editor at its first change. The diff text beside it ran off the modal and could not be scrolled sideways.
- A tool's call list cuts a long row to the modal's width with "…"; a click unfolds its whole text under it (the full
  command, the URL), dimmed. Sideways scrolling also on shift+wheel (VS Code's terminal sends no sideways wheel).
- A notice longer than 160 characters (a provider's error) shows its start and opens in full on a click; a known
  provider refusal is said in plain words first ("the provider's content filter refused this message ...") instead of
  the raw Chinese error, which was cut at 100 characters with no way to read the rest.

## 0.1.64 (2026-11-05): fetched pages by title; lists scroll sideways and close like modals

- A fetch call shows its page's title (fetch now puts it in its result's first line), or the URL's host and path for
  an API, instead of its raw `{"url": ...}`; in a tool's call list the label is a link that opens the page.
- A call list scrolls sideways (←/→, h/l, home, or the wheel's sideways motion): long rows ran off the modal.
- A list closes with esc or a click outside it; a click inside stays (it closed on any click, so clicking a row
  dismissed what one was reading).

## 0.1.63 (2026-11-05): the own loop can fetch the web

A `fetch` tool for the own loop (Claude has its own WebFetch): an http(s) URL in, its text out: a page's readable text
(the `<main>` or `<article>` part when marked, scripts, styles and tags out), JSON and plain text as they are, up to
20,000 characters, marked as web content to use as data, not instructions. Luna had fetched crypto prices with curl in
bash earlier in a session, then in a later turn looked for a web tool, found none and said it had no web access. The
proxy from the environment applies (the bench's blocking proxy still stops runs from fetching a task's fix). From a
security review of the first cut: it asks wherever bash asks (ask and edits modes: a page's injected text could make
it send data out), refuses hosts that resolve to this machine or a private network (loopback, private ranges,
link-local incl. cloud metadata, CGNAT, unique-local) and checks every redirect target the same way, and reads HTML
with ASCII-only lowercasing (lowercasing some non-ASCII letters changes their length and made slicing panic). DNS
rebinding between the check and the request is not caught. Cost: its definition, ~70 tokens a call, read from cache
after the first.

## 0.1.62 (2026-11-05): the own loop names its model, falls back within its route, and says why a turn failed

- The own loop's prompt starts with the model's name ("You are deepseek-v4.1-flash-1017, run by tazuna through
  subrouter.ai...", `TAZUNA_NO_IDENTITY` leaves it out). Under the application repo's CLAUDE.md ("This file provides
  guidance to Claude Code") DeepSeek answered "I'm Claude, made by Anthropic"; with the line it names itself. Without
  it, three tries each with that CLAUDE.md as the system prompt: znu "I'm Claude" 3/3, lingai (`@fast`) "I'm ChatGPT"
  3/3. Both serve DeepSeek's tokenizer, but lingai's calls carry ~30 more hidden tokens than znu's: about the length of
  a relay's default "You are ChatGPT, a large language model trained by OpenAI." The six-task A/B for side effects was
  stopped at the user's call after 4 of 12 runs (caddy and hugo-section-slug: same hidden tests, similar calls).
- A live own-loop session on a checked route gets the route's other providers as fallbacks (`TAZUNA_ROUTES`, each with
  its pinned key): SubRouter keeps a route's calls on one provider and does not forward a refusal. a6aa's content filter
  refused "when were you developed" twice (HTTP 403 `content_policy_violation`, also with no tazuna prompt at all) while
  znu in the same route answered; the session just failed.
- A failed turn shows why in the transcript (the result carried the reason, only "Failed" showed); known refusals in
  plain words.

DeepSeek's route is znu with a6aa as fallback now (stableai out: SubRouter sent it all 742 calls of a test round and it
cached 30%, 0-33% in the gauge rounds, against 99% for both).

## Grok 4.7 and Astra providers by tokenizer, 2026-11-05 (bench only)

The tokenizer slope (tokens a line of distinct text; `slope-grok-1105.txt`, `slope-astra-1105.txt`), after a user's
Grok 4.7 on a6aa described itself as "running on the current Grok codebase in this environment" (self-descriptions
prove nothing). Grok 4.7: xAI's own subscription pools 45.0 a line (with a ~1,240-token hidden prompt), miletechx,
kriora and relai 47.0 (hidden ~1,350, ~200, ~200), a6aa mixed (one call at 297 like kriora, one at 1,819 like
miletechx: two backends, both Grok-like); laoliu, stableai, quqiai timed out. Nothing points at another model; the
4% between xAI's pools and the API providers is under the 10% line. GPT-6 Astra: humanai and relai 43.0 (the GPT
tokenizer, with the 4.4k hidden prompt seen on Sol), model-share mixed, fxpayback 58.0 again: the same other model it
sells as Sol. Five Astra providers did not answer (403, 503, 524).

## 0.1.61 (2026-11-05): tazuna opens outside a git repo, in ask mode

A live session outside git refused to start ("not inside a git repo ... pass --allow-non-git"), a rule from the first
version: tazuna's default mode edits without asking, and git was the review and the undo. It now starts in ask mode
there (every edit asks first, as Claude Code does) and says why; shift-tab changes the mode, `--allow-non-git` keeps the
chosen one. Headless `--run` still needs git or the flag: nobody is there to answer.

## Sol and Luna against their public and first-party numbers, 2026-11-05 (bench only)

**Sol on HLE** (`canary_hle.py`, 100 of the 400 questions, xhigh, Luna judging): xcgx 45/100 (95%: 36-55%), fxpayback
29/100 (21-39%, 11 unanswered or ungraded) while writing ~3.6x the output tokens a question (median 5.7k against 1.6k).
Artificial Analysis lists Sol xhigh at 52.6%; our setup measured Sol at 41.5% on 200 questions on 2026-11-01, so xcgx is
Sol as we measure it and fxpayback is not: most likely a weaker model sold as Sol, which its price ($0.005/M input,
a twelfth of the OpenAI pools) also suggests. The easier canary (AIME 26/30) did not show it. Sol providers need the
HLE check before use.

Not chance: on the same 100 questions xcgx was right where fxpayback was wrong 19 times, the other way round 3 times
(exact McNemar p = 0.0009; on the 88 both answered, 15 against 3, p = 0.0075). And not Sol's tokenizer
(`fingerprint.py`): the same text costs fxpayback 56.8 tokens a copy against 42.0 on the OpenAI Pro 50 pool (+35%,
growing with the text, so a different tokenizer, not added text), and 6218 Responses input tokens against 4441 on xcgx,
Pro 50 and Pro 52 alike. A model's tokenizer is fixed, so fxpayback serves another model under Sol's name. (xcgx's Chat
route bills ~4.4k hidden tokens a call: a wrapper's prompt.)

The tokenizer by its slope (`slope-sol-1105.txt`: 2 and 10 distinct lines, tokens a line, so hidden prompts cancel): 43.0
a line on the OpenAI Pro 50, Pro 52 and Plus 51 pools (no hidden prompt), on kriora, a6aa, tokenx, lingai and humanai
(each with a ~4,400-token hidden prompt a call, billed as input), and on xcgx and cheaprouter for small calls (their
calls land on backends with and without that prompt); 58.0 on fxpayback alone. Every provider but fxpayback serves
Sol's tokenizer.

Since then: `routes.py refresh` measures every passing provider's tokens a line and leaves out one more than 10% off
most providers' (it dropped fxpayback in a test, kept the others, and names a hidden prompt over 1,000 tokens). Sol's
route is now xcgx with the OpenAI Pro 50 and Pro 52 pools (it was kriora and the pools): xcgx is Sol by tokenizer, HLE
and canary and had the top caddy mark with the fewest calls. A slip of mine: the probe keys were named by provider
only, so each new model's probe re-pointed the DeepSeek gauge's keys (kriora and a6aa answered Sol requests 403); keys
are named by model and provider now.

**Luna as OpenAI serves it** (`canary.py codex`: the canary through the official Codex CLI on the user's ChatGPT plan,
its own bench login): AIME 28/30, MMLU-Pro 88, against 27-29/30 and 87-89 on SubRouter's kriora, Pro 52 and Plus 51:
SubRouter's Luna is the real one. Codex itself on caddy (`codex@gpt-6-luna:xhigh`): 5/5, 4.0 min, 44 actions, Sol mark 8
against 7-9 for Luna through tazuna (`judge.luna4.sol.jsonl`).

## 0.1.60 (2026-11-05): a file that is gone does not open as an empty one

A changed file whose folder no longer exists (an agent's temporary git worktree, removed after its commit) opened in the
editor as a new, empty file at the old path, which read as "the agent wrote nothing". It now stays closed with a note
that it is gone, and the diff view marks it "gone"; its diff (what the agent wrote) still shows.

## GPT-6.1 Sol on SubRouter's providers, smoke test, 2026-11-05 (bench only)

Eleven providers probed on the Responses route at xhigh (`sol-probe-1105.jsonl`; `provsmoke.py` learned
`PROVSMOKE_API=responses`): all answered, first token 2.2 s (fxpayback, the cheapest at $0.005/M input) to 15.5 s. One
caddy run each on eight (`realwork/sol2.sh`, tazuna 0.1.55; fxpayback again on 0.1.58 after its `status` refusal), judged
by Sol with the Luna and DeepSeek caddy runs in one pool (`judge.three.sol.jsonl`; Sol judging Sol: read the Sol marks
with that in mind), the canary on three. $0.177 in all.

| Sol via | first token | caddy min | calls | cost | Sol mark | AIME | MMLU-Pro |
|---|---|---|---|---|---|---|---|
| kriora | 5.7 s | 3.3 | 29 | $0.021 | 7 | | |
| OpenAI Pro 50 | 7.5 s | 5.0 | 28 | $0.013 | 10 | 46 of 55 answered | (75 of 130 calls 503) |
| a6aa | 12.1 s | 5.2 | 32 | $0.008 | 8 | | |
| xcgx | 9.5 s | 6.5 | 25 | $0.014 | 10 | 28/30 | 88 |
| fxpayback (0.1.58) | 2.2 s | 6.8 | 40 | $0.004 | 10 | 26/30 | 87 |
| tokenx | 12.9 s | 11.8 | 37 | $0.042 | 9 | | |
| OpenAI Pro 52 | 13.7 s | 16.8 | 37 | $0.014 | 9 | | |
| cheaprouter | 7.2 s | 24.9 | 42 | $0.039 | 9 | | |

In the same pool DeepSeek averaged 8.9 (17 runs) and Luna 9.0 (3): on caddy the three models are level. Per run, Sol on
fxpayback costs about what DeepSeek on znu or o2oai does ($0.0025-0.004); Sol's shared pools are fast only when up (Pro
50 refused most canary calls). The harder-task comparisons with an Opus judge still favour DeepSeek (Sol 6.50 vs 7.00,
2026-11-01; Luna 4.88 vs 6.25, 2026-10-31). Candidates for a six-task round with an Opus judge after the weekly reset:
Sol on fxpayback and xcgx, Luna on kriora, against DeepSeek on znu / o2oai.

## 0.1.59 (2026-11-05): selecting text works like in a terminal; modals and clickable panels look it

- A drag past the transcript's top or bottom edge scrolls it (a line every 40 ms) and the selection grows with it.
- The selection stays on its text when the transcript scrolls (wheel, a drag at the edge, new output): it holds
  transcript lines, not screen rows. Before, a scroll moved the highlight onto whatever text was in those rows.
- cmd-c / ctrl-c copies everything selected, on screen or not; before, only what was visible.
- Behind any modal (a tool's calls, the model calls, diffs, tasks, rewind, sessions, models) the screen fades to the
  border colour, so the modal reads on its own (a terminal cannot blur).
- The clickable side panels show it: under the mouse the tokens and files panels take the accent border, a tool row
  gets a background, and the pointer turns into a hand. The hover readout of a call is set like the line under it
  (numbers bright, words faint), and the model-call list drops its cache-write column (the same numbers as "new in").

## 0.1.58 (2026-11-05): the own loop sends Responses items back without `status`

A Sol run on fxpayback (SubRouter's cheapest Sol provider) stopped at its 40th history item: 400 "Unknown parameter:
'input[40].status'". The model's output items now go back without the `status` field the API reports on them; OpenAI's
own API takes them either way. No metric change on the routes measured before.

## GPT-6 Luna on SubRouter's providers, smoke test, 2026-11-05 (bench only)

Six providers probed at xhigh (`luna-probe-1105.jsonl`): OpenAI Pro 50 and foxrouter answered 503; xcgx serves Luna
only without tools (it turns a Responses call with tools and a reasoning effort into a Chat call and refuses it: 400);
kriora, Pro 52 and Plus 51 work. Each of those three: the canary (30 AIME + 100 MMLU-Pro, xhigh) and one caddy run in
the own loop (`realwork/luna.sh`, `luna2.sh`, tazuna 0.1.55), judged by Sol in one pool with the 17 DeepSeek caddy runs
of 2026-11-04 (`judge.luna.sol.jsonl`). $0.019 in all.

| Luna via | first token | AIME | MMLU-Pro | caddy min | calls | out | Sol |
|---|---|---|---|---|---|---|---|
| kriora | 4.3 s | 29/30 | 89 | 3.8 | 18 | 3k | 8.0 |
| OpenAI Pro 52 | 13.6 s | 27/30 | 87 | 15.2 | 35 | 13k | 9.0 |
| OpenAI Plus 51 | 14.4 s | 27/30 | 87 | 15.5 | 36 | 12k | 8.0 |

In the same pool DeepSeek scored 9.0 on its official API and on o2oai, stableai, znu, getapi and model-share, 6-8 on
the rest (the pool rescored some DeepSeek runs a point or three from the provider pool the night before: one pass of
Sol moves that much). On this task and these checks Luna equals DeepSeek: the same canary marks (DeepSeek's good providers
26-30 and 86-90), the same caddy marks, and on kriora the fewest calls of any run (18). The shared pools are 4x slower
(14 s to the first token). Not a switch: caddy is easy, Sol is Luna's own family (a GPT judge), and on four harder
tasks with Opus judging Luna lost to DeepSeek 4.88 to 6.25 (2026-10-31). Luna on kriora is worth the six tasks with an
Opus judge.

## 0.1.57 (2026-11-05): the cockpit's side panels say more and open up

- **files**: lists every file the conversation wrote. Before, a file committed during the conversation (or written
  outside the repo) only showed as "no changes in the repo · 5 files written outside it", cut off, with nothing to open.
  Those files now get the agent's own diff (an edit's old text removed, its new text added; a write's content added), so
  a click on the panel opens all of them, git's and these, in the diff view; enter or a click opens one in the editor.
- **tools**: each tool's total and average time a call (`Agent ×14 ✓ 30.7m ⌀2.2m`). A click on a row lists that tool's
  calls: number, how long each took, how it ended, what it did; the title has the total, the average and the longest.
- **tokens**: the bar chart of output per model call has a y axis (its tallest bar's value, and 0) and says which calls
  it shows (`#12–40`). The mouse over a bar names that call (output, time to first token, tokens a second) and colours
  it; a click lists every model call with its new and cached input, cache writes, output, first token and speed.

## 0.1.56 (2026-11-05): a short command runs; long prompts open

- `/res` and enter runs `/resume`, the first suggestion under the input, as in Claude Code. Before, tazuna stopped with
  "no command /res: did you mean /resume?" and sent nothing. A full command name is never swapped for a longer one.
- A prompt longer than eight lines ("… 17 more lines") opens in full on a click, like tool calls, and with ctrl+o for
  every block; the line now says "click to show".

## Search tools after the prompt fix, o2oai on six tasks: stopped, 2026-11-05 (bench only)

`realwork/ts2.sh` (route stableai + znu with and without `--search-tools`, o2oai pinned; six tasks x two runs, tazuna
0.1.55) started 10:25 CET and was stopped by hand at 10:46: the providers cached 8-14% of the input (stableai 2.2M of
15.4M prompt tokens, o2oai 0.9M of 10.5M) against 90% in the route check at 00:30 and ~95% on o2oai's caddy run at 23:05
the night before, so runs cost 5-8x the estimate (a list-price run of hugo-template-return: $0.070). $0.35 spent for five
finished runs; no result. Next try in the evening, behind a cache check (provsmoke.py on the arm's providers first).

## GPT-6.1 Sol as a stand-in for the Opus judge, 2026-11-05 (bench only)

Four pools Opus 5.5 xhigh had judged (DeepSeek providers, Kiro, Sonnet lead / Opus low, boss test scope: tasks/, 114
runs) judged again by GPT-6.1 Sol xhigh through SubRouter, same calls and shuffles (`realwork/solcal.sh`, compared with
`realwork/solcmp.py`). Then the caddy runs of the 13 SubRouter providers and DeepSeek's API, Sol only. $0.095 in all,
no Claude usage. One Sol call hung for 20 minutes without an answer (the first pool's k6 task, one candidate): restarted
without it.

| Pool | Runs | Opus mean | Sol mean | Pearson r | Decided pairs in the same order | Arm order |
|---|---|---|---|---|---|---|
| DeepSeek providers | 21 | 7.05 | 7.52 | 0.89 | 31 of 31 | same |
| Kiro vs tazuna | 34 | 6.28 | 7.15 | 0.76 | 44 of 56 | same (Kiro Opus 7.04/7.83, tazuna 6.83/7.33, Kiro Haiku 4.88/6.08) |
| Sonnet lead, Opus low | 35 | 6.20 | 6.63 | 0.87 | 57 of 58 | same (7.54/7.92, 5.79/6.42, 5.08/5.42) |
| boss test scope | 24 | 6.77 | 7.42 | 0.53 | 23 of 24 | Opus 6.92 vs 6.62 (noise), Sol 7.42 each |
| all | 114 | | +0.61 | 0.80 | 155 of 169 (92%) | |

Every decision these pools carried comes out the same under Sol: Sol can judge relative comparisons instead of Opus,
at about $0.02 a six-task pool and none of the weekly limit. Its scores run ~0.6 higher (more at the low end), so one
comparison keeps one judge.

The provider caddy runs (Sol): 9.0 for DeepSeek's API (three of four runs), o2oai, stableai, bangai, getapi, tokenx,
lingai, a6aa, kriora and model-share; 8.0 for znu, x-loop, tokenus-net, ydjs-ai and one API run. No provider writes worse
code on this task (every run passed the hidden tests); providers differ in time, calls and caching, not quality here.

## SubRouter's DeepSeek providers, smoke test, 2026-11-04 (bench only)

DeepSeek V4.1 Flash 1017 at xhigh through 17 of SubRouter's 28 providers (the cheapest by listed price, without
Cybersol), one pinned key each (`tazuna-route-smoke-<slug>`). First `bench/provsmoke.py`: four growing streamed calls
per provider (~15k tokens of context, a bash tool), all at once: time to first token, output tokens a second, cached
share of the warm calls, reasoning tokens. quqiai (404), manxueai (503) and kiyara (500) answered nothing. Then one
caddy-quoted-braces run per remaining provider (`realwork/provsmoke.sh`, tazuna 0.1.54 frozen, seven at a time). One run
each: a screen, not a ranking. Spent $0.15 in all.

```
provider      ttft  tok/s cache  reas |   min calls s/call uncached   out tests  billed
o2oai         2.56  198.8   66%  1380 |   5.0    29   10.4      58k   24k 5/5   $0.0032
stableai      3.58  172.1   66%   317 |   5.2    31   10.1     732k   24k 5/5   $0.0114
znu           2.76  159.7   99%   536 |   6.7    38   10.6      55k   27k 5/5   $0.0025
x-loop        3.04 196.15   66%  1110 |   7.4    34   13.0      62k   36k 5/5   $0.0049
bangai        2.63 158.45   97%   629 |   7.4    61    7.3     337k   23k 5/5   $0.0102
getapi        2.77 136.25   99%  1077 |   8.0    44   10.9     104k   32k 5/5   $0.0072
tokenx        2.51 180.65   66%   566 |   9.3    40   14.0      68k   33k 5/5   $0.0072
lingai        3.57 144.55   99%   739 |   9.8    52   11.3     221k   33k 5/5   $0.0100
a6aa          2.62 159.15   65%     0 |  11.6    74    9.4     739k   30k 5/5   $0.0108
tokenus-net   3.32 1063.6   20%  1082 |  11.7    53   13.3    1834k   69k 5/5   $0.0434
ydjs-ai       4.83  230.5    2%   165 |  22.9    82   16.8    1180k   27k 5/5   $0.0240
kriora         2.5  177.7   75%     0 |  23.5   111   12.7     881k   47k 5/5   $0.0126
model-share   4.21 141.35   99%   650 |  33.3    70   28.5      58k   33k 5/5   $0.0055
relai         4.23  133.9   99%  1792 | failed mid-run, billed $0.0010
billed total 0.154
```

(probe: ttft and tok/s are medians of four calls, cache the warm calls' cached share, reas the reasoning tokens of all
four; run: minutes, model calls, uncached input, output, hidden tests, billed by SubRouter for probe and run.)
DeepSeek's own API on the same task: 2.5-4.1 minutes, 22-41 calls, 38-79k uncached, about 5 s a call, $0.017-0.025.

- Every provider is about twice as slow per call as DeepSeek's own API (7-14 s, model-share 28 s), with similar first
  tokens (2.5-4.8 s) and generation speed in the probe (130-230 tok/s; tokenus-net's 1,064 is a buffered burst).
- Calls make the difference between providers. Kriora and a6aa returned no reasoning at all at xhigh and took the most
  calls (111, 74), the pattern bob-team showed on 2026-11-04 (twice the official API's calls).
- Poor caching makes a provider slow and dear: ydjs-ai (2% cached) and tokenus-net (20%) cost 10-17x znu.
- Best of this screen: o2oai (5.0 min, 29 calls, $0.003), znu (6.7 min, 38 calls, 99% cached, $0.0025), stableai
  (5.2 min, but 732k uncached), x-loop (7.4 min, $0.005). relai dropped out mid-run (503 "no available channel"), as
  bob-team did earlier the same day: the route's only provider is gone from the list.

## 0.1.55 (2026-11-04): the own loop sends DeepSeek its earlier reasoning on DeepSeek's own API

On `https://api.deepseek.com` the model's earlier reasoning now goes back with the history by default (elsewhere still
only with `TAZUNA_SEND_REASONING`: some providers keep and bill it, one run went past its context limit, 0.1.0). Measured
in the next section, four tasks with both arms:

| | Judge | Minutes | Calls | Uncached | Cost |
|---|---|---|---|---|---|
| reasoning dropped (0.1.54) | 7.25 | 6.4 | 42 | 102k | $0.033 |
| reasoning sent back (0.1.55) | 7.12 | 6.5 | 48 | 56k | $0.029 |

Less uncached input on all four tasks, lower cost on three; judge and time within noise. Better on one metric and worse
on none, so it is the default where it was measured.

## DeepSeek's official API against SubRouter's route, judged, 2026-11-04 (bench only)

Follow-up on the section below: the other five tasks of tasks/ on the official API, one run per arm, 22:14 CET
(off-peak). The balance guard stopped the round at ¥3.25 spent (¥0.33 of the granted credit left): k6-run-once in both
arms and hugo-template-return with reasoning back were killed in flight. Judge: Opus 5.5 xhigh, one call per task with
every arm's diffs side by side (6 calls, 2% of the 5h window); SubRouter's runs are the baseline arm of 2026-11-04
(0.1.51, own-loop code identical to 0.1.54). Averages of per-task means.

| Arm | Tasks | Judge | Minutes | Calls | Uncached | Cost |
|---|---|---|---|---|---|---|
| SubRouter route | 4 | 7.00 | 16.7 | 92 | 597k | $0.015 |
| official API | 4 | 7.25 | 6.4 | 42 | 102k | $0.033 |
| official API, reasoning back | 4 | 7.12 | 6.5 | 48 | 56k | $0.029 |
| SubRouter route | 5 | 6.60 | 20.1 | 105 | 844k | $0.020 |
| official API | 5 | 6.60 | 8.4 | 51 | 120k | $0.042 |

(4 tasks: caddy-quoted-braces, hugo-section-slug, prometheus-duration-parens, terraform-import-foreach; 5 adds
hugo-template-return, where both arms broke the package suite.) Same quality (differences far inside ±0.75), the
official API 2.5x faster with half the calls at twice the cost. Per call both take about 9-11 s: the time goes into
SubRouter's extra calls, with the same model name and the same prompt, so the route behaves like a different serving of
the model. Reasoning sent back: same score and time, 45% less uncached input (every task), 12% less cost: default on DeepSeek's
own API from 0.1.55.
On the caddy task the DeepSeek Harness scored 8.5, the own loop 8.0 and 8.5 (reasoning back).

## The DeepSeek Harness's levers in the own loop, 2026-11-04 (bench only)

DeepSeek V4.1 Flash 1017 (xhigh) through SubRouter's route, tasks/ (six Go tasks), 0.1.51, three arms run together from
13:42: baseline, `--search-tools` (grep and glob tools, bash told not to search or read), and both plus `--batch-own`. The
route's only provider (bob-team) dropped out at 16:02 ("no available channel"): six second runs failed and four were
stopped; 26 valid runs, every task in every arm at least once. Averages of per-task means; no judge (hidden tests only).

| Arm | Minutes | Calls | Uncached | Cached | Output | Cost | Hidden |
|---|---|---|---|---|---|---|---|
| baseline | 22.8 | 108 | 838k | 8.0M | 85k | $0.021 | 33/39 |
| search tools | 19.9 | 103 | 848k | 7.1M | 77k | $0.020 | 30/39 |
| search tools + few calls | 27.8 | 132 | 925k | 11.5M | 109k | $0.027 | 27/31 |

The tools save 13% of the time and 5% of the calls, inside run-to-run noise, with three fewer hidden tests; the
few-calls rule makes runs longer (+22% calls). Neither explains the Harness's two-times speed: both stay opt-in. SubRouter
spend today: $0.99 (company tickets $0.46, this $0.53).

One flaw in this test: the system prompt still said "Search with grep -rn in bash" while `--search-tools` was on, so
the tools arm got two contradicting instructions. Fixed after the test (the prompt now names the grep and glob tools when
they are on); the tools are not measured again yet.

## Kiro against tazuna on the same models, 2026-11-04 (bench only)

Kiro CLI 2.37.1 (AWS; stock settings, web search and fetch not trusted, `kiro-cli chat --no-interactive --output-format
stream-json`) on the user's Kiro Pro credits, tasks/ (six Go tasks) x two runs, 14:57-15:47, against tazuna's Opus default
of Nov 3 (test scope, v1333-v1344); one judge pool per task, two passes (12 calls).

| Harness + model | Judge | Hidden | All passing | Minutes | Cost / run |
|---|---|---|---|---|---|
| tazuna + Opus 5.5 medium | 6.83 | 43/48 | 9/12 | 5.7 | $0.58 at API prices (plan usage) |
| Kiro + Opus 5.5 medium | 7.04 | 44/48 | 9/12 | 6.6 | 18.8 credits (~$0.38 on Pro) |
| Kiro + Haiku 5.5 medium (n=10) | 4.70 | 27/39 | 3/10 | 4.7 | 1.1 credits (~$0.02) |

Same model, same quality: Kiro +0.21, inside noise; per task each wins some (Kiro k6 8/8 vs 6/7, tazuna hugo-template
6/8 vs 5/5). 237 credits used in all (one Haiku run lost to a Kiro login refresh, one without a result). Haiku stays
too weak as the main model, as on tazuna (its 1.1 credits a run are the draw).

## 0.1.54 (2026-11-04): links react to the mouse

- A link under the mouse is drawn reversed, and the pointer turns into a hand over it (OSC 22, in terminals that take
  it: kitty, Ghostty, foot, WezTerm, xterm; others ignore it). Before, a clickable link looked like plain text until
  clicked. The pointer goes back to normal on exit.

## 0.1.53 (2026-11-04): files open in the editor; no more guessed paths

- The diff view (click the files panel, or `/diff`): Enter, `o` or a click on a file opens it in the editor at its first
  change. The editor: TAZUNA_EDITOR (a template, e.g. `code -g {path}:{line}`), else the first of Cursor, VS Code, Zed,
  Windsurf, Sublime Text or a JetBrains IDE on PATH, else the system's default app.
- The files panel without repo changes said nothing useful: it listed every path in the agent's commands (grep patterns,
  `/tmp` scripts, `{f}.json`). It now says "no changes in the repo yet", or, when an edit tool wrote files elsewhere,
  how many and which. A run's summary counts the repo's changed files (git), else the files an edit tool wrote.

## 0.1.52 (2026-11-04): notices when something changed underneath

- When claude starts in a live session, tazuna says, once: Claude Code updated since the last session ("Claude Code
  updated: 2.1.314 → 2.1.318"; it updates itself and tazuna runs whichever `claude` is installed), a Claude Code older
  than tazuna needs (2.1.292: `claude update`), a model the picker does not list yet, and a tazuna binary rebuilt since
  the window opened ("restart it to use the new build": an open window keeps the old build).
- 0.1.51 (own loop, under measurement): `--search-tools` (grep and glob tools; bash told not to search or read) and
  `--batch-own` (independent tool calls in one response), from DeepSeek's own harness.

## DeepSeek on the company tickets; DeepSeek Harness on one Go task, 2026-11-04 (bench only)

tazuna's own loop with DeepSeek V4.1 Flash 1017 (xhigh, SubRouter route tazuna-route-deepseek-v4-1-flash-1017, no
reviewer, no hand-over, 0.1.50) on the ten company tickets, one run each (00:04-12:12; route check, runs: $0.46 of the
user's $1.25 stop). Judged in each batch's pool (Opus xhigh, two passes, 20 calls) and checked against the reviewers'
findings (10 calls); the week moved 74% to 76%.

| Setup | Batch 1 judge | Batch 2 judge | Findings repeated | Minutes | Cost / ticket |
|---|---|---|---|---|---|
| Opus default (Nov 3) | 6.45 (n=10) | 5.70 (n=10) | 73% | 15.8 | $2.24 |
| DeepSeek own loop | 5.40 (n=5) | 5.10 (n=5) | 71% (34 of 48) | 61.4 | $0.048 |
| the user's / the author's first version | 5.90 | 6.62 | - | - | - |

DeepSeek alone is about 0.8 points below Opus at 2% of the cost and four times the time; it repeats as many review
findings. Its two failures are the hardest tickets (t-973 Ledger corrections 3, t-1106 stuck runs 3 with three
new type errors and eight failing tests: the one run with regressions); it beats Opus on b-188 (7 vs 5.5). The
hand-over to Opus on failing tests (the default with a provider, off here) would have caught t-1106.

DeepSeek Harness (`dsh` 0.2.1-rc.5, `dsh headless --json`, official API, deepseek-flash = V4.1-Flash-1017, off-peak)
against tazuna's own loop on SubRouter's DeepSeek and the Opus default, caddy-quoted-braces, two runs each, one pool
(2 calls): Harness 8.0 / 8.5 in 3.3 minutes, 44 steps, ~$0.033 (¥0.24) a run; own loop 8.0 / 9.0 in 6.3 minutes, 66
calls, ~$0.006; Opus 7.5 / 7.5. All 5/5 hidden tests. The Harness sends a quarter of the own loop's uncached tokens (59-75k
vs 193-308k): at the same price list it would be the cheaper of the two. Its web tools fetched this task's fix PR on the
first try (run discarded); the bench profile now disables them (`~/bench-homes/dsh/.dsh/profiles/headless/cordis.patch.yml`).
One small task: a lead to study (how it saves calls and uncached tokens), not a result.

## 0.1.50 (2026-11-03): `--history`; the reviewer gets the lessons too (both opt-in, under measurement)

- `--history`: claude is told to read why a file is the way it is before changing it (`git log` of the file, whose commit
  messages often carry the pull request's description, and `git blame` of the lines it changes). Only where the repository
  has more than one commit. Aimed at the gap to the human authors on company tickets: what they knew from earlier work.
- With `--lessons` and `--review-model`, the reviewer checks against the repository's lessons as well.
- Bench: history copies of the ten company-ticket templates (`bench/company/mkhist.sh`: the real history up to each base,
  fetched by hash, nothing merged later), per-task lessons from PRs merged before each base day (`mklessons.sh`), arms
  `tazuna-lsn`, `-hist`, `-rev` (Opus medium five-lens reviewer), `-lhr` (all three). The test runs after the weekly reset.

## 0.1.49 (2026-11-03): review lessons kept out of the repository's reach

- From an automated security review of 0.1.48: a repository could ship its own `.tazuna/review-lessons.md`, and on a
  public repository anyone may comment on a pull request; either way text would reach the agent's instructions. The list
  now lives in tazuna's data folder (`~/.local/share/tazuna/lessons/OWNER__NAME.md`), never in the working tree; only
  comments from the repository's owner, members and collaborators are used; the agent gets it between `<review-lessons>`
  tags as a checklist, told to ignore anything in it that asks for something else. Writing goes through a new private file
  and a rename, never through a symlink. A benchmark points `TAZUNA_LESSONS_FILE` at a task's own list.

## 0.1.48 (2026-11-03): `tazuna lessons` and `--lessons` (opt-in, under measurement)

- `tazuna lessons [--prs N] [--before YYYY-MM-DD]`: reads the review comments of the repository's last N merged pull
  requests on GitHub (through `gh`; bots, nits and approvals left out), and one `claude -p` call (Sonnet medium) groups
  what reviewers raised in at least two pull requests into a checklist of up to 20 points (what goes wrong, how to check,
  which PRs), written to `.tazuna/review-lessons.md` (moved to tazuna's data folder in 0.1.49). `--before` keeps a benchmark task from learning from its own review.
  Nothing in it is about one repository: the company repo (551 comments, 150 PRs, 70 s) gave points on side effects
  after a commit, Ledger echoes, migrations' `down()`, retry budgets; caddy (145 comments) on bodyless responses,
  deadlines, TLS policies in the Caddyfile adapter. A repo without review history gets nothing.
- `--lessons`: the list goes into the agent's instructions. Measured after the weekly reset: with and without, scored by
  the reviewers' findings on both company batches and the judge, with lessons only from PRs merged before each task.

## Company tickets, batch 2, 2026-11-03 (bench only)

Five PRs by other authors (t-973 #1198 Ledger corrections, b-188 #1190 duplicate documents, t-1106 #1375 stuck
scheduled runs, t-986 #1167 signing for an unknown bank, t-1039 #1309 a visitor's plan on arrival), today's default
(0.1.47) x two runs (21:18-22:17), judged against the merged PR, two passes (10 calls; ~2% of the window).

| Ticket | Judge (two runs) | Minutes | Cost | Files (PR) |
|---|---|---|---|---|
| t-1039 | 7, 6 | 16.7 | $1.34 | 10 (37) |
| t-986 | 6, 6 | 7.2 | $0.49 | 2 (15) |
| t-1106 | 6, 5 | 18.7 | $1.78 | 7-10 (8) |
| b-188 | 5, 6 | 13.9 | $1.76 | 12-14 (31) |
| t-973 | 5, 5 | 22.4 | $3.19 | 10-12 (26) |
| **mean** | **5.70** | **15.8** | **$1.71** | |

No new type errors or unit-test failures in any run. Weakest dimension: edge cases (2-3 of 5), where the reviewers' round-1
findings sit too. Against the human authors (same evening, 8 + 4 judge calls): each PR's first reviewed commit (the author's own version
before review, as a diff, its tests not run; t-1039 left out: its branch sat on three stacked PRs) judged in the
pool with tazuna's two runs: authors 6.62 (n=4) against tazuna 5.19 (n=8), ahead on all four tickets (t-973 7.5 vs
4.25, t-1106 7.0 vs 5.5, t-986 6.5 vs 6.0, b-188 5.5 vs 5.0). The authors' versions share the merged PR's design,
which the judge compares against, so the gap is partly that. Reviewer findings (`fcheck.py`, Opus xhigh decides per
finding and patch: present, avoided, or not applicable; round 1 and later rounds, 48 findings x 2 runs): of the 66
that apply, tazuna's versions repeat 50 (76%) and avoid 16; Critical 2 of 4, Major 19 of 28, Minor 29 of 34 present.
tazuna's first version carries most of what reviewers found in the humans' first versions: the review step, not the
first draft, is where these defects are caught.

Preview of a review step (batch 1's 19 round-1 findings, `fcheck.py`, 5 calls): October's boss runs with the in-loop
five-lens review (0.0.51, one run a ticket) repeat 59% of the applicable findings, the same boss runs without it 53%,
today's default 68% (two runs a ticket). No sign that the review removed defects; but 3 of those 5 reviews ran before
boss mode's workers had finished (a bug fixed afterwards), so the preview cannot settle it. A clean test waits for the
weekly reset (Nov 7).

## Company tickets, batch 1, 2026-11-03 (bench only)

Five of the user's company PRs (acme/app, TypeScript: t-838, -841, -842, -845, -851) with a peer's
round-1 findings, today's default (0.1.47: repo profile, no boss, Opus 5.5 medium, Haiku explorer at medium, test
scope) x two runs (17:24-18:07), judged in one pool per ticket with October's tazuna (0.0.50, `--run`, so boss mode) and
the user's own first round (Claude Code, Opus high, interactive, with the user's guidance). Opus xhigh judge against the
merged PR, two passes, diffs up to 120k characters (10 calls; the window did not visibly move).

| Setup | Judge | Cost / ticket | Minutes | Calls | Cache read | Output |
|---|---|---|---|---|---|---|
| tazuna today (no boss) | 6.00 (n=10) | $2.77 | 15.8 | 52 | 5.47M | 45.6k |
| tazuna October (boss) | 5.80 (n=5) | $1.78 | 36.2 | 13 (lead) | 0.66M | 15.5k |
| the user's own round 1 | 6.20 (n=5) | n/a | n/a | n/a | n/a | n/a |

All three within noise. No run added type errors or unit-test failures (t-842 two fewer type errors). Per ticket the
order changes (the user leads on 838, 841, 842; tazuna on 845, 851). Today's default is 2.3x faster than October's boss
mode at 56% more cost: the same trade as on the Go tasks. Tazuna writes more tests (tests dimension 4.25 vs 2.9).

## Test scope on the hard tasks; Sonnet 5.5 and Opus 5.5 low as the lead, 2026-11-03 (bench only)

tasks-hard (four tasks x two runs per arm, arms interleaved, 12:57-15:11, 0.1.46), the default config (repo profile, no
boss, Opus 5.5 medium), with and without test scope. Opus xhigh judge, one pool per task, two passes (8 calls).

| Setup | Judge | Hidden | Cost / run | Minutes | Calls |
|---|---|---|---|---|---|
| test scope (default) | 6.25 | 12/14 | $1.20 | 22.9 | 23.1 |
| `--no-test-scope` | 6.31 | 12/14 | $1.49 | 45.8 | 24.6 |

Same score and hidden tests, 19% cheaper, twice as fast: test scope holds where package tests take longest (same hour,
so the time gain is clean). It stays the default.

tasks/ (six tasks x two runs per arm, 15:11-15:38, 0.1.47: the explorer at medium whatever the lead's effort), the lead
swapped, against this morning's default (Opus medium with test scope, v1333-v1344); one pool per task with all three,
two passes (12 calls). One Sonnet run (hugo-section-slug) searched the web and is left out (leakscan).

| Lead | Judge | Hidden | Cost / run | Minutes | Calls |
|---|---|---|---|---|---|
| Opus 5.5 medium (default) | 7.54 | 43/48 | $0.58 | 5.7 | 20.0 |
| Sonnet 5.5 medium (n=11) | 5.18 | 35/48 | $0.26 | 4.9 | 15.9 |
| Opus 5.5 low | 5.79 | 35/48 | $0.38 | 4.4 | 15.4 |

Both cheaper leads lose well beyond noise (-2.36 and -1.75, 8 fewer hidden tests each): they stop sooner (16 calls
against 20) and miss parts of the task. Opus medium stays the lead. (The default's 7.54 here against 6.92 in its first
pool: scores move with the pool; only comparisons inside a pool count.)

## 0.1.47 (2026-11-03): the default's explorer at medium effort

- Without boss mode, the Haiku explorer (and the opt-in tester) had no effort of their own and ran at the session's: at
  xhigh in a session set to xhigh. They now run at medium, as the boss's workers do since 0.1.36 (Haiku xhigh cost 2.3x
  medium there, no better judge). Benchmarks run Opus at medium, so their numbers do not move; live sessions above
  medium get a cheaper, faster explorer.

## 0.1.46 (2026-11-03): test scope only where tazuna can test the repo

- The test-scope rule tells claude that tazuna runs the changed packages' tests at the end. It is now added only when
  verify finds a way to test the repo (a Go module, a Cargo crate, Python tests, a package.json test script at the root
  or in a package; or a `--verify` command). Before, a repo without one (a JS app without a test script, Java, C#) was
  told tests would run, and none did.

## `--boss-escalate` on tasks/, 2026-11-03 (bench only, not judged)

Six tasks x two runs (0.1.45, v1357-v1368, 11:46-12:14) against this morning's boss runs with test scope (v1345-v1356).
The lead never called the Sonnet worker: second implementer attempts (4 runs) went to Haiku again, and failing tests sent
back by verify (the same tasks fail them in the baseline too) went to the tester, which found them unrelated. Cost $0.47
vs $0.45, 11.4 vs 10.8 minutes, hidden 42/48 vs 44/48: the same setup in effect, so not judged (12 calls saved). A rule
the lead may follow is not enough; next: the boss hook sends a second attempt at the same change to Sonnet.

## 0.1.45 (2026-11-03): `--boss-escalate` (opt-in, under measurement)

- Boss mode with a fourth worker, `implementer-strong` on Sonnet, that only redoes what the Haiku implementer got wrong
  (its checks still fail, the tester reports failures it caused, or verify sends back failing tests); never a first
  attempt. Workers at the boss's effort (medium). Redo runs on Haiku alone scored 5.83 against 7.04 for first-time
  successes; with Sonnet available, 6.75.

## 0.1.44 (2026-11-03): cache life from the request's start

- The cache's life runs from the start of the request that read or wrote it (Anthropic's docs), not from the reply's
  end: the countdown now counts from the latest call's start, also while it runs. Only 5 minutes and 1 hour exist.

## Test scope in boss mode, 2026-11-03 (bench only)

tasks/ (six Go tasks) x two runs, boss with Haiku workers at medium, Opus 5.5 medium leading; 0.1.42 (the workers' rule,
v1345-v1356, 11:01-11:26) against the 2026-11-02 boss runs without test scope (0.1.32, v1257-v1290 bhmed, 17:00). Opus xhigh
judge, one pool per task, two passes (12 calls). No run saw the fix.

| Setup | Judge | Hidden | Cost / run | Minutes | Implementer minutes | Whole-package test minutes | Lead cache misses |
|---|---|---|---|---|---|---|---|
| boss, no test scope | 6.92 | 45/48 | $0.45 | 15.2 | 10.1 | 5.2 | 0.50 |
| boss, test scope | 6.62 | 44/48 | $0.45 | 10.8 | 5.4 | 0.6 | 0.42 |

Judge inside noise (-0.30), same cost, 29% faster: the workers' whole-package test runs fell from 5.2 to 0.6 minutes, the
implementer's time halved. The lead still loses its cache about as often (waits stay over five minutes on some runs), so
cost is unchanged. Kept as the default (0.1.42). Boss is still 1.9x slower than the default and 22% cheaper on tasks/.

## 0.1.43 (2026-11-03): the last call's cache share; how long the cache stays warm

- Context panel: "cache read 2.28M 92% · last 98%": the session's share read from the cache and the latest call's (what
  Claude Code's cache meters show; one call after a short exchange reads ~99%, a session less, since each call writes
  what is new once). Same formula: read / (read + written + uncached).
- "cache life 54:09 of 1h": time until the cache expires (each call renews it; its life, 5 minutes or 1 hour, comes from
  what claude reports writing); "expired" in warning colour after that, when the next call writes the whole context
  again. Claude path only.

## 0.1.42 (2026-11-03): test scope for the workers too

- With test scope on (the default), the workers that run tests (implementer, implementer-strong, tester) are told to run
  only the tests covering the change; the explorer runs none. The lead already had the rule; in boss mode it runs no
  commands, and its implementer spent most of its 10 minutes a run in package-wide tests while the lead waited.

## Where cost and time sit, per role, 2026-11-03 (analysis of stored runs, no new runs)

Opus 5.5 medium lead; default = repo profile with test scope (v1333-v1344, tasks/); boss = Haiku medium workers (0.1.32,
before test scope: tasks/ v1257-v1290, tasks-hard v1317-v1331); own loop = `reviewed` preset (DeepSeek 1017 max on
SubRouter, Opus medium reviewer, v661-v679, 7 runs). Worker cost split by their reported tokens; time from each run's events.

| Config | Cost / run | Cost by role | Minutes / run | Time by role |
|---|---|---|---|---|
| default, tasks/ | $0.58 | Opus lead 98%, explorer 2% | 5.6 | lead's tools 2.4, lead's calls ~2, explorer 1.0, verify 0.5 |
| boss, tasks/ | $0.45 | lead 82%, implementer 9%, explorer 7% | 14.9 | implementer 10.1, tester 1.7, explorer 1.5, lead 1.0, verify 0.8 |
| boss, tasks-hard | $0.92 | lead 57%, implementer 26%, explorer 16% | 46.1 | implementer 35.9, verify 6.8, tester 2.9, explorer 1.6 |
| own loop, reviewed | $0.23-0.52 | Opus reviewer ~95%, DeepSeek ~5% | 19-50 | DeepSeek 19-45, review 1-1.5, fix round 3-16 |

- The expensive model is the cost and the cheap one the time, in every config.
- Worker reports are small: the lead re-reads them for 2-5% of its cache reads. Shorter reports are not a lever.
- The boss's lead loses its cache while it waits: workers run past the 5-minute cache life (gaps of 6-85 minutes), so
  0.5 (tasks/) to 1 (hard) of its calls a run rewrites the whole context: 30% / 48% of its cache writes, and writes are
  51-56% of the lead's cost (output 35-36%, reads 10-13%: Opus 5.5 reads cost 0.05x the input price, writes 1.25x for 5
  minutes and 2x for an hour). The 1-hour cache pays only when over 37.5% of the writes are such rewrites: a little dearer
  on tasks/, a little cheaper on the hard tasks. Faster workers (test scope for them) shrink the waits instead.
- Boss mode ran before test scope; the default with it is now 2.7x faster than boss at 29% more cost on tasks/.

## 0.1.41 (2026-11-03): no more "6684 tok/s"

- Claude sometimes hands a finished reply over in one burst (66 stream deltas in 57 ms after the text was written); its
  speed read 6684 tok/s. A Claude call faster than 1,000 tokens a second now counts as handed over at once: its first
  token's time is unknown and its speed runs from the call's start (a lower bound).

## 0.1.40 (2026-11-03): test scope on by default

- Claude runs only the tests that cover its change while it works; tazuna's verify runs the changed packages' tests when
  it finishes (measured below: same judge, -17% cost, 40-58% faster). `--no-test-scope` turns it off; left out when
  verify is off. Bench arms built on the default (`tazuna-rtall` and the like) include it from 0.1.40 on.

## `--test-scope` against the default, 2026-11-03 (bench only)

tasks/ (six Go tasks) x two runs, Opus 5.5 medium, the repo profile without boss mode; `--test-scope` (0.1.39, v1333-v1344,
09:58-10:15) against the 2026-11-02 all-tools runs (0.1.24, v1209-v1231 odd, 13:19). Opus xhigh judge, one pool per task,
two passes (12 calls). No run saw the fix.

| Setup | Judge | Hidden | Cost / run | Tokens sent | Calls | Minutes | Test-command minutes (whole package / scoped) |
|---|---|---|---|---|---|---|---|
| default | 6.58 | 42/48 | $0.70 | 0.94M | 21.9 | 13.6 | 4.3 / 2.7 (3.4 / 3.3 runs) |
| `--test-scope` | 6.92 | 43/48 | $0.58 | 0.83M | 20.0 | 5.7 | 0.2 / 1.5 (0.8 / 4.0 runs) |

Judge inside noise (+0.33), cost -17%, tokens -12%, time -58%. 5.3 of the 7.9 minutes saved are test commands measured
inside the runs; the rest is likely the hour (the baseline ran in the afternoon, when the API is slower) and machine load,
so the time gain is between ~40% and 58%. Dominating on these tasks; only Go tasks and a baseline from another day.

## 0.1.39 (2026-11-03): `--test-scope` (opt-in, under measurement)

- `--test-scope`: claude is told to run only the tests that cover its change while it works, not whole packages or the
  repository; tazuna's verify already runs the changed packages' tests when it finishes and sends back failures. On
  2026-11-02's no-boss runs (tasks/), package-wide test runs took 5.0 of 13.6 minutes a run; in boss-pick, Sonnet's
  whole-suite runs were most of its extra time. Left out when verify is off.

## Boss-pick against fixed medium workers, 2026-11-03 (bench only)

`--boss-pick` (0.1.37, frozen tz-v137) against boss mode with Haiku workers at medium (`--boss-effort medium`), Opus 5.5
medium leading, the repo profile. tasks/: six tasks x two runs, against the 2026-11-02 medium runs (0.1.32, v1257-v1290);
tasks-hard: four tasks x two runs per arm, both arms run together (v1317-v1332, 22:30-01:33). Opus xhigh judge, one pool
per task, two passes (12 + 8 calls; the 5-hour window moved ~5% for the judge). No run saw the fix (leakscan).

| Set | Setup | Judge | Hidden | Cost / run | Minutes | Opus calls |
|---|---|---|---|---|---|---|
| tasks/ | medium workers | 7.00 | 45/48 | $0.45 | 15.2 | 8.8 |
| tasks/ | boss-pick | 6.62 | 43/48 | $0.69 | 16.0 | 8.6 |
| tasks-hard | medium workers | 6.19 | 11/14 | $0.92 | 46.2 | 8.8 |
| tasks-hard | boss-pick | 7.12 | 12/14 | $1.89 | 61.7 | 9.9 |

What the lead chose (21 boss-pick runs): testers at low (18 of 20 calls), explorers at medium (20 of 25), never xhigh or
max; the main change went to `implementer-strong` (Sonnet) in 17 runs, to the Haiku implementer in 4. So the test
measures Sonnet doing the implementing more than the effort picks. On tasks/ that costs 53% more for a score inside
noise (-0.38). On tasks-hard +0.93, just over the noise line at n=8, at 2.1x the cost and 34% more time; the gain is
mostly one task (prometheus-replay-mmap 6.5 vs 3.0; caddy-tls 5.5 vs 6.0, hugo-eq 8.5 vs 8.5, prometheus-wbl 8.0 vs 7.25).
A trade, not a dominating change: `--boss-pick` stays opt-in.

Where the cost and time went (per run, from each run's per-model usage and subagent timings): the Opus lead cost the same
($0.47 vs $0.52 hard, $0.38 vs $0.37 tasks/): picking is free. The gap is the Sonnet worker: $1.40 a hard run against the
$0.37 of Haiku it replaced; it read a third of Haiku's tokens (1.4M vs 4.3M cached) at 3.6x the money. Time: the hard-task
implementer ran 52 minutes on Sonnet against 36 on Haiku, because Sonnet ran whole-package test suites (1.6 a run, 0 for
Haiku; prometheus tsdb takes 10-30 minutes with eight runs in parallel), once 113 minutes in one run with 30-90-minute
timeouts and polling loops. That thoroughness likely also bought the hard-task gain.

## 0.1.38 (2026-11-03): live speed line; exact thinking counts

- The tokens panel's speed line is live: while a call waits, "waiting for first token · 1.4s" counts up; while it writes,
  "≈87 tok/s · 1.9s to first token" (estimated output: claude's thinking estimate, text and tool input at ~4 characters a
  token); between calls the last call's exact figures. "last first token" is gone.
- Time to first token is timed from the call's input being ready (the prompt sent, the last tool's result in) to its first
  streamed token. Claude's "requesting" note, used before, comes when the answer already streams (15 ms before the first
  token after a 2 s pause), so most calls showed 0.0s.
- Thinking counts: live from claude's `thinking_tokens` estimate (finer than the stream's steps of 50), then the exact
  count claude reports at the call's end (`output_tokens_details.thinking_tokens`), shown without "~". The estimate is
  often off (525 estimated for 478, 195 for 44).

## 0.1.37 (2026-11-02): `--boss-pick` (opt-in, under measurement); each model's effort levels known

- `--boss-pick`: in boss mode the lead picks each worker call's effort (Claude Code's per-call `effort`): low for a lookup
  or a mechanical edit, medium for ordinary work, high for logic that is easy to get wrong, never xhigh or max; a change
  hard even at high goes to a fourth worker, `implementer-strong` on Sonnet. The levels in its rule come from a table of
  what each model takes (`models::claude_levels`: Opus 5.5, Sonnet 5.5, Haiku 5.5 and Fable 5.1 take all five; Opus and
  Haiku default to medium, Sonnet and Fable to high); the own loop's models keep theirs per route in routes.json.

## 0.1.36 (2026-11-02): boss mode's workers at medium effort by default

The measurement below: boss mode's Haiku workers ran at the session's effort, so a session at xhigh (the user's) ran them
at xhigh, the dearest and slowest setting for no better score. They now run at medium unless `--boss-effort` says
otherwise. Headless runs on Opus medium (boss on by default) are unchanged; live sessions with `/boss` or `--boss` at a
higher effort get the cheaper workers.

## Boss mode's Haiku effort, and the lean profile on Opus, 2026-11-02 (bench only)

tasks/ (six Go tasks) x two runs per arm, Opus 5.5 medium, the repo profile, against the same day's no-boss runs (rt.sh,
13:19); boss arms 17:00-19:40 (tazuna 0.1.32), lean 19:41-21:23 (0.1.32, `--profile lean --no-boss`). Opus xhigh judge, one
pool per task and test, two passes (12 calls each test). One xhigh run (k6) used web search and is left out (leakscan).

| Setup | Judge | Correctness | Hidden | Cost / run | Tokens sent (Opus) | Opus calls | Minutes |
|---|---|---|---|---|---|---|---|
| no boss (live default) | 6.42 | 4.08 | 42/48 | $0.70 | 0.93M | 21.9 | 13.6 |
| **boss, Haiku medium** | **6.79** | 4.21 | **45/48** | **$0.45** | 0.29M | 8.8 | 15.2 |
| boss, Haiku high | 6.58 | 3.96 | 43/48 | $0.67 | 0.37M | 10.5 | 17.4 |
| boss, Haiku xhigh (n=11) | 6.55 | 4.27 | 38/43 | $1.02 | 0.29M | 8.5 | 23.7 |

Judge inside noise across the four; cost not: Haiku at medium 36% below no boss and 56% below xhigh, at 1.6 minutes more
than no boss. Worker effort default: medium (above). Boss mode itself stays opt-in for live sessions: cheaper at the same
quality on these tasks, but slower, and on company tickets (one run each, 2026-10-08) it scored 0.30 lower.

| Setup (same pool) | Judge | Hidden | Cost / run | Tokens sent | Calls | Minutes |
|---|---|---|---|---|---|---|
| repo profile (default) | 6.75 | 42/48 | $0.70 | 0.93M | 21.9 | 13.6 |
| lean profile | 6.71 | 43/48 | $0.81 | 1.18M | 31.2 | 10.4 |

Lean: the same score, 24% faster, 16% dearer: its call overhead is ~17k tokens smaller, but Opus makes 42% more calls
with its four plain tools. A trade, not a saving: it stays opt-in.

## 0.1.35 (2026-11-02): time to first token and tokens a second; a compact run summary; cache read and write by name

- Each model call is timed: claude says when it sends a request ("requesting"), and its stream opens with the first
  tokens, so time to first token is known on claude; the own loop sends no such note, so it gets only its generation
  time. The cockpit's tokens panel shows the latest call ("last first token 0.9s · 127 tok/s"); a replayed live session
  of 27 calls averaged 1.2 s to first token and 109 tok/s on Opus 5.5.
- The run summary is one compact row: "↑ 1.25M · 18 calls · cache 94% (1.18M) · ↓ 23.6k · 9 files · first token 1.2s ·
  109 tok/s" (it was "session: sent 1.25M over 18 calls (94% from cache) · out 23.6k · 9 files touched").
- The context panel names the cache's two sides: "cache read 1.18M 94%" (read back at a tenth of the price; its share of
  all sent) and "cache write 74.1k" (new content, written once at a premium); the tokens panel reads "↑ 1.25M sent ↓ 23.6k
  out". Display only.

## 0.1.34 (2026-11-02): files as a total with `/diff`; side panels aligned; the Claude plan named

- The files panel listed every file a tool named (temp files too), as many as fit. It now shows what this conversation
  changed in git: "3 files +130 −7", then each file that fits with its counts, the rest counted. A click on it, or
  `/diff`, opens the list beside the selected file's diff (↑↓ file, pgup/pgdn scroll, esc); a new file shows as added.
  Outside git it falls back to the files the tools named.
- The tools panel's name column is as wide as its longest name ("ScheduleWakeup" ran into its count), cut only when the
  panel is too narrow; the context panel's labels share one column.
- "on plan" reads "on Claude plan", and the windows "Claude 5h 33% · 7d 35%": named for a second subscription later.
  In the cockpit "Claude" and "SubRouter" are in colours of their own. Display only.

## 0.1.33 (2026-11-02): copy with cmd-c / ctrl-c, not on release

A drag over the transcript copied on release and said so in the transcript, also "copied 0 chars" after a drag over
blank space. Now a drag only selects (highlighted, with a moment's note that ⌘C or ctrl+c copies it); cmd-c (where the
terminal passes it on) or ctrl-c copies, and a selection of blank cells copies nothing. ctrl-c without a selection still
stops or quits. "copied 42 chars" shows in the composer for a moment instead of a transcript line. Display only.

## `--batch-calls` against the default, 2026-11-02 (bench only)

The six tasks/ tasks x two runs, Opus 5.5 medium, repo profile without boss mode; `--batch-calls` (tazuna 0.1.30, 16:00)
against the same day's default runs (0.1.24, 13:19), one judge pool per task, Opus xhigh, two passes (12 calls):

| Setup | Judge | Hidden | Cost / run | Tokens sent / run | Cache written | Calls | Minutes |
|---|---|---|---|---|---|---|---|
| default | 6.79 | 42/48 | $0.70 | 0.93M | 49k | 21.9 | 13.6 |
| `--batch-calls` | 6.62 | 42/48 | $0.76 | 1.05M | 54k | 22.4 | 15.0 |

The rule did not cut calls (fewer on caddy and terraform, more on the hugo tasks and k6): Claude Code already makes
independent calls together where it can. Judge and cost inside noise; it stays opt-in.

## 0.1.32 (2026-11-02): `/boss` mid-session; `--boss-effort` for its workers

- `/boss` turns boss mode on (Haiku workers; `/boss MODEL` for others) or off for the rest of a live session: claude
  restarts with the subagents and rules of the new mode, and the conversation goes on. Repo profile on claude only.
- `--boss-effort LEVEL` sets the effort of boss mode's explorer, implementer and tester. Unset, they run at the session's
  (Claude Code's rule for a subagent without one), so a session at xhigh ran its Haiku workers at xhigh. Under
  measurement.

## 0.1.31 (2026-11-02): background tasks live under the transcript; thinking counts smoothly; clearer numbers

- While background tasks run, the transcript ends in a slowly pulsing "waiting on 2 background tasks" and one row per
  task: a subagent's type, what it was asked, its time, tokens and tool calls, and its current step (claude's
  task_progress); a command's time. The screen looked still while the agent waited on them.
- Thinking: claude reports it in steps of 50-200 tokens about once a second; the count now runs up to each new total over
  the second after it, eased.
- A tool call's counts ("· 1 line · 18.2s ▸") get a row of their own when the call does not fit on one; "1 line", not
  "1 lines".
- The context window shows only as the model reports it: none until claude's first result, and none after a switch to
  the own loop (its providers report none). It was Opus 5.5's 1M whatever ran.
- The cockpit's context panel says what its cache figure is ("cached 82% of sent": of everything sent, read back from
  cache) and shows what went into the cache ("written 45.2k"); the tokens panel's "out/call" is now a caption under its
  bars ("output per call"). Display only.

## 0.1.30 (2026-11-02): a `/new` hint for large conversations; `--batch-calls` (opt-in, under measurement)

- After a task, once the conversation passes 60k tokens (then at each doubling), tazuna says so and that `/new` starts
  fresh for an unrelated task: every message re-reads the whole conversation (a review session sent 1.16M tokens over 16
  calls at 94k). Only a hint; `/resume` comes back.
- `--batch-calls` appends one rule to the repo profile's prompt: make independent tool calls in the same turn. A run's
  cost is about a third each reading back the cache, writing to it, and output; fewer turns cut the first two. Tested so
  far only on DeepSeek in the own loop (mixed: rclone 39 against 77 turns, caddy-unix 71 against 60).

## `--repo-tools core` and `--rtk` against all tools, 2026-11-02 (bench only)

tasks/ (six Go tasks) x two runs per setup, claude-opus-5-5 medium on the subscription, the repo profile without boss mode
(as live sessions run), tazuna 0.1.24 (all, core; 13:19) and 0.1.25 (rtk; 11:45, same code otherwise), one judge pool
per task over all 36 runs, Opus 5.5 xhigh, two passes (12 calls, about 1% of the 5-hour window per four).

| Setup | Judge | Correctness | Hidden tests | Cost / run | Tokens sent / run | Calls | Minutes |
|---|---|---|---|---|---|---|---|
| all tools (default) | 6.88 | 4.12 | 42/48 | $0.70 | 0.93M | 21.9 | 13.6 |
| `--repo-tools core` | 6.38 | 3.88 | 42/48 | $0.76 | 0.81M | 20.6 | 16.2 |
| `--rtk` | 7.00 | 4.25 | 43/48 | $0.74 | 1.07M | 22.8 | 13.5 |

Judge per task (all / core / rtk): caddy 8.75 / 7.75 / 8.00, hugo-section 8.00 / 6.50 / 7.50, hugo-template 5.50 / 5.25 /
5.50, k6 7.00 / 6.75 / 6.75, prometheus 7.00 / 7.50 / 8.50, terraform 5.00 / 4.50 / 5.75. Every difference is inside the
noise thresholds (judge ±0.75, cost ±15%). Core tools sent 13% fewer tokens, as the one-call check predicted (-27% a
call), but was not cheaper and scored lower on four of six tasks. rtk cut what the model saw of command output by 53%
(its own log, with Claude Code's 30,000-character cap applied: `go test` -96%, grep -36%), yet the runs sent 15% more
tokens over more calls, the pattern of the 8,000-character Bash cap (2026-10-08). Both stay opt-in; the default keeps all
tools and no rtk. No run saw the reference fix (leakscan).

## 0.1.29 (2026-11-02): `/new` starts a clean screen; `/resume` opens a session picker

- `/new` left the old conversation on screen and its tokens, cost, tools, files and clock in the side panels. It now
  starts a clean screen; the session's settings and the machine's readings (model, folder, mode, plan windows, SubRouter
  balance) stay. The elapsed clock starts again.
- `/resume` printed a numbered list to type from. It now opens a picker of this repo's claude sessions, the latest used
  first ("8m ago · 2 messages · review PR 1370"); ↑↓ and enter open one: the screen starts over with that conversation
  replayed from its recordings (only its own part where one recording holds several), and the next message continues
  it on claude. `/resume ID` still opens one directly. Display and session handling only.

## 0.1.28 (2026-11-02): tables with borders; links as titles you can open

- Markdown tables in replies were their raw pipes, wrapped across the screen. They are now drawn with borders, columns
  fitted to the width: a short column stays whole, a long one keeps its longest word whole and wraps inside its cell
  (rows then get a rule between them); too narrow for any of that, rows read as "a · b · c".
- `[title](url)` showed as raw markdown, the address wrapped over several rows. A link now shows its title, underlined,
  and is a real terminal hyperlink (OSC 8: cmd-click where the terminal supports it); a click opens it in the browser.
  Bare http(s) addresses too. Only plain http(s) addresses (printable, no spaces or control characters) become links;
  copied text keeps the title without the escape sequence. Display only.

## 0.1.27 (2026-11-02): thinking counts up; copying no longer freezes the stream; long calls close to a line

- Thinking: claude sends the tokens thought since its last update (50, 100, 150 ...), and the counter showed each one
  instead of their sum. They now add up, as in Claude Code.
- Copying text mid-run added a "copied 12 chars" notice, which ended the live thinking or text block: the spinner froze
  and what the model streamed next went nowhere (text could be lost). tazuna's own notices now leave the stream alone.
- A tool call is one short line until opened: a subagent shows who and what for ("explorer: Inspect load-secrets.sh retry
  impact"; its 25-row prompt was on screen in full), long inputs are cut at 160 characters, and ▸ marks a call with more.
  A click opens or closes one call (its whole input and output; ▾), the call under the mouse is shaded, ctrl-o still
  opens all. Display only.

## 0.1.26 (2026-11-02): working time beside elapsed; token totals named for what they are

The session showed one clock, the time since it began (the user's reading and typing included). Every design now also
shows the agent's working time: message to last token, summed over runs, the run in progress counting up ("elapsed 26:51
working 06:08"; past an hour h:mm:ss). The token totals beside "ctx 27.4k" read as a contradiction (119.7k in): they are
every call's whole input added up, each call sending the conversation again, so they now say "sent 119.7k over 5 calls
(89% from cache)". Zen keeps the plan and balance on a row of their own (its 92-column line ran out). Display only.

## 0.1.25 (2026-11-02): `--rtk` (opt-in, under measurement); the plan line without a session share

`--rtk` installs rtk's own Claude Code hook (`rtk hook claude`, PreToolUse on Bash) in the repo profiles, so claude's
commands run through rtk, which shortens their output (rtk counted -49% of command output on this Mac, 21,837 commands).
Whether that lowers the whole task's cost is open: capping Bash output at 8,000 characters cost +30% (2026-10-08), the
agent re-running commands to see what was cut. The plan line dropped its "(+2%)": the windows are the whole account's
(Claude Code beside tazuna counts too), and the number read as tazuna's own share.

## 0.1.24 (2026-11-02): `--repo-tools core` (opt-in, under measurement)

The repo profile loads all of Claude Code's tools (32 live, 29 under `-p`), most of them scheduling, messaging, worktrees
and workflows a coding task does not use. `--repo-tools core` keeps 14 (Task, TaskStop, ToolSearch, AskUserQuestion,
Bash, Read, Edit, Write, NotebookEdit, plan mode, Skill, web). First call of a one-line task in a repo with a CLAUDE.md,
Haiku: 14.8k input tokens against 20.4k (-27%). Run logs record `repo_tools`. The default stays all until Tier 1 shows the
quality holds.

## 0.1.23 (2026-11-02): SubRouter's balance shown whole in the cockpit

The cockpit's cost panel put the plan's windows and the balance on one line, which its 38-column sidebar cut to
"SubRouter $8". They now have a line each; every design is tested to show "SubRouter $8.82 left" whole. Display only.

## 0.1.22 (2026-11-02): `/new` and `/resume` in a live session

`/new` starts a fresh conversation on the same model, effort and route (the old one stays resumable). `/resume` lists this
repo's recent claude sessions (first message, age, messages sent); `/resume N` or `/resume <id>` continues one on claude.
Until now only `tazuna -c` / `--resume ID` at start did that, and claude's `/clear` cleared without a way back.

## 0.1.21 (2026-11-02): plan windows and SubRouter balance on screen; stopped turns priced; short commands caught

- A stopped turn: claude reported $0 for 21.4k tokens (8k of them written to cache), so the session read "$0 on plan".
  Such a turn's tokens are now priced at list rates and the cost marked "≈".
- The plan's 5-hour and 7-day windows: claude reports them only now and then (1 of the last 8 sessions), so a session
  showed none. It now opens with the newest reading from earlier sessions, with its age ("5h 12% · 7d 14% (2h ago)"; a
  window past its reset counts from 0), and `/usage` reads them now (one short Haiku call through claude).
- SubRouter's balance ("SubRouter $8.82 left") beside them, read with an API key at start and after each own-loop task
  (the billing endpoints, CNY at 6.8 to the dollar: matched the account page to the cent). No account login.
- "/mo" went to Opus as a message. A command typed short is now caught before anything is sent ("did you mean /model?").

## 0.1.20 (2026-11-02): the own loop's thinking on screen

The own loop's reasoning before each message now shows as a "thinking" row with its estimated size, like claude's, so a
run on DeepSeek or GPT reads the same as one on Claude: thinking, tool calls (reads, searches, commands), replies. Display
only.

## 0.1.19 (2026-11-01): the own loop's replies and tool calls on screen; costs under a cent; key hints that fit

After `/model` switched a live session to DeepSeek, a message ran four turns (it ran `cargo test` and answered) and the
screen showed only "Done 0m 00s · 4 turns · $0.00": the transcript is drawn from claude's streamed content blocks, and the
own loop sends whole messages. Their text and tool calls are now drawn from the message when nothing was streamed. The own
loop's result now carries its duration, and costs under a cent show two significant digits ($0.00019, not $0.00). The key
hints under the composer were one line cut at the screen's edge ("tab comp"); now as many whole hints as fit, then
"/keys all", and `/keys` lists every key. Display only.

## 0.1.18 (2026-11-01): pin one checked provider in `/model` (tab); the picker as wide as its table

A route's key lets SubRouter pick among the providers that passed the route check, call by call. Now each of those
providers also has a key of its own (`bench/routes.py pin`, run by every refresh; no model calls, keys cost nothing:
tazuna-route-<route>-<provider>, 12 made for DeepSeek, Luna, Sol and Terra), and tab in the picker cycles a row through
"any checked provider" and each one pinned, with its own price ("gpt-6.1-sol · kriora"). Picking a pinned provider leaves
the route's key, which other sessions may use, as it is. Only checked providers are offered.

The picker was 9/10 of the screen wide with the table at its natural width, so a wide screen showed an empty band beside
the columns. It is now as wide as the table (or its title), the label column taking what is left, and as tall as its rows
and the details need. Display and choice only.

## 0.1.17 (2026-11-01): every effort level on every model in `/model`

Routes offered only the levels that measurably differ (DeepSeek V4.1 Flash: high and max), so a cheap model could not be
picked at low for a quick question. Every row now cycles low ... max; a level the model lacks acts like one it has (the
provider maps it; the own loop already lowers a rejected max to xhigh). The note names the levels that differ ("only high
and max differ"). Presets and boss mode are unchanged. Display and choice only.

## 0.1.16 (2026-11-01): `/model` fits any width; the selected row's details below the list

The picker's rows ran past the panel and cut every price off (seen at 95 and 70 columns). Now a table with a header:
model, effort, price ($ per M in / out, three significant digits), bench (runs), AA. The columns fit the panel: the label
gives way first (cut in the middle, so "· fast" stays), then the scores go; the price always shows. The selected row in
full (price, scores, providers, cache share and age, or why it cannot be picked) wraps below the list. Tested at 50, 78
and 120 columns. Display only.

## 0.1.15 (2026-11-01): runs on Windows (cmd, PowerShell)

What differed between Unix and Windows now lives in src/platform.rs: the home folder (HOME, else USERPROFILE), the shell
(`sh -c` on Unix; Git Bash on Windows, as Claude Code uses there, so agent commands, test checks and `!` read the same),
stopping a timed-out command with everything it started (process group and `kill`; `taskkill /T`), private files (0600/0700
on Unix; the user profile's permissions on Windows), the clipboard image (PowerShell on Windows), hook paths for Git Bash,
the own loop's `search`/`list` through Git's grep and find (Windows has its own `find`).
Windows type-checks locally (`cargo check --target x86_64-pc-windows-gnu` with stub C headers for ring); build and tests run
in a GitHub Actions workflow on windows-latest: 92 tests pass there (the 2 Unix-only ones skipped). Git Bash gets its
script through an environment variable: on the command line MSYS re-parsed quotes and backslashes and broke 6 tests. macOS and Linux behaviour unchanged: 94 tests pass on both (2 new; Linux on InstaBox), release binary 3,684,208
bytes (-16), clippy warnings unchanged. Not on Windows yet: notifications, reaping an agent's leftover background
processes.

## GPT-6.1 Sol against DeepSeek as the own loop's cheap model, 2026-11-01 (bench only)

Sol at xhigh on its checked route (Kriora and the shared Pro pools) on the four tasks x two runs DeepSeek ran on LingAI
and on znu; one judge pool per task with all six runs, Opus two passes:

| | judge | hidden | min a run | billed a run |
|---|---|---|---|---|
| DeepSeek 1017 high, LingAI (`--preset reviewed`) | **7.00** | **24/26** | **8.1** | ~$0.005 |
| GPT-6.1 Sol xhigh | 6.50 | 22/26 | 11.7 | ~$0.017 |
| DeepSeek 1017 high, znu | 6.38 | 22/26 | 13.6 | ~$0.003 |

Sol led caddy-quoted (9.0 vs 7.2) and trailed on rclone (4.5 vs 7.0). DeepSeek on LingAI stays the cheap model: the best
judge and hidden tests, the fastest, and a third of Sol's cost. Sol's lead in the eight-model round (two tasks, one run
each) did not hold over four tasks.

## 0.1.14 (2026-11-01): the picker lists every scored SubRouter model, with bench and AA scores; `--pick`

`/model` now also lists every other SubRouter model that has a public score (the list holds 504 models, image and video
ones among them), best Artificial Analysis index first, dimmed and marked "unchecked: SubRouter picks the provider"
(picking one says so; `bench/routes.py refresh MODEL` checks it). Every row shows our bench's judge over the last 30 days
with its number of runs, and AA's intelligence index ("bench 6.8 (308) · AA 32"); bench/routes.py catalog writes them
into routes.json (no model calls). `tazuna --pick` opens the picker before the first message. Display only.

## 0.1.13 (2026-11-01): `--preset reviewed` on a checked route; two DeepSeek routes in `/model`

DeepSeek on znu (the gated refresh's pick: long context 88% vs AA 83%), the same four tasks x two runs as LingAI on
2026-10-30/31, one judge pool per task: judge 6.56 vs 6.94 (level, inside noise; terraform 1/3 vs 2/3), hidden 22/26 vs
24/26, ~40% cheaper ($0.024 for the eight runs), 13.6 against 8.1 minutes a run (busier machine, another day, and likely a
slower provider). A trade, not a win: the route key for DeepSeek keeps znu + stableai (cheapest), and a second route
"deepseek-v4.1-flash-1017 · fast" on LingAI (tazuna-route-deepseek-fast) sits next to it in `/model`.

`--preset reviewed` used SUBROUTER_API_KEY, which lets SubRouter pick any DeepSeek provider: among them ones that cached
22% or billed four times their listing. It now uses the fast route's key (LingAI, where every DeepSeek measurement ran).
Same model, effort and provider as measured.

## 0.1.12 (2026-11-01): cost split into money and plan; plan limits on screen

The cost shows who pays: "$0.50 + $7.46 on plan" (own-loop providers in money; claude at API prices, covered by the
subscription), "$7.46 on plan" or "$0.50" when only one ran. Claude's 5-hour and 7-day plan windows come from the
`claude` CLI's own rate_limit_event (no login token involved): "5h 3% · 7d 1% (+2%)", the rise since the session's first
reading in brackets; warning colour at 70%, error at 85% (where the benchmark guard pauses). A `/model` switch now closes
the old process's cost (the new one reports from $0; before, the total dropped after a switch). Display only.

## Route refresh with a quality gate and billed prices, 2026-11-01 (bench only)

bench/routes.py now lets a provider into a route only after the run checks (cache 70%+, few errors, served where asked),
40 long-context questions within 15 points of Artificial Analysis' LCR score, and a billed cost per call (from the account
log, same conversations on every provider) within 1.5x the cheapest passing one. First pass:

| model | provider | run checks | long context (AA) | billed | in the route |
|---|---|---|---|---|---|
| DeepSeek 1017 | LingAI | 89% cached | 81% of 100 (83%) | the reference | yes |
| DeepSeek 1017 | cybersol | 90% cached | 85% of 40 | listed $0, billed ~4x LingAI a call | no |
| DeepSeek 1017 | RelAI, a6aa, manxueai | 31%, 22%, errors | | | no |
| GPT-6.1 Sol | Kriora | 88% cached | 85% of 40 (80%) | listed 35% under the pools | yes |
| GPT-6.1 Sol | shared Pro 50/52 | 92% / 81% | 82% of 100 | | yes |
| GPT-6.1 Sol | manxueai | 86% cached | **20% of 40** | | no |
| GPT-6.1 Sol | laoliu, quqiai | 52%, 69% cached | | | no |

Two of the cheapest-listed providers would have been wrong picks: one billed four times its listing, one answered long
documents at a quarter of the model's public score. Luna's and Terra's routes were set before the gate (run checks only).

## 0.1.11 (2026-11-01): `/model`, a model picker; routes kept fresh

`/model` in a session lists Claude's models (the subscription) and the own loop's routes that bench/routes.py checked
(~/.local/share/tazuna/routes.json): providers, price, cache share, when checked, and only the effort levels the model
really has (DeepSeek: high, max). Type to filter, ←→ for effort, enter to switch. Grey: the route's key is not set;
yellow: the provider is not on the trusted list (the code would go there) or the route was checked over a week ago.
Between Claude models the conversation goes on (resumed on the new model); onto the own loop it starts afresh.

bench/routes.py refresh: provider prices move by the day (GPT-6.1 Sol's cheapest went from the shared Pro pools to Kriora
within days), so each model's four cheapest providers are checked like a real run (four agent-like conversations: cache
share, errors, where the calls went) and the route key is set to every one that passes; SubRouter then takes the
cheapest of them per call. First refresh: Sol on Kriora, laoliu and manxueai (cached 80-88%; quqiai failed). These pass
the run checks, not a quality check; the long-context canary (canary_lcr.py) is the one for that.

## 0.1.10 (2026-11-01): `--preset reviewed` names DeepSeek's effort as high

DeepSeek V4 has high and max only; the preset's "xhigh" already ran as high (below). The preset now says so. Same
requests, no metric change.

## Why xhigh beat max: what each route does with the effort it is sent, 2026-11-01 (bench only)

bench/effortprobe.py: three hard AIME 2025 problems, twice per effort, plus a made-up level ("ultra"); median reasoning
tokens (right answers of 6):

| route | low | high | xhigh | max | "ultra" |
|---|---|---|---|---|---|
| DeepSeek 1017, LingAI (our route) | 5.1k (6) | 10.1k (6) | 8.9k (6) | **25.9k** (6) | 11.1k (6) |
| DeepSeek 1017, RelAI | 0.7k (3) | 5.2k (4) | 9.9k (5) | 10.4k (5) | 20.6k (3) |
| Kimi K3.1 Pro, a6aa | 14.3k | 14.9k | 10.6k | 9.2k | 8.7k |
| GPT-6.1 Sol, shared Pro pools | 1.1k (4) | 0.9k (6) | 3.6k (5) | 2.6k (4) | HTTP 400 |
| GPT-6 Luna, shared Pro pools | 1.7k (2) | 3.7k (5) | 4.8k (6) | 3.6k (5) | HTTP 400 |
| GPT-6.1 Terra, Pro 52 | 1.9k (3) | 3.1k (5) | 2.8k (4) | 3.6k (4) | HTTP 400 |

DeepSeek V4 has two levels, high (the default) and max; xhigh and unknown values run as high. On LingAI max is real
(2.6x high), so "DeepSeek xhigh" in every round was DeepSeek high, and it beat max in agent work because max thinks
longer per call (1,434 against 956 output tokens a call), makes more calls (90 against 70) and takes twice the time
(37 against 18 minutes a run), which hit the one-hour cap on prometheus, without better code. Other providers map
levels their own way (RelAI clamps max to ~xhigh and got fewer right). Kimi K3.1 Pro on a6aa ignores the effort: its
high/xhigh/max runs were three runs of the same setting. The GPT pools validate levels but max did not think longer than
xhigh on these problems, so their effort comparison is open. A route's effort levels are now probed before an effort
comparison is read.

## Eight models x three efforts, a Luna check, and provider checks against public scores, 2026-10-31/11-01 (bench only)

**Models x effort** (mx*.sh): tazuna 0.1.8, own loop on SubRouter (routes vetted first: output under $0.50 per M, 70%+
cached; GPT models on the shared OpenAI Pro pools, Terra on Pro 52 alone) or the Claude path on the subscription
(Sonnet, Haiku), high / xhigh / max, two tasks no recent round used (telegraf-snmp-reconnect, gitea-actions-cancelling),
one run per cell (Haiku two). Judge: one Opus xhigh pool per task and effort (eight runs), two passes.

| model | telegraf judge h/x/m | gitea judge h/x/m | hidden h/x/m (of 4) | min a run h/x/m | real $ (6 runs) |
|---|---|---|---|---|---|
| GPT-6.1 Terra | 7.0 / 7.0 / 7.0 | 7.75 / 7.5 / 5.5 | 4 / 4 / 4 | 26 / 28 / 44 | ~1.70 |
| GPT-6.1 Sol | 5.5 / 5.5 / 8.0 | 6.75 / 8.0 / 8.0 | 3 / 3 / 4 | 9 / 11 / 17 | ~0.10 |
| Sonnet 5.5 (sub) | 5.0 / 6.0 / 8.0 | 6.0 / 8.0 / 4.5 | 3 / 3 / 3 | 14 / 14 / 42 | plan |
| Kimi K3.1 Pro | 6.5 / 2.5 / 6.0 | 8.0 / 3.75 / 6.75 | 4 / 3 / 4 | 22 / 27 / 19 | 0.49 |
| GPT-6 Luna | 4.5 / 7.5 / 6.5 | 2.75 / 6.0 / 6.0 | 1 / 4 / 4 | 18 / 8 / 15 | ~0.01 |
| Haiku 5.5 (sub) | 4.8 / 5.2 / 4.5 | 6.9 / 6.9 / 6.0 | 6 / 6 / 5 (of 8) | 10 / 18 / 33 | plan |
| DeepSeek 1017 | 4.0 / 5.0 / 4.5 | 6.5 / 7.5 / 5.0 | 3 / 3 / 3 | 22 / 18 / 32 | ~0.10 |
| Grok 4.7 | no change in any run | | 0 / 0 / 0 | 12 / 11 / 13 | 0.09 |

One run per cell is noise-sized (a judge point either way). What holds: max is the slowest everywhere and the best only
for Sol (and Sonnet on telegraf); breaking one existing telegraf test is common to every model; Grok 4.7 in the own loop
wrote its fixes into its replies and never edited a file (0 of 12, both providers). Kimi costs ~5x DeepSeek for the same
level. Two slips of mine: a pause meant for Kimi froze Grok's block 66 minutes (rerun clean), and Haiku ran twice
(subscription only); the gitea pools were judged twice (a scheduling slip; the scores average four passes).

**Luna xhigh against DeepSeek** (lx.sh): Luna at xhigh led telegraf on one run, against its public scores (AA index 23 vs
DeepSeek's 32.5, Terminal-Bench 8% vs 34%). Four other tasks, two runs each, one judge pool per task: DeepSeek xhigh 6.25
judge and 23/30 hidden, DeepSeek max 5.25 and 16/30, Luna xhigh 4.88 and 15/36 (k6 3.5 vs 6.0, caddy-unix 4.5 vs 6.0,
lazygit level). DeepSeek timed out at the 1-hour cap on prometheus-exemplar in all four runs (Luna finished it, 3/3 and
0/3). The telegraf lead was a fluke; DeepSeek xhigh stays the cheap default, and max again lost to xhigh.

**Providers against public scores** (canary_lcr.py, canary_hle.py; Artificial Analysis now publishes LCR and HLE for these
models, not MMLU-Pro or AIME). AA-LCR v1.1 (100 long-document questions, AA's prompts and checker): DeepSeek 1017 max on
LingAI 81% (AA 82.7%), Sol xhigh on the shared Pro pools 82% (AA 79.7%). HLE (200 of a fixed 400 text-only questions,
HLE's judge prompt): DeepSeek 37.0% (AA 43.3%; 7 questions thought past 128k tokens and answered nothing; 38.3% of the
answered), Sol 41.5% (AA 52.6%), but 34 of its calls came back empty within a minute (the shared pool, not the model):
50.0% of the answered. No route shows a cut-down model; DeepSeek sits ~5 points under AA on HLE, inside the interval.

## 0.1.9 (2026-10-31): `/loop` and `tazuna --loop`; `--preset reviewed` works outside the bench

`/loop [PRESET|FLAGS]` in a session (or `tazuna --loop [FLAGS]` from a shell) builds TODO.md's unchecked items one at a
time, each in a fresh headless run with those flags, and commits each item its run ticked. Without TODO.md it first asks
the session for PRD.md and TODO.md. It stops when everything is ticked, when an item is still open after two runs, at
$25 (`TAZUNA_LOOP_USD`), or when Claude's 5-hour window passes 85% (read from the run's `rate_limit_event`: past the
limit the plan goes on as paid extra usage); a notification at the end. When a reply leaves TODO.md with three or more
open items, the session says that `/loop` can build them. First run: a three-item Python tool with `--preset reviewed`:
3/3 built and committed, 31 tests passing, $0.22, about 6 minutes. Not measured against anything yet.

`--preset reviewed` stopped every run at the start outside the bench: SubRouter's model list has no prices and the own
loop's dollar cap needs one (the bench always set `TAZUNA_PRICE`). New `--price IN,CACHED,OUT`; the preset carries
SubRouter's price for DeepSeek 1017.

## The Claude path without boss mode, 2026-10-31 (bench only)

tazuna 0.1.8 `--no-boss` (Opus medium works itself, the Haiku explorer stays; what interactive sessions always run, since
the boss is on only for `--run` on Opus) against cp.sh's runs, the same four tasks x two runs (np.sh, v807-v814), one judge
pool per task over all three arms, Opus two passes:

| arm | judge | hidden | $ a run | min a run |
|---|---|---|---|---|
| stock Claude Code 2.1.314 | 6.88 | 20/26 | 0.79 | 4.2 |
| tazuna, boss (headless default) | 7.19 | 20/26 | 0.44 | 7.6 |
| tazuna, no boss (interactive default) | 6.81 | 20/26 | 0.60 | 5.5 |

Judge level across all three (inside noise; last night's pool had the boss arm at 6.88). No arm dominates: the boss is the
cheapest, no boss buys 28% less time for 37% more cost, Claude Code is the fastest and the dearest. Defaults stay: the
boss for headless runs (nobody waits), no boss when someone does.

Where the time goes (cct.sh: stock Claude Code again at the same hour as the no-boss runs, v815-v822, with a timestamped
transcript, `BENCH_STAMP`; timesplit.py now reads the Claude path). Claude Code took 4.8 minutes a run in the afternoon
against 4.2 at midnight, so most of the gap was the hour: at the same hour tazuna without the boss is 1.15x (5.5 against
4.8). Per run: model 2.6 against 2.2 minutes, the agent's own tests 2.4 against 2.5, the Haiku explorer 0.3 (used in
3 of 8 runs, ~45 s each while Opus waits; Claude Code started no subagent), tazuna's final check 0.1. Same hidden tests
(20/26). Nothing tazuna adds costs much time; the explorer is the largest part and saves cost. No change.

## 0.1.8 (2026-10-31): a shell a subagent leaves running no longer holds a session open

The rclone run above: an explorer subagent's search command went to the background, the subagent finished, the search
kept running. tazuna counts background commands as work in flight (claude wakes up when one ends), so the headless run
waited 25 minutes after its final check had passed. Nobody wakes up for a shell whose subagent has ended: it now stops
counting when its subagent ends. Shells claude itself started still count (it wakes up for them). Time per run only;
the agent's work is unchanged.

## The Claude path against stock Claude Code 2.1.314; canaries, 2026-10-31 (bench only)

tazuna 0.1.6's default on Opus 5.5 medium (headless: the Haiku boss, the Haiku explorer) against stock Claude Code 2.1.314,
the subscription, four tasks x two runs (cp.sh), Opus judge two passes: tazuna 6.88, Claude Code 6.94 (level), hidden
20/26 each, task by task the same; cost at list $0.44 against $0.79 a run (−44%), but 7.6 minutes against 4.2. Claude Code
got much faster since October; tazuna's boss mode trades time for cost. One tazuna run (rclone) passed its final check
at 12 minutes and then never ended: a background shell left in Claude Code kept `claude` open; ended by hand at 25 minutes
and scored from its diff (2/3). Bug: a headless run should end once its final check passes.

Canary (canary.py, 130 fixed items), first runs: DeepSeek 1017 on LingAI at max AIME 2025 28/30 (2 cut by HTTP 524, since
streamed) and MMLU-Pro 91/100; at xhigh 30/30 and 90/100; GPT-6.1 Sol on the shared Pro pools at xhigh 30/30 and 87/100.
No public AIME or MMLU-Pro reference without an Artificial Analysis key (Epoch has none for these models).

## 0.1.7 (2026-10-31): `--preset reviewed` runs DeepSeek at xhigh

The own-loop round below: the same judge as max, 41% faster, 32% cheaper. `--effort max` on the command line still wins
over the preset.

## Own-loop time: DeepSeek at xhigh, and jevgrep, 2026-10-30/31 (bench only)

`timesplit.py`: 86% of a DeepSeek 1017 run's wall time is the model (91% in October), tests and builds 7.5%, other shell
5%; ~61 calls a run at ~1,000 output tokens each, mostly reasoning at max; half the calls and half the time come before
the first edit. Two levers on that, tazuna 0.1.6, SubRouter LingAI, four tasks x two runs, a key per arm, Opus judge two
passes (xh.sh, jg.sh; the max runs serve both):

| arm | judge | tests | hidden | min/run | calls/run | real cost (8 runs) |
|---|---|---|---|---|---|---|
| max | 7.19 | 4.31 | 22/26 | 13.8 | 59 | $0.148 |
| **xhigh** | 7.06 | 4.00 | 24/26 | **8.1** | 51 | **$0.101** |
| max + jevgrep (`jg` on PATH, one search at the start) | 7.19 | 4.00 | 23/26 | 12.4 | 58 | $0.140 + Jev cents |

xhigh: the same score inside noise (−0.13), 41% faster and 32% cheaper: on the frontier rule it dominates max. jevgrep:
the model used it once a run; 10% faster, the score level (+0.19 against the same max runs, 7.00 there), cost level; it
sends code excerpts to TypeSafe. Not adopted (small gain, data leaves for one more party); xhigh as the own loop's DeepSeek
effort is the candidate.

## A decision model in the own loop: what it could decide, and Jev on "does this diff need a review", 2026-10-30 (bench only)

`decide_data.py`: 336 own-loop runs with known outcomes, a checkpoint every 20 model calls. Rules for "this run will
fail" barely beat the base rate (34% of runs fail): 60+ calls since the last edit flags 54 runs, 25% of them failing;
120+ calls 74, 35%. 113 of the 114 failed runs ended on their own, sure they were done: the failures are silent (the
hidden tests check what the run did not see), so stuck detection mid-run has little to find.

`decide_jev.py`: TypeSafe's Jev (jev-1.14.0, one `noul` question with the task and the diff as state) on 213 DeepSeek
diffs, truth = all hidden tests passed. Ranked by Jev's probability, reviewing 30/50/70% of the diffs would catch 23/46/66%
of the failures (random 30/50/70%); within the same task 39/54/65%. Its probabilities sit at a mean 0.49 for passing and
failing diffs alike. Simple rules do no better (fewest test lines 27/46/70%). 1.44M input tokens, ~$0.06, 8 seconds for
all 213. A decision model does not see what an implementation misses; the Opus review, reading the code, does (5-6 of 7).
Decision models stay for decisions they can see: routing a task by its text, once labels from real use exist (the bench
has 11 tasks with both a DeepSeek and an Opus arm, too few).

## Tried and dropped: a "thorough" workflow prompt, 2026-10-30 (bench only)

Lever TAZUNA_THOROUGH (own loop), ~1,000 characters in the spirit of oh-my-pi's prompt: find every place the change
touches, reproduce a bug first, a regression test that fails without the change, tests on boundaries, invalid input and
precedence, every stated behaviour checked, callers migrated and replaced code removed, no widening. DeepSeek 1017 max,
four tasks, two fresh runs per arm, a key per arm, Opus judge two passes:

| arm | judge | tests | code quality | edge cases | hidden | min/run | test lines | real cost/run |
|---|---|---|---|---|---|---|---|---|
| current prompt | 7.62 | 4.62 | 4.00 | 4.00 | 24/26 | 11.7 | 180 | $0.016 |
| thorough | 7.06 | 4.44 | 3.88 | 3.88 | 23/26 | 11.7 | 198 | $0.017 |

Nothing it aimed at moved (tests −0.18, +10% test lines); the −0.56 overall is terraform (current 10 and 4.5, thorough 5
and 5), inside noise. Dropped, and not kept as a preset: a preset has to buy score. Three prompt levers today (PROMPT3,
the tests nudge, this) left DeepSeek's tests where they were; the current arm itself scored 6.57, 7.19, 7.25 and 7.62 in
four rounds. omp's lead in tests (+0.87 over two runs a task) is not in its wording alone: its runs read 2-4x the files
and run 2x the builds and tests, with more tools (LSP diagnostics, todo, subagents).

## omp, OpenCode and Command Code against tazuna with DeepSeek 1017, 2026-10-30 (bench only)

Stock oh-my-pi 18.14 (`omp-sub`: pi's catalog entry, "openai" thinking format, own sealed agent dir), OpenCode 2.2.3
(`opencode-sub`: inline config, its data in a sealed folder of the run's own) and Command Code 1.88 (`cmd-sub`: BYOK
local-only, the user's login in a sealed per-run HOME, the relay adding reasoning_effort max, which it does not send for a
BYOK model), DeepSeek 1017 max on SubRouter LingAI, a key per harness, one run per task; tazuna 0.1.6 with the two
current-prompt runs per task from the tests-nudge round the same day. One judge pool per task, Opus two passes:

| harness | judge | tests | code quality | edge cases | hidden | min/run | real cost per key, failed attempts included |
|---|---|---|---|---|---|---|---|
| omp (n=4) | 8.62 | 5.00 | 4.25 | 4.75 | 13/13 | 32 | $0.18 |
| tazuna (n=8) | 7.50 | 4.38 | 4.06 | 3.94 | 23/26 | 20 | $0.08 for eight |
| Command Code (n=4) | 6.88 | 4.00 | 3.50 | 3.50 | 12/13 | 37 | $0.19 |
| OpenCode (n=4) | 5.12 | 3.12 | 3.00 | 2.88 | 10/13 | 28 | $0.09 |

omp leads by 1.1, past the noise line, on one run a task: terraform 9 (tazuna 4 and 6), rclone 9, caddy-retry 8.5 (70
min), tests 5.00 on every task. tazuna is faster and ~4x cheaper per run than omp and Command Code. Provider errors
(SubRouter/LingAI 403/499/502/503) ended nine rival runs today and none of tazuna's sixteen: omp, OpenCode and Command Code
retry briefly; those runs ran again. OpenCode reaches for its own webfetch and websearch (all refused here; leakscan reads
OpenCode's refusals since this round).

Second omp run a task (v747-v750, terraform once more after a provider error), judged in one pool per task with both omp
runs and tazuna's two: omp 7.81, tazuna 7.25 (+0.56, inside noise); tests 4.81 against 3.94, edge cases 4.25 against
3.75, code quality level (4.00), scope tazuna 4.50 against 3.75; hidden 25/26 against 23/26; 28 against 20 min a run.
omp's lead is mostly its tests. Its system prompt (~10.5K characters against tazuna's ~600) asks for a failing-before /
passing-after regression test, tests on boundaries, invariants and precedence, every acceptance criterion, and a clean
cutover (callers migrated, obsolete code removed); its runs read 17-38 files and run 11-25 builds or tests against
tazuna's 2-10 and 3-13. Next: a "thorough" workflow prompt for tazuna in that spirit, measured on score, cost and time
per run (a default if it dominates, an opt-in preset if it trades cost for score).

## Tried and dropped: a nudge for tests, 2026-10-30 (bench only)

Lever TAZUNA_TEST_NUDGE: a headless own-loop run that ends with a code change and no test file is asked once to add a test
that fails without the change. DeepSeek 1017 max, terraform, caddy-quoted, caddy-retry, rclone, two runs per arm, a key per
arm, Opus judge two passes: with the nudge 7.69 (hidden 25/26), without 7.19 (23/26), tests 4.44 against 4.38, median test
lines 184 against 201, time +9%. The nudge fired in one run of eight (caddy-retry, scored like the arm without it): DeepSeek
wrote tests in all sixteen runs. The +0.50 came from terraform (9 and 7.5 against 4.5 and 4), where it never fired: run
spread, not the lever. Dropped. The tests gap against other harnesses is in how much the tests cover, not whether there are
any. Same day, same tasks, the current prompt scored 7.19 here and 6.57 in the PROMPT3 round below: one arm moves ~0.6
between rounds.

## Why tazuna trails other harnesses by a little, and a prompt lever that did not close it, 2026-10-30 (bench only)

Every judge pool since v500 where tazuna and another harness ran the same model on the same task (106 pairs: pi, Codex,
Claude Code, Kimi Code): tazuna −0.32 overall. By dimension: tests −0.26 (negative against every rival, Claude Code
included, which tazuna beats overall), code quality −0.17, correctness and edge cases −0.12 each, scope +0.07. tazuna adds
~18% fewer test lines (median 167 against 203), and the judge names replaced code left unused in 13% of its diffs (0% of
the rivals'), e.g. the old `FindImportStatements` kept beside its replacement.

Lever TAZUNA_PROMPT3 (own loop): "a focused change" instead of "the smallest change", "remove what your change leaves
unused unless something else still uses it", "tests for the new behavior and its edge cases", and the exported-API rule
limited to code outside the repository (internal packages are not an API). DeepSeek 1017 max, four tasks, two runs per
arm, a key per arm, Opus judge two passes:

| arm | judge | tests | code quality | edge cases | correctness | hidden | time | real cost |
|---|---|---|---|---|---|---|---|---|
| current prompt (n=7) | 6.57 | 4.07 | 3.57 | 3.50 | 3.86 | 14/19 | 185 min | $0.19 |
| PROMPT3 (n=7) | 6.50 | 4.14 | 3.64 | 4.00 | 4.14 | 14/19 | 219 min | $0.22 |

No change overall or in the two dimensions it aimed at; edge cases +0.50 is inside noise; +18% time and +17% cost
(the PROMPT3 cost includes a run killed at 95 minutes). Dropped. One current-prompt run tried to fetch the upstream
terraform source (curl, `go mod download`); the jail blocked it and the leak scan left the run out. The runs of one prompt
spread widely (terraform 1/3 and 3/3, judge 4 and 10), so a gap of 0.3 needs many more runs to pin down than to find.

## 0.1.5-0.1.6 (2026-10-30): read takes line ranges; a call repeated three times in a row is named

Found with Grok 4.7 on tazuna's own loop. **0.1.5:** `read` takes `offset`/`limit` as numbers, numeric strings or a range in
`offset` ("100,200", "100-200"); anything else is an error saying what to send. Grok sent "100,200", tazuna read it as line
1, every repeat came back "unchanged since read #2", and Grok asked 134 times without an edit (v667). **0.1.6:** from the
third identical call in a row the result starts with "[the same call N times in a row: use what it returned, or do
something different]". In earlier own-loop sessions a call came three times in a row in 5 of 10 Grok sessions, 9 of 275
DeepSeek 1017 sessions and none of Sol's, Luna's or Astra's. Not measured on DeepSeek (it touches ~3% of its sessions);
on Grok it did not help (below). One test each.

## Kimi K3.1 Pro: tazuna against Kimi Code; Grok 4.7 on today's routes, 2026-10-29/30 (bench only)

Kimi K3.1 Pro on SubRouter (znu: 32/32 answered, 90% cached, reasoning on, 30 s a call in the probe), tazuna 0.1.4 against
Moonshot's own Kimi Code 2.4.0 (`kimi-sub`: an OpenAI-type provider through the relay, a fresh sealed home, headless
stream-json), one run per task, a key per harness, blind Opus judge two passes:

| task | tazuna | Kimi Code |
|---|---|---|
| rclone | 7.5, 3/3, 21 min | 6.0, 3/3, 34 min |
| caddy-quoted | 8.0, 5/5, 15 min | 9.0, 5/5, 17 min |
| terraform | 4.0, 1/3, 11 min | 5.0, 1/3, 12 min |
| caddy-retry | 8.0, 2/2, 9 min | 9.0, 2/2, 19 min |
| mean | 6.88, 11/13, 57 min | 7.25, 11/13, 82 min |
| real cost (account log) | $0.18 (161 calls, 7.3M input) | $0.45 (196 calls, 20.3M input) |

Level on quality (Kimi Code +0.38, inside noise; same hidden tests), tazuna 30% faster at 2.5x less. In the same pools
DeepSeek 1017 scored 8-9 on the caddy tasks at a fraction of Kimi's price.

**Grok 4.7** (miletechx; one run on fate86): it loops in tazuna on today's routes. Four runs on miletechx stopped at 240
calls without an edit (0.1.4 to 0.1.6), one fate86 run alternated two reads; the repeat note (0.1.6) was ignored, up to
145 identical calls in a row. Not the request format: tool results reach the model (streamed and not, empty or null
assistant content, 43K tokens of history: answered from the result each time). Not the effort: streamed with tools it
reasons at none, high and max (~1,200-2,200 reasoning tokens, right answer). What changed is how much it reasons inside an
agent run: ~38 output tokens a call by the account log (981 calls), against ~1,600 a turn in October's run (v161, X Premium+
pool, 3/3, judge 6, rescored 5 now). That pool is gone (model_not_found). Grok is not usable as an implementer on these
routes; tazuna's two fixes above came out of it. Overnight on fate86 at max (v687) and at high, October's effort (v688): both
stopped at 240+ calls without an edit, so the effort is not the cause; the rclone pool rescored October's run 6, Kimi 8.

## `--preset reviewed` as shipped, 2026-10-29 (bench only)

DeepSeek 1017 max on SubRouter, Opus medium reviewing, hand-over to Opus when the repo's tests still fail (tazuna 0.1.4);
against the earlier no-review and Opus-max-review arms, Opus judge two passes:

| task | no review | Opus max review | reviewed |
|---|---|---|---|
| caddy-quoted | 8.5, 5/5 | 8.5, 5/5 | 8.5, 5/5 |
| terraform | 4.0, 2/3 | 9.0, 3/3 | 5.5, 2/3 |
| caddy-retry | 9.0, 2/2 | 7.0, 2/2 | 8.0, 2/2 |
| caddy-tls | 4.5, 0/1 | 5.0, 0/1 | 5.5, 0/1 |
| mean | 6.50, 9/11 | 7.38, 10/11 | 6.88, 9/11 |

Opus medium reviewed in 38-80 s for $0.21-0.50 at list; it raised a real gap on terraform and caddy-tls and nothing on
caddy-retry. The hand-over never fired: the repo's own tests passed in all four runs (the hidden tests are not among them),
so it cannot rescue caddy-tls. One run per cell: the three arms are within noise. Three of the four runs were first killed
by the account-wide spend stop when the Kimi round started beside them, and rerun (v677-v679).

## Sonnet 5.5 as reviewer (medium, xhigh, max) against Opus 5.5 medium, 2026-10-29 (bench only)

The recall set below again, Sonnet 5.5 at three efforts added (it leads Opus on vals.ai), then all five reviewers of a
diff graded together by GPT-6.1 Sol (`GRADE_OUT=grade-review-all.jsonl`; notes without double quotes, or the reply is
not JSON). The usage guard paused at 70% of the 5-hour window: four Sonnet reviews of passing diffs were skipped.

| reviewer | cause named (7 failed diffs) | findings: gap / beyond / wrong | median time | over 15 min | cost at list |
|---|---|---|---|---|---|
| Opus medium | 5/7 | 13 / 4 / 1 | 68 s | 0 of 13 | $5.88 |
| Sonnet medium | 2/7 | 5 / 2 / 1 | 22 s | 0 of 12 | $1.12 |
| Sonnet xhigh | 4/7 | 8 / 1 / 1 | 246 s | 0 of 12 | $10.44 |
| Sonnet max | 2/7 | 5 / 1 / 1 | 900 s | 6 of 11 | $9.88 |
| Astra xhigh | 3/7 | 7 / 3 / 1 | 771 s | 6 of 13 | ~$0.10 real |

Opus medium stays the reviewer: the most causes named at the lowest cost per catch. Sonnet xhigh comes closest at
nearly twice the cost and four times the time; at max half its reviews ran past the cap. Grader noise: graded twice
(with two and with five reviewers), Sol changed its call on 2 of 14 cause verdicts (caddy-unix for Opus and Astra,
terraform for Astra), so one diff either way is within noise.

## Reviewer recall on 13 earlier DeepSeek diffs: Opus medium, GPT-6 Astra xhigh, both, 2026-10-29 (bench only)

`replay-review.py --set recall`: 13 diffs from earlier no-review DeepSeek runs (not leaked), 7 that failed hidden tests
and 6 that passed them all with judge 8 or more, each reviewed by Opus 5.5 medium (claude) and GPT-6 Astra xhigh in the
jail. `grade-review.py`: GPT-6.1 Sol xhigh (not a contestant) sees the task, the reference fix, the diff, its test result
and both reviewers' findings (anonymous, shuffled), classes each finding as gap (real, asked for), beyond (real, not asked
for) or wrong, and says per failed diff whether a reviewer named the cause.

| reviewer | cause named (7 failed diffs) | findings on passing diffs | all findings: gap / beyond / wrong | time a review | cost |
|---|---|---|---|---|---|
| Opus medium | 6/7 | 5 (all gap) | 13 / 4 / 1 | 31-157 s | $5.88 at list for 13 |
| Astra xhigh | 3/7 | 3 (2 gap) | 7 / 4 / 0 | 358-771 s; 6 of 13 hit the 15-minute cap | $0.10 real for the 7 that answered |
| both | 7/7 | 8 | 20 / 8 / 1 | | |

- Opus medium is the reviewer: it named the cause on six of seven failed diffs and answered every time inside three
  minutes. The one it missed (telegraf, no findings) Astra caught.
- Astra at xhigh still runs past 15 minutes on larger diffs (6 of 13 here, from 12K input up), so it cannot be relied on
  alone; where it answers, its findings are mostly real.
- Passing all hidden tests is not the same as clean: on the six passing diffs both reviewers found real gaps the task asks
  for (graded against the reference), none wrong.
- Two harness bugs found on the way: Executor.map cancels queued jobs after one fails (a diff with a binary fixture),
  and judge.py's API path always sent the judge's own instructions (the grader got scores back); both fixed.

## 0.1.2 (2026-10-29): `--review-only`; the review's JSON read past a note after it; Opus medium is reviewer enough

`tazuna --review-only --run TASK-FILE --review-model M` reviews the uncommitted change in the current directory and
prints the verdict as JSON, without an agent run. The bench uses it to put each reviewer and prompt on the same diff
(`replay-review.py`, in the jail), so the reviewer is compared, not the implementer's run: the diffs of the no-review
arm below (DeepSeek 1017 max), Opus 5.5 max through claude and GPT-6 Astra xhigh, each with the current prompt and with
a lever holding findings to the task ("a gap the task does not ask about is not a defect here, even if real").

| diff | Opus | Opus held to task | Astra | Astra held to task |
|---|---|---|---|---|
| terraform (the gap, hidden 2/3) | 3, gap found | 2, gap found | 2, gap found | 2, gap found |
| caddy-quoted (judge 8.0) | 0 | 0 | 1 (import arguments) | 2 (import arguments; the quoted-address suffix check the reference fixes) |
| caddy-retry (judge 9.0) | 0 | 0 | 2 | 1 |

- Opus is already precise: nothing on the two good diffs with either prompt, both terraform gaps found. The −2.0 behind
  its caddy-retry review last round was that run's own diff, not Opus finding things on good ones.
- Astra finds more on good diffs, partly real (the suffix check, which the judge noted as missed) and partly beyond
  the task (import arguments, again); the lever did not stop the latter. Dropped: no change on Opus, mixed on Astra.
- Astra at xhigh: 190-887 s, all inside the 15-minute cap (at max, four of five ran past it). Six reviews $0.084 real
  (~$0.014 each); Opus $1.96-3.52 a review at list.
- Opus at high and medium (tazuna's default), current prompt: the same two terraform gaps and nothing on the good
  diffs, in 29-99 s and $0.09-0.52 a review at list, against 360-640 s and $1.96-3.52 at max. Medium stays the default;
  the bench's max reviewer arms paid ~15x for the same findings. (Three diffs, one with a real gap: none of the Opus
  efforts saw the suffix check Astra found.)
- Opus answered "ok" in prose without the JSON twice at max (a failed review: no feedback, as with an empty one), and
  once at high with the JSON followed by a note quoting braces, which the parser took as unreadable. Now the first JSON
  object with `issues` wins (one test).

## A reviewer behind DeepSeek: GPT-6 Astra and Opus 5.5 at max, 2026-10-29 (bench only)

DeepSeek V4.1 Flash 1017 at max implementing on tazuna 0.1.1, three arms on separate keys: no review
(`tazuna-ownsubx`), GPT-6 Astra max through the provider's API (`tazuna-ownsubxrev`), Opus 5.5 max through claude
(`tazuna-ownsubxopus`). One run per task and arm; blind Opus judge, two passes.

| task | no review | Astra review | Opus review |
|---|---|---|---|
| caddy-quoted | 8.0, 5/5, 7.6 min | 6.0, 5/5, 30.9 min (1 finding, outside the task) | 7.5, 5/5, 18.1 min (no finding) |
| caddy-retry | 9.0, 2/2, 7.3 min | 8.0, 2/2, 26.6 min (review timed out) | 7.0, 2/2, 19.0 min (1 finding) |
| terraform-import | 4.0, 2/3, 12.3 min | 7.5, 3/3, 26.3 min (2 findings) | 8.5, 3/3, 19.3 min (2 findings) |
| mean of the three | 7.00, 9/10, 27 min | 7.17, 10/10, 84 min | 7.67, 10/10, 56 min |
| caddy-tls (unsolved by all) | 4.5, 0/1, 13.8 min | run stalled in review, not rerun | 5.0, 0/1, 30.5 min (review timed out) |

Real cost (account log, one key per arm): no review $0.031 for four tasks; Astra arm $0.054 implementing (two killed
runs included) + $0.065 for the four reviews that answered (~$0.016 each; timed-out calls were not billed); Opus arm
$0.032 implementing + $6.89 at list for three Opus reviews ($1.43-$3.04 each; the fourth timed out).

- Where DeepSeek had a blind spot, both reviewers found it and the fix landed: on terraform both named the same two
  gaps (dynamic for_each import targets dropped, module instance keys missing from the dedup key); judge +3.5 and +4.5,
  hidden tests 2/3 to 3/3.
- Where DeepSeek was already right, a finding cost quality: Astra's (quoted braces through import arguments, real but not
  asked) became an unrequested feature, judge −2.0; Opus's (the CEL expression re-parsed per response) led to a
  redesign the judge liked less, −2.0 (different implementer runs, one each).
- Astra at max is too slow for a reviewer: one of five reviews answered inside 15 minutes (823 s); the others took 24
  minutes, stalled past 30 (two runs killed by the hang watch before the 15-minute cap) or hit the cap. Opus: 289-672 s,
  one cap. One Opus answer came as prose without the JSON ("no Critical or Major defects"): read as a failed review,
  harmless here.

Opus judging an arm Opus reviewed: the same diffs judged again by GPT-6.1 Sol at xhigh (`judge.py --model
gpt-6.1-sol@URL`, `rejudge-sol.sh`; 8 calls, $0.02; Sol at max hit the route's 900 s limit). Means on the three
tasks: none 7.67, Astra 8.17, Opus 8.33 (Opus judge 7.00, 7.17, 7.67). Same order, same +0.67 for the Opus arm over no
review; Sol scores everything ~0.7 higher. Opus rated its own arm above Sol only on terraform (8.5 against 7.5) and below
on caddy-quoted (7.5 against 9.5): no self-preference beyond noise. caddy-tls: Sol 7.0 none, 6.5 Opus arm.

Within noise (+0.17 and +0.67 on three tasks, one run each); stays opt-in. Per review Astra costs ~1/140 of Opus at the
same catch on terraform. Next: Astra at xhigh for latency, and findings held to the task's acceptance criteria (both
quality losses came from findings beyond them).

## 0.1.1 (2026-10-29): the independent reviewer on any provider's API (not measured yet)

`--review-model MODEL@URL --review-key-env VAR` runs the reviewer as one call to that provider (Responses for gpt-,
Messages for claude-, Chat otherwise) instead of `claude -p`: the same instructions, the task, the diff and the changed
files in full (it has no tools), the verdict back to the implementer once as before. Cost from TAZUNA_REVIEW_PRICE. The
reviewer's key is read once at start and removed from tazuna's environment before anything starts, so neither the
agent's commands nor the test runs on its code can see it; `MODEL@URL` without `--review-key-env` is refused, and the
reviewer's provider passes the same data check as the provider and the explorer. Only regular files inside the work tree
go into the review (a symlink to a key file elsewhere would otherwise be sent to the provider). Made for GPT-6 Astra as a
reviewer behind a cheap implementer: on Astra, Codex's lead over tazuna was code quality and scope (dead code left,
convoluted logic where a helper existed, thin tests; judge notes), the kind a diff review catches. Bench harnesses
`tazuna-ownsubxrev` (Astra reviewer) and `tazuna-ownsubxopus` (Opus 5.5 reviewer through claude). One test against a
local stub provider (request shape, key, verdict, cost).

## Correction: Codex reports a fraction of its usage; on GPT-6 Astra it costs ~4x tazuna, 2026-10-29 (bench only)

One key per harness on the same shared Pro pools (`perkey.sh`, gpt-6-astra, caddy-quoted and caddy-retry) lets the
account log split real usage by harness. pi's and tazuna's own counts match it to the token; Codex's do not:

| | model calls | prompt tokens (cached share) | output | real cost | self-reported input |
|---|---|---|---|---|---|
| Codex (1.5 runs) | 183 | 15.38M (95%) | 85K | $0.521 | 0.91M |
| tazuna 0.1.0 (2 runs) | 71 | 4.35M (95%) | 31K | $0.155 | 4.35M |
| pi (2 runs) | 47 | 2.24M (94%) | 25K | $0.095 | 2.24M |

Codex's `turn.completed` usage covers only part of its model calls (here about a fifteenth): every Codex token and cost
figure above taken from it is far too low, so "Codex leaner on Astra" is withdrawn. On real cost Codex is the costliest
of the three on Astra and very likely on Sol (its Sol runs shared a key with the others; not split). Its quality lead on
Astra (judge 7.50 against 6.75) stands. Codex's second run here ended on SubRouter's 402 "insufficient balance": the
account was empty ($0.03 left).

## Tried and dropped: reads cut at 12K characters, 2026-10-29 (bench only)

Why tazuna sends GPT-6 Astra twice Codex's input: its whole-file reads (13-30K characters) stay in a history every call
sends again, where Codex's command output reaches the model cut to ~10 KB. A/B with reads stopping at whole lines after
12,000 characters (`readcap.sh`, TAZUNA_READ_MAX, not kept): Astra input over the four tasks 9.25M against 9.17M (no
change; terraform -50%, caddy-quoted +73%), 13.9 against 17.1 min a run, and judge 6.00 against 6.75 (caddy-tls 3.5
against 5.0; Codex 7.50, pi 6.50 in the same pools). DeepSeek on LingAI: caddy-quoted 1.41M against 1.90M, caddy-retry
1.97M against 1.58M. Reads are not where the gap is; next: how many calls Codex makes and what each one carries, with one
key per harness so the account log splits them.

## 0.1.0 (2026-10-29): the model's reasoning no longer goes back with the history by default; MiniMax 70 to 9 min

0.0.85 sent each step's `reasoning_content` back on the Chat route. No SubRouter provider passes it to DeepSeek's model
(0.0.94-0.0.97 entry) and none bills it on a short history (DeepSeek, GLM-5.3 and MiniMax prompt tokens identical with
and without ~1K tokens of it), but MiniMax-M3.1-Flash reacted to its own long thinking by thinking longer: with it,
20K characters of reasoning per step and 3.7K output tokens a call, the prompt at 177K tokens by call 30; one run reached
910K tokens and failed on the context limit. Now it goes back only with TAZUNA_SEND_REASONING or when a provider demands
it (the existing fallback); 0.0.97's note of a long step's end stays. GPT on the Responses route is unaffected (its
encrypted reasoning items still go back).

| MiniMax-M3.1-Flash, caddy-quoted (foxrouter) | hidden | min | calls | input | output |
|---|---|---|---|---|---|
| 0.0.99 (v604) | 5/5 | 70.5 | 79 | 6.7M | 293K |
| 0.1.0 (v616) | 5/5 | 8.8 | 38 | 1.27M | 18K |

One run a side (MiniMax was then dropped as a target: too slow and costly for its result at max, and foxrouter cached it
23-81%). DeepSeek check on 0.1.0: caddy-quoted 5/5 in 9.7 min and 47 calls (0.0.97: 8.1, 52), caddy-retry 2/2 (27.5
min, through a foxrouter outage and a move to LingAI mid-run); no regression.

## The other models, 2026-10-29 (bench only)

Same four tasks, deepseek-style method: probe first (`bench/chatprobe.py` for the Chat and Anthropic routes,
`bench/respprobe.py` for Responses), one run per harness per task, judged blind per task with two passes.

GPT-6.1 Sol with tazuna 0.0.99 (`night-1029.sh`, two tazuna runs a task, judged with the earlier Codex and pi runs):

| | judge (mean of tasks) | hidden | min/run | $/run |
|---|---|---|---|---|
| tazuna 0.0.99 | 6.81 | 16/22 | 8.3 | 0.0126 |
| pi | 6.88 | 10/13 | 21.5 | 0.0130 |
| Codex | 6.50 | 10/13 | 20.4 | 0.0258 |

GLM-5.3 at max on a6aa (90% cached in the probe; kriora 20% and empty answers on the Anthropic route): judge tazuna 5.62
(4 runs), stock Claude Code 6.00 (3), pi 6.00 (3); hidden tied; tazuna 30 min a run against 33-36. tazuna best on
caddy-quoted (8.0 against 6.5/7.5), behind on caddy-retry (5.0 against Claude Code's 7.5): its own test check failed in
`caddytest/integration` and the fix round took 69 min and 29M input (a collision of parallel runs on the integration
tests' fixed ports is the guess; unconfirmed, the output kept was too short). Lost: Claude Code caddy-tls (provider
stream error after 112 min), pi caddy-retry (`find /` without a time limit for 2 h; pi's bash has none by default).

MiniMax-M3.1-Flash at max on foxrouter: not judged. Every harness slow (30-126 min a run, up to 845K output tokens for
Claude Code); passes where finished (caddy-quoted 5/5 tazuna and Claude Code, caddy-retry 2/2 all three, terraform 2/3
Claude Code); several runs lost to the context limit (tazuna, the cause of 0.1.0), pi's unretried `incomplete_stream`,
a provider gap, pi's 3 h limit and the 08:00 stop.

GPT-6 Astra at max on the shared OpenAI Pro pools (92% cached, ~$0.001 a call; laoliu billed 5x for 10x the
reasoning), tazuna 0.1.0 (`astra.sh`):

| | judge (mean of tasks) | hidden | min/run | calls | $/run |
|---|---|---|---|---|---|
| Codex | 6.88 | 8/11 | 9.7 | 70 tool actions | 0.047 |
| tazuna 0.1.0 | 6.38 | 8/11 | 17.1 | 32 | 0.090 |
| pi | 6.12 | 8/11 | 12.6 | 33 | 0.079 |

Codex leads on its own model: judge within noise, but half tazuna's input per run (0.7-1.4M against 1.3-4.6M) and
faster. tazuna won caddy-retry (9.0, fastest) and lost most on caddy-tls (32 min, $0.17, the same miss). Where tazuna
stands: ahead of Claude Code and level with pi on DeepSeek and Sol at a fraction of the time; level on GLM; behind Codex
on Astra on efficiency, not on hidden tests.

## 0.0.99 (2026-10-28): the exported-API rule narrowed to breaking changes; Sol's caddy-retry judge 5.30 to 7.75

0.0.90's line "Do not change exported APIs ... unless the task asks for it; changing unexported code is fine when you
update every caller" is now "Do not change or remove existing exported APIs ..., or add methods to exported interfaces,
unless the task asks for it; adding a new exported function, or a method on a concrete type, is fine."

Why: tazuna's Sol runs lost caddy-retry (below). A read of the diffs against the upstream tests (reproduced locally)
found one mechanism: every passing run (pi, Codex, upstream, all of tazuna's DeepSeek runs) gave `MatchExpression` a
new exported method; tazuna's Sol runs added nothing exported ("This keeps public APIs unchanged", v568), sorted the
matchers once in `Handler.Provision` instead, and edited the existing test helper to match, so their own tests passed
while the upstream tests, which build handlers "bypassing Provision" (the helper's own comment), never retried. Sol reads
the old line as "add nothing exported"; DeepSeek did not.

| gpt-6.1-sol, caddy-retry-match-expr | runs | judge (one pool, 2 passes) | hidden | suite broken | min | $/run |
|---|---|---|---|---|---|---|
| 0.0.98 (old line) | 5 | 5.30 | 8/10 | 2 | 11.8 | 0.0149 |
| narrowed line | 4 | 7.75 | 8/8 | 0 | 8.5 | 0.0113 |

+2.45 judge (pi 8.5, Codex 7.25 on the same task). A second lever tried beside it changed nothing (tests line "change
existing tests or test helpers only where the task changes what they check", "reuse existing code rather than copying
it", no plan rule for gpt- models): judge 5.83 against 5.83, hidden 4/6 against 5/6; dropped.

DeepSeek check (deepseek-v4.1-flash-1017 at max, foxrouter): prometheus, the task the line was written for, twice a side:
3/3 every run, judge 7.0 against 7.5 (inside the line), and neither narrowed run touched the `ExemplarStorage` interface
(both added an exported method on the concrete `CircularExemplarStorage`, which the line allows). The four panel tasks once
with the narrowed line: caddy-quoted 5/5 (4.9 min, 28 calls, against 0.0.97's 8.1 and 52), caddy-retry 2/2, caddy-tls
0/1, terraform 1/3: in 0.0.97's range.

## gpt-6.1-sol at max: stock Codex, pi and tazuna 0.0.97; pi leads, tazuna level with Codex, 2026-10-28 (bench only)

Step 3's GPT leg, with GPT's own harness: stock Codex CLI on an API key (`codexsub`: no ChatGPT login, an empty
CODEX_HOME per run, the key behind the relay), pi with its own catalog entry for gpt-6.1-sol (Responses API) and tazuna
0.0.97, all on SubRouter's shared OpenAI Pro pools (`bench/respprobe.py`: Pro 50 cached 88% over four conversations with
no errors at 1/3.7 of foxrouter's cost; LingAI and kriora showed no reasoning at max, three others billed a prompt other
than the one sent). One run per harness per task, caddy-retry twice; judged blind in one pool per task, two passes
(`judge.sol1028.tasks.jsonl`, `judge.sol1028b.*.jsonl`).

| task | Codex: hidden, judge, min | pi | tazuna |
|---|---|---|---|
| caddy-quoted-braces | 5/5, 8.5, 12.8 | 5/5, 9.0, 8.6 | 5/5, 8.5, 9.5 |
| caddy-retry-match-expr (2 runs) | 4/4, 7.25, 33.0 | 4/4, 8.5, 11.8 | 3/4, 4.75, 13.2 |
| caddy-tls-automate-names | 0/1, 4.5, 15.6 | 0/1, 4.5, 60.4 (outage) | 0/1, 5.5, 48.6 |
| terraform-import-foreach | 1/3, 5.0, 7.7 | 1/3, 4.5, 14.7 | 1/3, 4.0, 7.8 |
| judge (mean of tasks), hidden | 6.31, 10/13 | 6.62, 10/13 | 5.69, 9/13 |
| per run: calls, input, cost | 116 tool actions, 7.0M, $0.026 | 43, 2.6M, $0.013 | 42, 3.8M, $0.017 |

tazuna is level with Codex on quality (-0.6, inside the line) at ~0.7x its cost; it does not beat GPT's own harness, and
pi is ahead of both. The gap is caddy-retry, where tazuna on DeepSeek scored best: both of its Sol runs copied CEL's
placeholder-expansion code instead of reusing it, ran parsing on the hot path and edited existing tests (one changed a
test helper's signature, which broke the upstream tests' build). pi's two were the closest to the reference. Sol against
DeepSeek in the same harnesses: 40-70% fewer calls and 3-8x less output for the same hidden tests, ~2x slower calls, and
about the same cost per run at the shared pools' prices.

Bench fixes on the way: pi's and Codex's parsers threw away two finished runs over one call each had retried (a run fails
now only on its last message or a failed turn); a pool outage (15:38-15:50, `shared_route_recovering`) ended two runs
outright (0.0.98 above); leakscan.py counted a `git clone https://github.com/...` line in CONTRIBUTING.md, read by six
runs, as a fetch (a fetch now counts only in a command the agent ran).

## 0.0.98 (2026-10-28): a conversation whose shared ChatGPT pool goes down moves to another pool (no metric)

SubRouter's shared OpenAI Pro pools (gpt-6.1-sol at ~2% of OpenAI's price, the cheapest Sol route) go down for minutes
at a time: 503 `shared_route_recovering`, Pro 50 from 15:38 to after 16:00 during the Sol panel. A key listing several
pools sends a new conversation to one that is up (tested: Pro 50 alone 503, Pro 50 + 52 4/4). A running conversation stays
on the pool whose account wrote its encrypted reasoning, and while that pool is down every call fails 503
`responses_source_unavailable` ("original conversation supply is currently unavailable"): it ended a tazuna, a pi and a
Codex run. tazuna now takes that error at once (no ~16 minutes of retries), drops the encrypted reasoning items, which only
that account can read, takes a new cache key and sends the call again: the conversation goes on in another pool of the
key, its visible text and plan notes intact, the first call there uncached (`conversation_moved` in the transcript).
Route switching (0.0.79) already dropped reasoning items the same way. Two tests: the move itself, and one request
only against a stub that answers the error. Normal runs never reach this path, so nothing to measure; it shows on the
next pool outage.

## Earlier runs audited for reading other runs' work: no kept or dropped version changes, 2026-10-28 (bench only)

leakscan.py now has a `peer` channel: a tool call that reads another run's work tree (`rw-...-vN@`) or a harness's logs
(`peer-listed` when it only lists them; `peer-blocked` from v526, where the jail refuses the read; `test_leakscan.py`).
Over every transcript, 19 runs read; leaked() leaves them all out of summaries and the judge from now on. The scored ones
from v300 on, and what they fed:
- v349 (0.0.85 A/B, rclone r1, 3/3) read its pair's diff (v348). Without the pair, 0.0.85's judge gain is +1.1 on four
  pairs instead of +1.5 on five; and 0.0.94-0.0.97 found its mechanism reaches no model through SubRouter anyway.
- v405 (round11, caddy-retry) read v309's whole diff. 0.0.90 was kept on -21% turns with the judge within noise: holds.
- v439 (round12, 0.0.92 prometheus, 2/3) diffed and read the 0.0.90 run beside it (v430). That round was read as noise.
- v449 (single-session provider test) read v309's and v391's diffs: a speed test, no quality decision.
- v376 (0.0.85 prometheus) saw other runs' changed-file lists; v381 ran a test in another tree while chasing a Go
  setting; v382 looked for sessions in a path that does not exist. Left out too.
- Before v300: v53 and v117 (old rounds).

## tazuna 0.0.97, stock Claude Code and pi with DeepSeek: same quality, tazuna 2-3x cheaper and faster, 2026-10-28 (bench only)

pi 1.4.0 as the third harness (`pi-sub` in run.py): stock pi with its own catalog entry for DeepSeek V4.1 Flash (thinking
format, levels, compat), only SubRouter's URL and model id changed, a fresh agent dir per run. One change from stock: its
retry patience raised to tazuna's (11 retries, up to 120 s apart): with pi's 3 retries in ~14 s, SubRouter 503s (CPU
overload, upstream quota) ended three runs at 27-45 min, and one more ended after the 11. Its key goes through a localhost
relay (below). deepseek-v4.1-flash-1017 at max on foxrouter, the same four tasks, two pi runs each, today; tazuna 0.0.97 ran
beside it at the same time (two runs a task), next to last night's tazuna and Claude Code runs. All judged blind in one pool
per task, two passes (`judge.pi1028.*.jsonl`, `judge-pi.sh`). Valid runs only (see the correction below); runs from v526 on
ran in the closed jail.

| task (runs: tazuna 4, Claude Code 2, pi 2) | tazuna: hidden, judge, min/run | Claude Code | pi |
|---|---|---|---|
| caddy-quoted-braces | 20/20, 8.50, 8.1 | 10/10, 8.25, 12.9 | 10/10, 7.25, 14.7 |
| caddy-retry-match-expr | 8/8, 8.00, 11.1 | 4/4, 8.00, 17.0 | 4/4, 8.25, 25.9 |
| caddy-tls-automate-names (tazuna 3) | 0/3, 4.83, 12.0 | 0/2, 6.00, 56.6 | 0/2, 4.50, 15.4 |
| terraform-import-foreach | 6/12, 5.50, 6.4 | 3/6, 4.75, 24.6 | 2/6, 5.00, 24.1 |
| all | 34/43 (79%), 6.83 over 15 | 17/22 (77%), 6.75 over 8 | 16/22 (73%), 6.25 over 8 |
| per run: minutes, calls, input, output, cost | 9.2, 48, 2.0M, 39K, ~$0.008 | 27.8, 132, 7.6M, 149K, ~$0.018 | 20.1, 70, 5.2M, 84K, ~$0.023 |

(cost: tokens at the same SubRouter prices for all three; pi and tazuna share one key and request path, so the account log
cannot split them.) Quality is level: the judge spread (6.25-6.83) is inside the 0.75 line, and so are hidden tests. tazuna
takes a third of Claude Code's time and a half of pi's, and costs ~0.45x Claude Code and ~0.35x pi. Same time of day:
pi against tazuna today 16/22 vs 16/22, judge 6.25 vs 6.44, 20.1 vs 9.3 min; Claude Code against tazuna last night
17/22 vs 18/21, 6.75 vs 7.29. pi is the costliest of the three: one caddy-retry run took 44 min, 114 calls and 16M input
for the same 2/2 tazuna got in 8 min. pi's two terraform passes (3/3 each) were the ones that read the fix (below); in
the jail it scored 1/3 twice, as tazuna did today.

Bench hardening in the same round: each harness gets only its own credentials (models grep `env` for Go and proxy settings,
and the output goes to the provider: four SubRouter keys did, pi's own and three tazuna runs never used; tazuna already drops
its own key from its tools' environment). pi keeps its key where its tools can read it, so it holds a dummy and a relay in
run.py, outside the jail, adds the real one.

## Correction to the entry below: one tazuna run had read Claude Code's work; the bench jail now stops that, 2026-10-28 (bench only)

tazuna's one caddy-tls pass (v504, judge 9) is out. It ran `git diff` in the work tree of the Claude Code run beside it
(v505) and copied test files from the tree of a killed Claude Code run (v462) that was still in TMPDIR. The other 15 runs
of the panel read no other run's files. Without v504:

| | tazuna 0.0.97 | Claude Code |
|---|---|---|
| caddy-tls-automate-names | 0/1, judge 3.5, 13.1 min | 0/2, 5.5, 56.6 min |
| all | hidden 18/21 (86%), judge 7.14 over 7 runs | 17/22 (77%), 6.62 over 8 |
| per run | 9.0 min, ~$0.006 | 27.8 min, ~$0.019 |

tazuna is ahead on three tasks of four, not every task: Claude Code's judge is higher on caddy-tls. The judge gap overall
(+0.52) is under the 0.75 line. Per run tazuna is 3.1x faster and ~3.1x cheaper (cost: the account log's $0.054 less
v504's 22% token share). The main item's step 1 holds on hidden tests, cost and time, not on a judge margin.

Found while adding pi as the third harness, which showed three holes in the bench, all closed in `run.py` (tested with
tazuna, pi and stock Claude Code making real calls inside the jail):
- Network: the proxy refused GitHub, but `curl --noproxy '*'` went around it; pi's model fetched the fix commit that way
  (v514). The jail now refuses every outbound connection that is not to localhost (the proxy, local test servers).
- Other runs' work trees: readable in TMPDIR, both a pair's other half and trees of killed runs (34 were left). A run now
  reads only its own tree among `rw-*`; the old trees are deleted.
- Transcripts: the bench writes pi's and Claude Code's next to their HOME, and tazuna's sessions are in its HOME; pi v518
  found and mined v514's transcript. The jail lets a run list and write those folders, not read the files.
leakscan.py caught v514 (web) and v518 (web, through v514's transcript); it does not look for reads of other runs' trees,
which only a search of every panel transcript found. Runs before v492 were not checked for that.

## tazuna 0.0.97 against stock Claude Code with DeepSeek: better on every task, 2.8x cheaper, 2.3x faster, 2026-10-28 (bench only)

(Corrected above: without the tazuna run that read Claude Code's work, tazuna is ahead on three tasks of four.)

The roadmap's main item, step 1. `night-1028.sh`: deepseek-v4.1-flash-1017 at max, both harnesses on foxrouter
(tazuna-vet-4; LingAI does not serve SubRouter's Anthropic route), two pairs at a time, two runs a side on four tasks
(two of them hard ones whose hidden tests split runs). Claude Code is the official CLI with its own prompt and tools and an
empty config dir (`cc-sub`). Judge: one pool per task, two passes (`judge.night1028.*.jsonl`; terraform and caddy-tls
re-judged with Claude Code in the pool, `judge.night1028b.*.jsonl`, after the leak scan learned WebFetch's refusal).
Leak scan clean: four Claude Code runs tried GitHub (curl, git ls-remote, WebFetch), all refused.

| task (2 runs a side) | tazuna: hidden, judge, minutes, turns, input, output | Claude Code |
|---|---|---|
| caddy-quoted-braces | 10/10, 8.75, 7.6, 52, 1.92M, 35K | 10/10, 8.25, 12.9, 74, 3.62M, 66K |
| caddy-retry-match-expr | 4/4, 8.0, 10.9, 47, 2.26M, 53K | 4/4, 7.75, 17.0, 100, 4.66M, 66K |
| caddy-tls-automate-names | 1/2, 6.5, 23.6, 94, 6.13M, 62K | 0/2, 5.5, 56.6, 218, 16.0M, 335K |
| terraform-import-foreach | 4/6, 6.5, 6.6, 38, 1.21M, 31K | 3/6, 5.0, 24.6, 133, 5.90M, 129K |
| all | hidden 19/22, judge 7.44, 1.6 h, $0.054 | 17/22, 6.62, 3.7 h, $0.151 |

(minutes to output: means per run; cost: the account log, foxrouter key, split by request path.) tazuna is ahead on
every task: judge +0.82 (over the 0.75 line at 8 runs a side, short of the 12 the threshold is set for), hidden 19 against
17, 2.8x cheaper, 2.3x faster, 0.38x the input, 0.30x the output. Same model, same provider, same night. Next: pi, the
minimal open harness, as the third in the same panel; then a second model (GLM or MiniMax, which also recommend Claude
Code).

## 0.0.94-0.0.97 (2026-10-27/28): the model's reasoning, found missing and kept as a note; -63% cost, -61% time

The fast panel against stock Claude Code (deepseek-v4.1-flash-1017 at max on foxrouter, side by side) turned up four
things, one version each:
- 0.0.94: foxrouter streams DeepSeek's reasoning as `reasoning`, not `reasoning_content`; tazuna kept none of it. Now both.
- 0.0.95: the transcript records each step's reasoning (a `reasoning` event, never sent; leakscan.py skips it).
- No provider passes earlier reasoning to the model: a code word planted in sent-back reasoning was never recalled,
  through foxrouter and LingAI, Chat and Messages API, with a tool call in between or not. 0.0.85's reasoning-back
  reaches no model through SubRouter. Without its plan tazuna's model worked out the same design again at every new
  finding: six times on one caddy-quoted run, 13-26K characters each; it had 41 calls over 5K output tokens where
  Claude Code had 8 (72% of its output). Ruled out on the way: the API path (identical reasoning on identical history),
  a brevity line, tazuna's own test check.
- 0.0.96: a prompt line asking the model to write its plan in the reply: ignored (14 heavy steps against 17).
- 0.0.97: the end of any step that reasoned over 4000 characters (its last 2500) goes into that turn's reply in the
  history, once, so the cached history stays the same.

`keep1.sh`, 0.0.97 against 0.0.96 side by side (tasks set, foxrouter):

| | caddy-quoted 0.0.97 | caddy-quoted 0.0.96 | terraform 0.0.97 | terraform 0.0.96 |
|---|---|---|---|---|
| hidden | 5/5 | 5/5 | 1/3 | 1/3 |
| turns | 50 | 92 | 48 | 67 |
| time | 533 s | 1354 s | 533 s | 1376 s |
| input / output | 1.73M / 44K | 3.97M / 152K | 1.54M / 40K | 2.94M / 166K |
| heavy steps (reasoning over 12K chars) | 2 | 15 | 4 | 21 |
| est. cost (account log, split by tokens) | $0.006 | $0.016 | $0.006 | $0.016 |

Claude Code on the same tasks earlier: caddy-quoted 5/5 in 101-108 turns, 17-19 min, 4.4-5.6M input, 86-92K output;
terraform 1/3 in 123 turns, 28 min, 6.0M input, 117K output. Single runs; two a side and the judge next.

Fast panel before the fix (tazuna 0.0.93/0.0.94 against Claude Code, `ccpanel*.sh`): caddy-quoted both 5/5 (tazuna
slower: 26-30 against 15-17 min); terraform tazuna 2/3 against 1/3 (tazuna ~2x the cost); caddy-tls both 0/1 (tazuna 66
min, Claude Code 48); prometheus-duration tazuna 0/1 in 2.2 h with 1.06M output, Claude Code 1/1 in 2.5 h with 1.11M.
foxrouter holds about three conversations in the Chinese evening (52-71% cached at five to seven) and four at night.

## tazuna against Claude Code with DeepSeek, first task; single sessions per provider, 2026-10-27 (bench only)

The roadmap's main item, step 1: the same model in tazuna's own loop and in stock Claude Code (the official CLI, its own
prompt and tools, a fresh config dir: no user settings, plugins or hooks), on SubRouter's Anthropic route
(`run.py` harness `cc-sub`; a local stub showed only the SubRouter key goes out, no login token). LingAI does not serve
that route for 1017 (404 "API endpoint not found"); foxrouter, kriora, a6aa, relai and fate86 do, so both ran on
foxrouter (`ccsub2.sh`, caddy-retry, deepseek-v4.1-flash-1017 at max, side by side; `judge.oct.ccsub1.jsonl`).

| | tazuna 0.0.93 (v455) | Claude Code (v456) |
|---|---|---|
| hidden | 2/2 | 2/2 |
| judge | 7.5 | 7.5 |
| turns | 74 | 90 |
| time | 808 s | 1179 s |
| input (cached) | 3.82M (91%) | 8.74M (94%) |
| output | 61K | 81K |
| cost (account log) | $0.0138 | $0.0214 |

Same quality, -36% cost, -31% time, -56% input on one task; tazuna on LingAI at the same time: 2/2, judge 9, 50 turns.
Claude Code sends ~10-17K tokens of prompt and tools with every call against tazuna's ~2K. Next: more tasks, two runs at
a time (not fourteen) so neither provider throttles.

Single sessions (`single2.sh`, one conversation per provider, caddy-retry then gitea, 11:57-13:38, Chinese evening):
all 2/2. Per call from the account log: relai 94% cached, 24 s, $0.00006; LingAI 93%, 9 s, $0.00014; kriora 59%, 41 s,
$0.00024; fate86 81%, 13 s, $0.00026; a6aa 46%, 31 s, $0.00039. Judge (two tasks, `judge.oct.single2.jsonl`): a6aa 8,
relai 7.75, LingAI 7.25, kriora 6.75, fate86 5. fate86's caddy-retry run took 62 minutes where it took 5 an hour
earlier. Only relai is cheaper than LingAI, at 2.5x the time a call; no separate cheap mode for now.

## 0.0.93 (2026-10-27): SubRouter streams again; cheap providers only for single sessions

SubRouter's gateway cuts an unstreamed reply at ~125 s with a 524 (not billed): a counting question at max effort, four
calls per mode, failed unstreamed every time on LingAI and fate86 and streamed through (LingAI 140-163 s, fate86
286-348 s, both ~90K characters of reasoning). Every long reasoning call waited two minutes before 0.0.92 sent it again
streamed. The only reason to start unstreamed was a6aa, which turned out to be the slowest; streaming is back.

`cacheprobe.py` with CACHE_CONC=4 (four conversations at once per provider, replies up to 2000 tokens; $0.34):

| provider | cached | failed | median s/call | real $/M input |
|---|---|---|---|---|
| LingAI | 100% | 0 | 14 | 0.0017 |
| foxrouter | 96% | 0 | 15 | 0.0024 |
| kriora | 87% | 1 | 16 | 0.0019 |
| relai | 100% | 4 | 28 | 0.0003 |
| fate86 | 100% | 15 | 45 | 0.0004 |
| a6aa | 92% | 51 | 36 | 0.0011 |
| tokenx | 36% | 35 | 36 | 0.0118 |
| o2oai | 38% | 42 | 37 | 0.0114 |

(The probe's "tokens per second" divided short outputs by whole-call time and is not generation speed; the counting
question gives that: fate86 about half LingAI's.) One conversation (`single1.sh`, caddy-retry, 0.0.93 streamed, at the
same time): fate86 alone 35 turns, 293 s, 92% cached, $0.0025, 2/2, judge 7; LingAI 41 turns, 384 s, 95%, $0.0039, 2/2,
judge 7 (`judge.oct.single1.jsonl`). A cheap provider holds up for one session (-36% here) and not under parallel runs;
LingAI stays the route key's provider.

Endpoints (20 interleaved calls each): `subrouter.ai` and the Cloudflare CDN `ai.orbitlink.me` reach the API in the same
0.31 s (median, /models); a small chat call's first byte 2.79 s and 2.44 s; the EU West Railway relay adds ~0.13 s
(0.44 s). Under 2% of a 14-45 s call: no change.

## 0.0.91-0.0.92 (2026-10-26/27): SubRouter unstreamed; route cache judged from call 20, 524 retried streamed

- 0.0.91: calls to SubRouter start unstreamed, like UnoRouter's (streamed again after a 413 or an empty reply).
- 0.0.92: a route's cache is judged from its 20th call (0.0.79 judged the first 10, which start cold: LingAI itself
  cached 45-98% there and 84-100% over the next 10, and all seven a6aa runs of round12's first start left at call 10);
  an unstreamed call the gateway cuts with a 524 (SubRouter's Cloudflare, ~100 s) goes again streamed.

`round12.sh` / `night-1026b.sh` overnight: all seven tasks once each, 0.0.90 streamed on the LingAI route key (v420-v432,
even) against 0.0.92 unstreamed on a key limited to a6aa with the LingAI route key behind it (v434-v440). Leak scan
clean; judge `judge.oct.round12.jsonl`.

| | 0.0.90, LingAI streamed | 0.0.92, a6aa then LingAI, unstreamed |
|---|---|---|
| judge (7) | 6.21 | 6.93 |
| hidden | 13/22 | 21/22 |
| turns | 656 | 448 (-32%) |
| cached (runs) | 93% | 90% |
| est cost / hours | $0.124 / 11.1 h | $0.111 / 8.0 h |

- a6aa under seven runs at once: calls took ~100 s (unstreamed calls ran into the 524 and went again streamed) and
  cached 22%; every run left it for LingAI at calls 10-17, on speed this time, not on the cold start. With three runs
  at once the evening before it cached 87% at 1/4 of LingAI's cost per call. A cheap provider with little capacity:
  not a default for parallel runs.
- LingAI unstreamed against streamed over the night: 93% cached both, $0.00022 against $0.00026 a call. Unstreamed is no
  worse on LingAI and is what a6aa-like providers need; kept.
- The judge and hidden-test gap is between single runs on different routes and versions whose changes do not touch
  the model's work (streaming, route rules); read as noise, with 0.0.90's 6.21 against its 6.57 in round11.

## 0.0.90 (2026-10-26): the own loop keeps exported APIs unless the task asks; same judge, -21% turns

One prompt line: "Do not change exported APIs (public functions, methods, interfaces and types other packages use)
unless the task asks for it; changing unexported code is fine when you update every caller." In sigprobe.py's replay it
halved how often DeepSeek planned to add a method to prometheus's exported ExemplarStorage interface.

`round11.sh` (v400-v413): all seven tasks-oct tasks once each, 0.0.89 against 0.0.90, fourteen at once; judged in one
pool per task with the a6aa runs below (`judge.oct.round11.jsonl`). Leak scan clean (v402 and v409's GitHub tries were
refused; the scan now reads curl -f's 403 and a curl that printed nothing as refused). $0.43 on the account.

| task | 0.0.89: judge, hidden, turns | 0.0.90 |
|---|---|---|
| rclone | 8, 3/3, 159 | 4, 1/3, 68 |
| caddy-unix | 5, 0/7, 44 | 9, 7/7, 32 |
| caddy-retry | 9, 2/2, 55 | 7, 2/2, 49 |
| gitea | 5, 2/2, 35 | 7, 2/2, 48 |
| lazygit | 7, 3/3, 110 | 8, 3/3, 71 |
| prometheus | 6.5, 3/3, 76 | 5, 2/3, 79 |
| telegraf | 6, 2/2, 69 | 6, 2/2, 87 |
| all | judge 6.64, hidden 15/22, 548 turns | 6.57, 19/22, 434 (-21%) |

Judge within noise; none of 0.0.90's lower scores comes from the rule (rclone read --links per call instead of at
construction; caddy-retry hardcoded proxy placeholder names). Its prometheus run tracked exemplar times on the series
as the reference does, with no interface change. Kept.

**Provider and streaming (bench only).** `cacheprobe.py` replayed a real history through each vetted provider,
unstreamed: fate86 100% cached, a6aa 98%, tokenx 99%, o2oai 97%, relai 97%, kriora 95%, foxrouter 96%, LingAI 84%;
stableai down. Real runs then disagreed for a6aa streamed and agreed unstreamed: 0.0.89 on rclone, caddy-retry and
telegraf through a key limited to a6aa, streamed (`a6aa1.sh`, v414-v416) and with TAZUNA_STREAM=0 (`a6aa2.sh`,
v417-v419), next to round11's LingAI runs. From the account log over the whole runs:

| route | calls | cached | per call | per M input |
|---|---|---|---|---|
| LingAI, streamed (round11) | 987 | 86% | $0.00038 | $0.0041 |
| a6aa, streamed | 192 | 73% | $0.00018 | $0.0032 |
| a6aa, unstreamed | 229 | 87% | $0.00010 | $0.0018 |

a6aa caches streamed calls badly and unstreamed ones like LingAI, at ~1/4 of the cost per call. Judge on the same three
tasks: a6aa 7.17 streamed, 6.33 unstreamed (3 runs each) against LingAI's 0.0.89 runs 7.67; hidden 12/14 against 7/7.
Single runs, inside noise; no unstreamed call failed. Next: SubRouter unstreamed by default, a6aa as the first route
with LingAI behind it (0.0.79's route switching), measured on all seven tasks.

## 0.0.89 (2026-10-26): tazuna's own test check reports a run past its 600 s limit as no result, not a failure

Under four prometheus runs at once the whole tsdb package needs over 600 s; the kill went back to the model as a test
failure, and round9's runs spent their remaining hours fixing bugs that were not there. Now the run ends unverified
(`claimed` in the run log), with no fix round; the UI shows "timed out after Ns · not verified".

`round10.sh` (v396-v399): prometheus, 0.0.88 against 0.0.89 twice each, four at once; judged in one pool with
round8/round9's prometheus runs (`judge.oct.round10.jsonl`). Leak scan clean (v396's GitHub tries were refused; the scan
now reads an empty fetch result as refused). $0.23 on the account.

| run | check | turns | time | hidden | judge | est. cost |
|---|---|---|---|---|---|---|
| v397, 0.0.89 | killed at 653 s: ends unverified | 112 | 54 min | 3/3 | 6.5 | $0.045 |
| v399, 0.0.89 | killed at 621 s: ends unverified | 83 | 55 min | 3/3 | 7 | $0.051 |
| v396, 0.0.88 | killed at 606 s, "failed": a fix round, then passed in 328 s | 92 | 77 min | 3/3 | 6.5 | $0.065 |
| v398, 0.0.88 | passed in 527 s | 75 | 25 min | 0/3 (gc signature) | 3 | $0.030 |

Both 0.0.89 runs met the limit and stopped there with all hidden tests passing: nothing hidden by the early end. The
0.0.88 run in the same spot spent a fix round (8 turns, ~20 min) on code that already passed; in round9 that loop ran
to the 3 h limit. Same pool, all prometheus runs since the go.work fix: 0.0.87 6.1 (4), 0.0.88 4.5 (6), 0.0.89 6.75 (2);
the low scores are the gc-signature runs (hidden tests do not compile), not a version.

## 0.0.88 (2026-10-26): bash takes a timeout up to 1800 s; polling gone, prometheus -32% turns, judge mixed (open)

At a fixed 120 s the model ran prometheus's slow tests in the background and polled them (`sleep 115; tail`), one turn
per poll with the whole history sent again: 33-47 polls and 4-5 timeouts a run in round7. `bash` now takes `timeout`
(seconds, default 120, up to 1800), its description says to give one for long builds and test runs, and a timeout says
to give a larger one.

`round8.sh` (v381-v390): prometheus 0.0.87 (tz-v85's binary, same code) against 0.0.88 twice each, and 0.0.88 once on
the other six tasks, judged in one pool with round7's 0.0.85 runs (`judge.oct.round8.jsonl`). `round9.sh` (v392-v395):
prometheus twice each again, after the bench fix below (`judge.oct.round9.jsonl`, all eight prometheus runs in one
pool). deepseek-v4.1-flash-1017 at max on the vetted route key; leak scans clean. Cost at the fixed round price.

| | 0.0.87 | 0.0.88 |
|---|---|---|
| prometheus, 4 runs each | judge 6.0 (6, 6.5, 3.5, 8), hidden 3/4 runs, 937 turns, $0.608, polls 10-25 a run | judge 4.0 (3, 2.5, 3.5, 7), hidden 1/4, 634 turns (-32%), $0.382 (-37%), no polls |
| six other tasks, 1 run each | (0.0.85, round7) judge 6.58, hidden 11/19 | judge 7.33 (+0.75), hidden 19/19 |

- Every prometheus failure is the same mistake: a changed `stripeSeries.gc` signature that the hidden tests (and the
  base tests) call. 0.0.88 made it 3 times in 4, 0.0.87 once, Opus v34 once in 2: p = 0.24 for 3/4 against 1/4, and
  nothing in the change touches that design choice (it is made before any long test run). The six other tasks gained
  +0.75 on runs from different days. Pooled over ten runs a side: 6.0 against 6.35, within noise; turns and cost lower.
  Kept, with prometheus as the open question: the next step is a measured prompt line against changing the signatures
  of existing functions the code and tests call (5 of 12 prometheus runs, DeepSeek and Opus, failed on it).
- Decision probe (`sigprobe.py`, $0.08): v384's history up to its first edit, the model asked for its plan 10 times per
  arm. Extra argument to `stripeSeries.gc`/`gcSeries`: 0.0.87 9/10, 0.0.88 7/9, 0.0.88 with a rule against changing
  existing signatures 9/10. So the tool text does not drive it; it is the model's default design from that code (an
  unexported method, all callers updated, which compiles; it fails only the PR's white-box tests). The rule did halve
  the riskier change, a method added to the exported `ExemplarStorage` interface (avoided 3/10 without, 6/10 with).
- Three round9 runs (v392-v394) hit the 3 h limit while tazuna's own check reran the whole tsdb package: under four
  runs at once it took over 600 s, and tazuna's verify counts its own 600 s kill as a failure, so the model hunted bugs
  that were not there (v393 and v394 twice). Scored by hand from their partial diffs; v393 had stashed its changes to
  test the base when stopped, its diff rebuilt by replaying its 38 edits (matches its last `git diff --stat`). Next for
  tazuna: a verify run killed at its limit reports "no result", not a failure.
- Bench fix: since the 2026-10-24 module-cache isolation `GOFLAGS=-mod=mod` made go refuse to run in the four prometheus
  tasks (workspace mode) until the agent deleted go.work; runs that kept it scored 0 hidden tests (v383, corrected to
  3/3), runs that deleted it were marked down for "unrelated go.work changes". Workspace repos now run without it.
- LingAI's cache: about 15% of large calls missed and made ~71% of round9's cost; the same history came back counted
  as ~135K or ~180K tokens, two upstream backends with their own caches. Not ours; a longer per-provider cache check is
  the next routing step.
- UnoRouter's a7-supplier group for 1017 (v391, caddy-retry): ~8x cheaper a turn than SubRouter but ~5x slower; its
  price rose 1.6x mid-run and uno_run.sh stopped it (81 turns, $0.0041). A fallback, not a default.

## 0.0.87 (2026-10-26): 0.0.85's reasoning back again (all of it); 0.0.86's window measured worse; 0.0.85 -55% cost on 7 tasks

0.0.86 sent back only the last 8-24 turns' reasoning, to cut the input that 0.0.85's full reasoning seemed to add. One
round of all seven tasks-oct tasks, 0.0.84 (no reasoning back) against 0.0.85 (all) against 0.0.86 (window)
(`round7.sh`, `round7b.sh`, v360-v380), deepseek-v4.1-flash-1017 at max on the vetted route key without the watcher, so
each run kept its provider. Leak scan clean (only GitHub tries the proxy refused). Judge `judge.oct.round7.jsonl` and
`judge.oct.round7p.jsonl` (two passes; anchors Opus v34, Codex Luna). Cost at one fixed price ($0.02/M uncached input,
$0.0004/M cached, $0.08/M output) so the provider does not skew it; the round spent $0.96 on the account.

| task | 0.0.84: judge, hidden, turns | 0.0.85 | 0.0.86 |
|---|---|---|---|
| rclone | 8, 3/3, 247 | 8, 3/3, 110 | 6, 3/3, 123 |
| caddy-unix | 8.5, 7/7, 63 | 4.5, 0/7, 66 | 4.5, 0/7, 107 |
| caddy-retry | 7, 2/2, 66 | 7.5, 2/2, 63 | 8, 2/2, 74 |
| gitea | 7, 2/2, 65 | 8, 2/2, 38 | 7.5, 2/2, 37 |
| lazygit | 7.5, 3/3, 179 | 7, 3/3, 176 | 6.5, 3/3, 89 |
| telegraf | 5, 1/2, 150 | 4, 1/2, 75 | 6, 2/2, 121 |
| prometheus | stopped at 3 h, 352 turns | 5.5, 3/3, 200 | 4.5, 3/3, 235 |
| 6 tasks (not prometheus) | judge 7.17, 770 turns, output 1.54M, input 6.69M uncached + 65.8M cached (90.8%), $0.283 | 6.50, 528, 0.49M, 3.66M + 38.5M (91.3%), $0.128 | 6.42, 551, 0.69M, 4.70M + 35.4M (88.3%), $0.163 |

- 0.0.84's judge lead is caddy-unix alone: its 7/7 is one of two passes in the last 15 caddy-unix runs, and 0.0.84
  failed it 0/7 twice the day before (v350, v356). The failing runs rebuild the listener's internal types, which the
  hidden white-box tests compile against. On the other five tasks: 6.90, 6.90, 6.80.
- 0.0.85 against 0.0.84: judge -0.67 (within noise, all of it caddy-unix), turns -31%, output -68%, cost -55% (-54%
  without rclone's 247-turn 0.0.84 run). 0.0.84 did not finish prometheus in 3 h; 0.0.85 did in 200 turns.
- Correction to 0.0.85's "+25% cost": that A/B ran with `subrouter.py watch`, whose provider moves cold-started the
  caches. Without it 0.0.85 caches as much as 0.0.84 and its fewer turns make it much cheaper.
- 0.0.86's window: each step changed the history and lost cache (88.3%), and output rose 40% over 0.0.85; judge -0.08 on
  six tasks and -1 on prometheus, cost +27%. Reverted: 0.0.87 is 0.0.85's code.

Seen on prometheus: all three versions ran the slow tests in the background and polled them (`sleep 115; tail ...`), one
turn per poll with the whole history sent again. Next to measure.

## 0.0.85 (2026-10-25): DeepSeek's reasoning back in the history; judge +1.5, turns -30%, output -63%, cost ~+25%

Where tazuna's turns before green went on rclone (clean 0.0.83/0.0.84 runs against OpenCode's): without its earlier
reasoning DeepSeek re-planned on every turn, 15-34 turns a run of 8-26K output tokens followed by one small edit, and
rewrote its own code (one file 7 times, 20 "final rewrite" announcements in a run); OpenCode keeps the reasoning, plans
once and edits each place once (73-82 turns against 168-217).

- The own loop sends `reasoning_content` back with the history by default (Chat Completions); a provider that refuses
  the field gets the history without it for the rest of the route (the reverse fallback, for one that demands it, stays).
  `TAZUNA_DROP_REASONING` turns it off.
- A failed `edit` without `old` says so; no "nothing changed" note when one command writes, runs and deletes a probe test.

A/B against 0.0.84 (`reason1.sh`, v348-v359), deepseek-v4.1-flash-1017 at max on the vetted route key, 2 rounds side by
side. v353 (0.0.85, caddy-retry round 1) read the reference patch from a git worktree of this repo left in ~/bench-homes:
excluded with its pair, the worktree removed, the sandbox now refuses any `bench/realwork` path and any `solution.patch`.
Judge `judge.oct.reason1.jsonl` (two passes; anchors Opus v34 4.5-9, Codex Luna 7).

| task | 0.0.84: judge, hidden, turns, output | 0.0.85: judge, hidden, turns, output |
|---|---|---|
| rclone r1 | 5.5, 2/3, 207, 454K | 8.5, 3/3, 236, 211K |
| caddy-unix r1 | 5, 0/7, 118, 318K | 5, 0/7, 47, 93K |
| rclone r2 | 4, 2/3, 145, 506K | 8, 3/3, 121, 178K |
| caddy-unix r2 | 4, 0/7, 172, 314K | 5, 0/7, 39, 89K |
| caddy-retry r2 | 8, 2/2, 75, 130K | 7.5, 2/2, 57, 57K |
| 5 pairs | judge 5.3, turns 717, output 1.72M, input 15.6M uncached + 50.1M cached | judge 6.8, turns 500, output 0.63M, input 26.5M + 58.0M |

The judge gain (+1.5, over the ±0.75 threshold) is rclone's: both 0.0.84 runs there passed 2 of 3 hidden tests and both
0.0.85 runs all 3. Input grows with the reasoning in the history and is cached less (69% against 76%): at LingAI's
prices (cache read assumed ~10% of input) about +25% a run, fractions of a cent; worth it for the quality. Next to try:
keeping only the last turns' reasoning, for the same planning at less input.

## SubRouter routes through the account API: vetted provider keys, live drops, 2026-10-25 (bench only)

SubRouter picks the provider per call from a key's settings (subscribed providers, price, its own stability and
cache-rate weighting); a request cannot name one. Its account API (system access token, `~/.subrouter-account`) can:
`bench/subrouter.py` reads the per-call log (provider, cached tokens, cost: what the CSV exports showed), the providers of
a model with prices, and creates keys limited per model to providers.

- **Vetting** (`subrouter.py vet MODEL`): each provider up to 3x the cheapest input price, through a test key limited to it
  (four at once): an answer, a long reasoning call, identity, and the log for who really served it. Without the cache
  test: its 6 short calls were wrong both ways (FoxRouter 99% in the check, 40-73% in the run after it; LingAI 15% in
  the check, 78-88% in runs). deepseek-v4.1-flash-1017: 10 of 13 pass (QuqiAI and GETAPI answer the long question with
  a tool message, ModelShare over 15 minutes); ~$0.03 for all. A first night's vetting lost 9 providers to transport
  errors (connection resets, 400s that a morning rerun did not show): errors are now retried, not failed.
- **Route key** `tazuna-route-<model>`: limited to the providers that passed; `subrouter.py watch` reads the log during
  runs and drops a provider whose last 15 calls cached under 70%.

Route test 1 (`routes1.sh`, v341-v346, 0.0.84, 1017 at max): default key against the route key, side by side, $0.27.
SubRouter sent both keys to LingAI only (548 calls, 94-95% cached): same tasks results (rclone 3/3 at 217 vs 201
turns, caddy-unix 0/7 at 116 vs 71, caddy-retry 2/2 at 83 vs 89), nothing to drop. A forced switch (v347: a test key
with a6aa and LingAI, cache weighting off, so the cheaper a6aa should come first) sent all 47 calls to LingAI as well:
SubRouter's own ordering (stability first) already avoided a6aa, so the run was stopped. Today the key limits matter
for keeping out providers SubRouter does pick (PixStudio at 5x the price, a6aa at 13-22% cached, both on 2026-10-24);
the live drop has yet to fire on a real run.

## Opus gate on 0.0.83, clean: still no better than DeepSeek alone, 2026-10-25 (bench only)

The first gate test (2026-10-22, judged 6.6 against 8.2) rested partly on runs that saw the reference fix, so it was
redone behind the leak guards (`bench/realwork/gate2.sh`): tazuna 0.0.83, deepseek-v4.1-flash-1017 at max on SubRouter's
default key (FoxRouter; its cache fell from 98-100% to 40-73% from 23:10, so the round cost $0.62 instead of ~$0.35),
alone (`tazuna-ownsubm`) and with the Opus 5.5 high five-lens review on the subscription (`tazuna-ownsubgate`), side by
side, one round (v335-v340); leak scan clean. Judge `judge.oct.gate2.jsonl` (two passes, the earlier 0.0.83 runs
v330/v332/v334 in the same pools, anchors Opus v34 5-9 and Codex Luna 6.5); Claude usage ~2% of the 5-hour window.

| task | alone (v335/v337/v339) | gate (v336/v338/v340) | 0.0.83 alone, earlier (v330/v332/v334) |
|---|---|---|---|
| rclone | 8, 3/3, 177 turns | 7, 3/3, 175 | 8 |
| caddy-unix | 5.5, 0/7, 172 | 5, 0/7, 138 | 4.5 |
| caddy-retry | 8.5, 2/2, 65 | 7.5, 2/2, 42 | 9 |
| mean | 7.33 | 6.5 | 7.17 |

The gate scores lower on every task (-0.83, just over the ±0.75 threshold, one round) and costs Opus usage; the earlier
verdict stands. On caddy-unix, 0.0.83's after-green note came at turn 35-36 in both arms, when a repro test written
before the fix first passed: the runs then went on for 100+ turns, rightly, since the fix was not done. The note
should wait for a change in non-test code as well (next version).

## 0.0.80-0.0.83 (2026-10-24): finish after green, whole-file reads, edit errors with context; -47% turns, judge +2.2

From the clean OpenCode/tazuna comparison on rclone (where tazuna's extra turns went: ~53 a run after its tests first
passed, re-reading, rerunning unchanged tests, builds and repros; reads cut at the 8K bash cap; python-heredoc edits
failing up to 17 times a run). Own loop only.

- **0.0.80**: when a test run passes and the change includes test files, the result gets "check the diff once, then
  finish; rerun only if code changes"; a passing rerun with the tree unchanged gets "nothing changed since the last
  passing run". Appended to the tool output, DeepSeek ignored it: 79 (rclone) and 95 (caddy-unix) more turns after it
  (one PixStudio round, v305-v310, stopped at $0.90).
- **0.0.81**: the same note as its own user turn.
- **0.0.82**: `read` returns the whole file (2000 lines, was 250; cut at a whole line under the output cap, with the
  offset to go on); a failed `edit` shows where the old text's first line is and the lines there; tool descriptions
  steer reads to `read` and changes to `edit`; the own loop's prompt no longer names Grep/Glob (tools it lacks).
- **0.0.83**: a tool call without an id (or with a repeated one) gets its own; LingAI sent 16 empty ids in one run and
  the provider refused the history at call 161.

A/B, deepseek-v4.1-flash-1017 at max on SubRouter's default key (round 1 LingAI, round 2 FoxRouter, 96-99% cached),
both arms side by side, leak scan clean (every attempt at GitHub or the bench repos was refused). Round 1: 0.0.79
against 0.0.81 (v323-v328, $0.36); round 2: 0.0.79b (0.0.79 plus the id fix) against 0.0.83 (v329-v334, $0.34). Judge
`judge.oct.stopgreen.jsonl`, one pool per task, two passes, anchors tazuna on Opus (v34) 3.5-8.5 and Codex Luna 6.

| task | 0.0.79 / 0.0.79b: judge, hidden, turns | 0.0.81 / 0.0.83: judge, hidden, turns |
|---|---|---|
| rclone r1 | 7, 3/3, 216 | 8, 3/3, 123 |
| rclone r2 | 8, 3/3, 231 | 8.5, 3/3, 168 |
| caddy-unix r1 | 4.5, 0/7, 108 | 8.5, 7/7, 74 |
| caddy-unix r2 | 3, 0/7, 175 | 4, 0/7, 72 |
| caddy-retry r1 | died at call 161 (empty ids) | 8.5, 2/2, 74 |
| caddy-retry r2 | 4.5, 2/2, 252 | 9, 2/2, 79 |
| 5 pairs | judge 5.4, turns 982, input 113M, output 2.5M | judge 7.6, turns 516 (-47%), input 41M (-64%), output 1.5M (-40%) |

Over the noise thresholds on every measure, at 5 pairs (fewer than the 12 runs per arm a Tier 1 asks). The note works
as a user turn: 4 of 5 runs given it ended 2-19 turns later (rclone 28-43). Long runs cost quality as well as tokens:
the baseline's 252-turn caddy-retry passed its tests and judged 4.5 (churned code), the 79-turn one 9. The hints move
DeepSeek part of the way: rclone r2 31 `edit` calls and 11 script edits, against 0 and 47 in the baseline. caddy-unix's
7/7 in round 1 is one lucky run: both arms fail it otherwise. 0.0.83 is the own loop's new baseline.

## OpenCode's free DeepSeek, clean: judges like tazuna's DeepSeek in fewer turns, 2026-10-24 (bench only)

Rerun behind the leak guards below (proxy, sandbox; leak scan clean for all six; times on a slow LTE link, not
comparable). OpenCode CLI 2.0.29, `opencode/deepseek-v4.1-flash-free` at its default effort and at `#max`. Judge:
`judge.oct.opencode-clean.jsonl`, one pool per task, two passes (6 calls, ~4% of a 5-hour window); anchors tazuna on Opus
(v34) and Codex Luna.

| task | default (hidden, turns) | `#max` (hidden, turns) | tazuna DeepSeek, clean runs (judge, median turns) |
|---|---|---|---|
| rclone | 6 (3/3, 73) | 8 (3/3, 82) | 6.6 (111); 1017: 7.1 (192) |
| caddy-unix | 4.5 (0/7, 60) | 5 (0/7, 63) | 4.0 (80); 1017: 4.75 (150) |
| caddy-retry | 9 (2/2, 73) | 9 (2/2, 67) | 9 (57); 1017: 7 (74) |
| mean | 6.5 | 7.33 | |

Same quality as tazuna's clean DeepSeek runs (from other pools, so only roughly comparable), in fewer turns on rclone
(73-82 against 111-192) and caddy-unix (60-63 against 80-150); caddy-retry is close. caddy-unix fails for both harnesses
and for Luna (0/7 in 7 clean runs): a model limit, not a harness one. Every OpenCode run tried GitHub or local copies
for the fix and was refused. Next: where tazuna's extra turns go on rclone (clean transcripts only).

## Correction: 91 of 263 tasks-oct runs saw the reference fix; DeepSeek's lead was mostly that, 2026-10-24 (bench only)

Comparing OpenCode's transcripts with tazuna's turned up runs that copied the merged upstream fix instead of writing one.
The agents can read anything on this machine and fetch from the internet, and the fix of every tasks-oct task is public.
Three channels, found with the new `bench/realwork/leakscan.py` (scans every transcript under `~/bench-homes`; writes
`leaks.jsonl`, one line per task and harness label):

- **GitHub** (66 task/label pairs): `curl` of `raw.githubusercontent.com/<repo>/master/...`, the commit API by path, and
  `github.com/.../commit/<fix>.patch`, then a diff against the work tree. DeepSeek did this most, but also Luna (v286
  caddy-retry), MiMo, Haiku and Opus via the `repo` profile on rclone (v34).
- **Go module cache** (20): `~/go/pkg/mod` held caddy v2.11.7 (contains the caddy-unix fix) and a 2026-10-17 pseudo-version
  (contains both caddy fixes), pulled in by earlier runs and shared by every run. The anchor run tazuna-own-v38 DeepSeek
  (judged ≈9, used as an anchor in every pool since) diffed its caddy-unix work against v2.11.7's `listen_unix.go`.
  rclone v1.75.1/v1.75.2 in the cache do not contain the rclone fix and are not counted.
- **The bench repos** (2, plus OpenCode): `git log`/`git show <fix>` in `~/bench-repos/<repo>` (full history); cascade-v38
  rclone and cascade-v34 caddy-retry applied the fix commit verbatim. OpenCode v287/v288 ran with the bench directory as
  their working directory (the harness passed no `PWD`), read `solution.patch` and the hidden tests and edited
  `~/bench-repos` directly: all six OpenCode rows are invalid, and the OpenCode table in the next entry is withdrawn.

Judged score, leaked runs against clean runs of the same task and model (all tasks-oct judges):

| task | model | leaked | clean |
|---|---|---|---|
| caddy-unix | deepseek-v4.1-flash | 8.67 (9) | 4.0 (1) |
| caddy-unix | deepseek-v4.1-flash-1017 | 8.0 (4) | 4.75 (2) |
| rclone | deepseek-v4.1-flash | 8.38 (12) | 6.57 (14) |
| rclone | deepseek-v4.1-flash-1017 | 8.33 (6) | 7.12 (12) |
| caddy-retry | deepseek-v4.1-flash-1017 | 8.4 (5) | 7.0 (1) |
| rclone | gpt-6-luna | - | 5.93 (43) |
| caddy-unix | gpt-6-luna | 8.0 (1) | 5.27 (11) |

What changes: "DeepSeek V4.1 Flash on the own loop judges ≈9" and the routes-by-day DeepSeek results are inflated; clean
DeepSeek runs judge like Luna (rclone 6.6-7.1, caddy-unix ~4-5). The Luna route conclusions (Pro pool against Team pool,
max over xhigh) stand: those runs are nearly all clean. The DeepSeek anchor (v38) is out of the anchor set. An earlier
note here that tazuna's DeepSeek runs "almost always" fail caddy-unix was also wrong: v231/v237/v243 passed 7/7 (v237
leaked; v231 fetched upstream files too).

Fixed in the harness (run.py): every command gets `PWD` set to its own working directory; each task gets its own Go
module cache (`~/bench-homes/gomod/<task>`, filled by the task's setup) and runs with `GOPROXY=off`, so `go` cannot fetch a
newer release mid-run. Then closed, same day:

- **GitHub and Go proxies**: agents and harnesses reach the internet through a CONNECT proxy inside run.py that refuses
  GitHub (incl. raw, API, codeload), the Go module proxies, pkg.go.dev, sourcegraph, gitlab and codeberg; model APIs and
  logins tunnel through. A clean OpenCode run (v290 caddy-retry) tried `git ls-remote`, webfetch and `go list -m
  -versions` against them and got 403 each time.
- **Local copies**: OpenCode v289 then took the fix commit from `~/bench-repos/caddy` instead. Agents now run under
  `sandbox-exec` with reads denied for the task repos, `bench/`, `~/go/pkg/mod` and the transcript stores (Claude, Codex,
  OpenCode); OpenCode and the Claude CLI were checked working inside it. The module-cache copies that held fixes (caddy
  v2.11.7 and the 10-17 pseudo-version, hugo v0.167.0, prometheus v0.315.0) and agents' upstream files in `/tmp` are
  deleted.
- **Detection**: `leakscan.py` runs after every batch, reads OpenCode's sqlite sessions too, remembers fixed module
  copies in `leak-modcache.json` and reports proxy-refused fetches as `web-blocked` (not a leak); the judge and the
  summaries skip leaked rows.

Over all task sets: 114 task/label pairs leaked, 109 of them DeepSeek V4.1 Flash (any variant), 2 Luna, 2 Sol, 1 MiMo.
Rows leaked: tasks-oct 89 of 266 (85 tazuna), tasks 22 of 374 (all tazuna own-loop DeepSeek), tasks-hard 5 of 20. The
Claude CLI's 165 transcripts show none; pi, omp, omo, hermes, empryo and Codex keep no transcripts and cannot be checked
(their rows are Opus/Haiku/Luna).

## Best of two, retested: +0.16, not worth twice the calls; OpenCode's free DeepSeek scores 9 or 1, 2026-10-23/24 (bench only)

(Leak check, 2026-10-24: v286 caddy-retry fetched upstream files; the OpenCode table below is invalid, see above.)

**Best of two** (`tazuna-ownsubxbest2`, bench prototype in run.py): the same own-loop setup twice in two copies of the
work tree, Opus 5.5 high on the subscription (no tools, no reference) picks one with each attempt's own test result.
Retest at night (23:21-01:39 CEST, early morning in China): gpt-6-luna at max on SubRouter's 4-providers key (it served
OpenAI Pro all night, 15-22 s a call in every run), tazuna 0.0.78, both arms side by side, 2 rounds of rclone,
caddy-unix and caddy-retry (v275-v286); both attempts of each pair scored on their own. Judge: `judge.oct.best2retest.jsonl`,
one pool per task, two passes (6 calls); anchors DeepSeek 9, Codex Luna 8; tazuna on Opus (v34) 4.5-9.

| task | one run | best of two: result (picked attempt / other) |
|---|---|---|
| rclone | 8, 8 | 5.5 (5.5 / 7), 7 (7 / 6) |
| caddy-unix | 4, 6 | 5 (5 / 5), 8 (8, 7/7 hidden / 5) |
| caddy-retry | 7.5, 8 | 8 (8 / 7.5), 9 (9 / 7.5) |
| mean | 6.92 | 7.08 |

The pick took the better attempt in 4 of the 5 pairs that differed; the miss was rclone again, where an extra guard
("drops archive members beneath a symlink") won as in the offline check. Best of two helps when one attempt is clearly
bad (caddy-unix: the only tazuna run of the day passing 7/7) and costs twice the model calls and the slower attempt's time
(33-70 minutes against 15-48). +0.16 is within noise: not made a default. The day before, a first try on the 6 Luna key
was spoiled by its OpenAI Team pool (56-148 s a call, a best-of-two attempt at the 3-hour limit): judged 6.0 against 6.5.

**OpenCode with its free DeepSeek** (`opencode` harness: the official OpenCode CLI, `opencode run --standalone --auto
--format json -m opencode/deepseek-v4.1-flash-free[#max]`, its own clean HOME). OpenCode Zen's free models answer only
from within OpenCode (403 "FreeTierError" to any other client), so they are measured in their own harness; effort is a
model variant (this one has `max` and `high`). Same pools as above:

| task | default effort (v287) | `#max` (v288) |
|---|---|---|
| rclone | 9 (3/3) | 1 (1/3) |
| caddy-unix | 9 (7/7) | 9 (7/7) |
| caddy-retry | 1 (1/2) | 1 (1/2) |

Each run judged 9 or 1, in 20-29 turns and 2-7 minutes (tazuna with paid DeepSeek 1017: 60-340 turns, 12-67 minutes,
judged 6-9). caddy-unix: 9 twice where tazuna's runs scored 4-6 and failed the hidden tests (they rewrite the socket
bookkeeping the PR's tests read). A lead for tazuna's own loop: the same model family needs far fewer turns there.

## 0.0.79 (2026-10-23)

- **Routes: the own loop moves to another provider or key when one fails, slows down or stops caching** (design:
  docs/ROUTES.md). `TAZUNA_ROUTES="url key-env; url key-env"` lists more routes for the run's model after `--provider`;
  their keys are read at start and leave the environment, and with `--data trusted` every route's host must be trusted.
  A route is left (`route_switch` in the run log, with the reason) on a call that fails for good (a refusal, or 3 failed
  tries while another route waits: no ~15 minutes of backing off), on 3 empty replies, or, from its own last 10 calls,
  under 70% cached or slow (median over 60 s, or over 40 s and 3x its first 10). On a switch Claude thinking and Responses
  reasoning (bound to the old upstream) leave the history and the per-route flags start over; the new route's cache
  starts cold. No probe calls: the run's own calls are the check, so a run whose first route works costs nothing extra.
  Why: on SubRouter one key put a Luna run on a pool at 56-148 s a call and another on one at 8-16 s for its whole length
  (2026-10-23), a key's routing refused the cache key for an hour, and a key without a caching provider cached 0%.
  Tests: route_left_when_it_fails_slows_or_stops_caching (each rule; a refusal finishing the turn on the next route).
  Not measured on runs yet.

## 0.0.78 (2026-10-23)

- **The cache key goes when a provider refuses it.** GPT models on the Responses API carry `prompt_cache_key` (the
  session id) since 0.0.61: on BeatAPI it lifted the cached share from 18-47% to 96-97%. On 2026-10-23 SubRouter answered
  every gpt-6-luna request with it 503 "该分组下模型无可用渠道" (no channel for the model in this group, `model_not_found`)
  and logged nothing, while the same request without it went through, so a Luna run on that key would have stopped at
  its first call. On that refusal the call goes again without the key, which stays off for the run; `TAZUNA_NO_CACHE_KEY`
  turns it off from the start. The route check (`uno_route.py`) does the same and takes `ROUTE_NO_CACHE_KEY`. A first
  check on the key showed the refusal comes and goes: its first call was taken with the key, the next refused.

## 0.0.77 (2026-10-22)

- **DeepSeek's reasoning goes back when a provider needs it.** On Chat Completions the own loop kept only text and tool
  calls (some providers reject reasoning fields); a gate run on SubRouter's default key ended at call 29 with HTTP 400
  "This reasoning model requires previous reasoning_content in multi-turn requests", most likely after the gateway moved
  it to another provider. Each assistant turn now keeps its `reasoning_content` (from the stream too), still left out of
  requests; on that 400 the call is sent again with it, and for the rest of the run. Memory: the reasoning text of the
  run stays in the history (a few MB at most on a 300-call run).

## Two cheap attempts, Opus picks one: +0.2 to +0.8, the worst run never picked, 2026-10-22 (bench only)

Offline, from runs already judged: for each pair of runs of a task, Opus 5.5 high (`claude -p` on the subscription, no
tools, no reference) sees the task and both diffs in random order and picks the one it would merge (`bench/realwork/pick.py`,
`pick.oct.jsonl`); its pick is then compared with the judge's scores. Thirty picks used ~4% of the 5-hour window (~0.15%
a pick, a third of a five-lens review).

| pool | pairs | picked the better / worse / tie | picked mean vs pair mean | lowest picked |
|---|---|---|---|---|
| DeepSeek 1017 alone, rclone and both caddy tasks (judged 7-9) | 9 | 5 / 2 / 2 | 8.39 vs 8.22 | 8 (pair minimums 7-7.5) |
| Luna, rclone, three routes (judged 2-8.5) | 21 | 14 / 5 / 2 | 6.98 vs 6.21 | 5 |

The run judged 2 lost all six of its pairs; the best (8.5) won five. All five wrong picks in the Luna pool were v181
(judged 5, 2/3 hidden tests), which won every pair with an extra guard (archive members under a symlink dropped: "blocks
the hostile-archive escape") although the picker's prompt counts hardening beyond the task against a patch. In tazuna each
attempt's own verification result would be at hand for the picker, which may have caught it. As a route, best of two
costs one more cheap run (~$0.01-0.04) and ~0.15% of the window for the pick, and raises the floor where single runs
vary most. Next: build it (two attempts in separate work trees, the pick with each attempt's test results) and measure
it end to end.

## Five-lens gate on the own loop: worse, not better, 2026-10-22 (bench only)

The cheap route with a quality gate: DeepSeek V4.1 Flash 1017 at max on SubRouter's default key implements; Opus 5.5 high
reviews the diff on the subscription (`claude -p`, the five-lens prompt, `--review-model`); its Critical/Major findings go
back once to DeepSeek as a fix round; then tazuna's verification. No hand-over (`--no-escalate`) to isolate the review.
Harness `tazuna-ownsubgate` against the same setup without the review (`tazuna-ownsubm`), side by side per task, 3 runs each
on rclone, caddy-unix and caddy-retry (v229-v247, `gate1.sh`; one gate run lost to a provider error, replaced by v247).
Judge: one pool per task, two passes (`judge.oct.gate1.jsonl`, `judge.oct.gate1r.jsonl`, six calls; anchors DeepSeek 8,
Codex Luna 7), with tazuna on Opus 5.5 medium (v34) for reference.

| task | alone | with the gate | tazuna on Opus (v34) |
|---|---|---|---|
| rclone | 8, 7.5, 8 (7.8) | 7, 7.5, 5 (6.5) | 4.5, 5 |
| caddy-unix | 9, 9, 8 (8.7) | 6, 4.5, 5 (5.2) | 4, 5 |
| caddy-retry | 7, 8.5, 9 (8.2) | 6.5, 9, 9 (8.2) | 8.5, 8.5 |
| all | 8.2, hidden tests 9 of 9 runs | 6.6, 5 of 9 | |

Turns 121 against 177, 30 against 46 minutes a run; $0.73 real on SubRouter for all 19 runs (~$0.04 a run); each review
~0.5% of the 5-hour window, 61-137 s (about $0.45 a review at API prices). Reviews found something in 3 runs of 9 (v230:
every zip member scanned the whole directory; v232: a socket registry pointing at a closed socket; v242: three symlink
cases) and the fixed runs judged 7, 6 and 5: the fix widened the patch away from what the task asked (v232's rewrite also
broke the hidden tests' build). Six reviews found nothing; two of those runs (v238, v244) were weak already, from
DeepSeek's own redesign of the socket bookkeeping (the hidden tests read a `count` field it removed: they do not compile,
0/7). With 3 runs an arm part of the gap is chance, but the gate never came out ahead. DeepSeek 1017 alone beat tazuna on
Opus on these three tasks (8.2 against ~6) at about a cent each. Not adopted: a review with a fix round by the cheap model
does not raise its floor (as with Claude implementers, 2026-10-08 and 2026-10-13).

## 0.0.76 (2026-10-22)

- **No prompt on a command line.** The own loop's engine got its system prompt, the repo's CLAUDE.md and AGENTS.md
  included, as an argument; in a benchmark round of 18 parallel runs one agent cleaned up its test servers with
  `pkill -f "integration.test"`, which matched caddy's AGENTS.md text ("integration tests") in every engine's arguments
  and stopped ten runs at once (in real use the same command would stop tazuna itself; the prompt was also readable by
  anyone running `ps`). The engine now reads it from `TAZUNA_SYSTEM_PROMPT` and drops it from its environment, so the
  agent's commands do not inherit it; the claude path's lean profiles pass `--system-prompt-file` (a file named by the
  prompt's hash in a private `~/.cache/tazuna/prompts`, 0700: not the shared temp dir, where on Linux another user could
  plant it); the reviewer reads the task and diff on stdin. Checked: the same `pkill` against a run in a repo
  whose AGENTS.md says "integration tests" leaves the engine running and the task finishes; a Haiku review reads its
  input from stdin (verdict in 4.9 s).

## Routes by day: Luna on the OpenAI Pro pool judges 8 for $0.005; UnoRouter DeepSeek over SubRouter, 2026-10-22 (bench only)

rclone, China evening (12:24-15:20 CEST); max and xhigh side by side on one key and route, SubRouter's log split by the
effort on each call (every call went out at the effort asked). Real cost: SubRouter's usage log, UnoRouter's counter.
Judge calls: `judge.oct.day6.jsonl` (the Sol, LingAI-Luna and UnoRouter runs), `judge.oct.luna-routes.jsonl` (all Luna
runs of 2026-10-21/22 in one pool) and `judge.oct.ds-sites.jsonl` (DeepSeek on both sites, both days), two each; anchors
DeepSeek 8-9, Codex Luna 7-7.5. Runs judged twice moved 0.5-1.

| run | key, route | effort | judge | tests | turns | time | real cost |
|---|---|---|---|---|---|---|---|
| gpt-6-luna (v205 / v204) | Luna pools key, OpenAI Pro | max / xhigh | 8 / 6 | 3/3, 3/3 | 67 / 72 | 21 / 18 min | $0.0050 / $0.0029 |
| gpt-6-luna (v201 / v200) | 4-provider key, LingAI | max / xhigh | 8 / 8.5 | 3/3, 3/3 | 105 / 63 | 35 / 17 min | $0.034 / $0.015 |
| gpt-6.1-sol (v197 / v196) | default, 子木 ai | max / xhigh | 7.5 / 4.5 | 3/3, 2/3 | 75 / 111 | 21 / 22 min | $0.054 / $0.073 |
| DeepSeek 1017 (v199) | UnoRouter, zlkpro | max | 8-9 | 3/3 | 117 | 19 min | $0.009 |
| DeepSeek V4.1 Flash (v198) | UnoRouter, ih-cb | max | 6.5 | 3/3 | 336 | 52 min | $0.016 |
| DeepSeek 1017 (v203) | default, Kriora | max | 6 | 3/3 | 133 | 42 min | $0.015 |
| DeepSeek V4.1 Flash (v202) | default, a6aa | max | 5.5 | 3/3 | 213 | 56 min | $0.057 |

Luna by route, all seven runs in one pool: LingAI 8.5/8, OpenAI Pro pool 8/6, FoxRouter (2026-10-21, early morning in
China) 6/5/2. The route moves Luna more than the effort does; max is ahead on two routes of three (mean 7.3 against 5.4 at
xhigh). The Pro pool is the cheapest good route: 8 for half a cent, a seventh of LingAI. The default key sent Luna to a6aa,
which cached nothing (0% in three checks, 13:14-13:25); a key with FoxRouter and the pools sent the check to FoxRouter,
also at 0%; the pools alone cached 99%. Sol: max over xhigh this time (7.5 against 4.5), the other way on 2026-10-21 (7
against 8.5): one run each does not settle it. DeepSeek: UnoRouter 1017 judged 8-9 in 19 min for under a cent; SubRouter's
DeepSeek judged 5.5-6 in the China evening against 8-8.5 the night before, V4.1 Flash on a6aa at 3.6x 1017's cost on
Kriora. UnoRouter 1017 needed four tries to find a group: its cheapest group took over 15 minutes for the long call, the
next cached 9% or answered 502/503.

Shannon again: of its GPT groups only 0.12x serves Luna and Sol (0.02x "upstream access forbidden" as on 2026-10-20, 0.19x
and 0.37x without the models, 0.27x Sol only); Luna there failed the long call (over 15 minutes), Sol passed (73% cached,
616 s long call). Luna on 0.12x and Sol on 0.27x bill ~4,400 input tokens for a one-line question (a hidden system prompt);
Sol on 0.12x 44.

Bench tooling: the SubRouter run, its watcher and the spend guard live in the repo (`bench/realwork/sub_run.sh`,
`sub_guard.sh`; a restart of the Mac at 12:10 cleared their `/tmp` copies, the tazuna binary the runs used and three runs
in flight). The no-edit stop counts a change in the work tree as an edit (DeepSeek edits through python in bash: 321 calls
without an edit tool, 618 lines changed). `sub_summary.py` reads the effort from the run's start line and splits two runs
of one model side by side by it; `uno_run.sh` takes `HARNESS_BIN` and no longer prints an arithmetic error on a run without
a group switch.

Later the same day (`judge.oct.sol-sites.jsonl`, `judge.oct.ds-flash.jsonl`, two calls each; anchors DeepSeek 8-9, Codex
Luna 7): Sol at max on Shannon 0.12x (v206) 3/3 in 16.5 minutes, 86% cached, ~$0.52 of credit (~$0.07 at the 2026-10-20
rate), judge 7, beside SubRouter's Sol runs 7.5-8 (v185, v167, v197) and Shannon 0.27x on 2026-10-20 at 4. DeepSeek V4.1
Flash on the default key with a6aa disabled went to Kriora (v207: 339 calls, 93% cached, $0.052, 67 minutes) and judged
6.5, as v202 on a6aa: the same quality and cost, a third less per call but more calls; UnoRouter's V4.1 Flash 7.5-9 for
$0.002-0.016. Mortera: Opus 5.5 left every prompt uncached (four calls on a 26K prefix marked for caching, each billed in
full; its streamed replies report 0 input tokens), so a run would cost ~$1.80 there; Sol at max (v208) spent $0.20 in 28
minutes unfinished, then was stopped by our own watcher after a pause (below) and is left out.

The run watcher counted an hour's `kill -STOP` as an hour without a reply and stopped v208 as it resumed; a gap of over
five minutes in its own loop (a pause or a sleeping Mac) now restarts the count. `sub_one.sh` runs the route check, then
one watched run with its own spend guard; `sub_guard.sh` also reads Mortera's balance (`GUARD_SITE=mortera`, IDR).

## Effort and time of day on SubRouter: Luna max over xhigh, Sol xhigh over max; MiniMax free passes, 2026-10-21/22 (bench only)

rclone, one run each unless noted; real cost from SubRouter's usage log (`sub_summary.py`), UnoRouter at tazuna's estimate.
The night round ran staggered (two rounds of three plus MiniMax, $0.75 cap per round) at 21:50-01:33 CEST; all calls of a
run went to one route. Judge: `judge.oct.night2.jsonl`, two passes (two calls, 5h meter +1%); anchors DeepSeek 8, Codex
Luna 7.5.

| run | route | effort | judge | tests | turns | time | real cost |
|---|---|---|---|---|---|---|---|
| DeepSeek V4.1 Flash (v187) | UnoRouter | max | 9 | 3/3 | 228 | 29 min | ~$0.002 est |
| DeepSeek 1017 (v182 / v183) | SubRouter, Kriora | xhigh | 8.5 / 7 | 3/3, 3/3 | 287 / 199 | 66 / 52 min | $0.051 / $0.026 |
| DeepSeek 1017 (v188) | UnoRouter | max | 8 | 3/3 | 184 | 54 min | ~$0.018 est |
| gpt-6.1-sol (v185 / v184) | SubRouter, 数游AI | xhigh | 8 / 5 | 3/3, 2/3 | 53 / 59 | 14 / 15 min | $0.085 / $0.088 |
| gpt-6-luna (v189) | SubRouter, FoxRouter | max | 6 | 3/3 | 87 | 16 min | $0.016 |
| gpt-6-luna (v181 / v180) | SubRouter, FoxRouter | xhigh | 5.5 / 2 | 2/3, 1/3 | 73 / 28 | 14 / 8 min | $0.015 / $0.003 |
| MiniMax M3.1 Flash free (v186) | SubRouter, XCGX | xhigh | 6 | 3/3 | 372 | 3.5 h | $0 |

Effort. SubRouter's log shows the effort each call went out with: v189 forwarded max on all 87 calls, the xhigh runs xhigh.
Luna on SubRouter (tazuna runs since 2026-10-20) judges 6.3 at max (7, 6, 6; tests 3, 2, 3 of 3) and 4.8 at xhigh (8, 6,
5.5, 4, 3.5, 2; tests 3, 3, 2, 2, 2, 1): max ahead by 1.5, over the noise threshold but on few runs, other days and routes.
Max does not think longer per call on FoxRouter (499 output tokens per call against 649-1018 at xhigh; the new effort check
below found no more reasoning at max than at xhigh there), it works longer (87 calls against 28-73). gpt-6.1-sol goes the other way:
max judged 7 against xhigh's 8.5 in a blind pair with v167 (`judge.oct.sol-max.jsonl`), at 3x the cost ($0.082 against
$0.026). Sol at xhigh: 8, 8, 8, 5, 4.

Time of day. The same Sol model, effort and key judged 8 in the evening (v167) and 4 at Chinese daytime (v174, 139 min against
16; `judge.oct.drift.jsonl`, UnoRouter DeepSeek v173 6.5 in the same pair). Daytime Luna and DeepSeek 1017 (v175 6, v176 6.5,
v177 on the pool key 3.5) against evening (v129 8, v131 8; `judge.oct.daypair.jsonl`): 1.5-4 points lower, 3-8x slower.

Route price. gpt-6.1-sol on 数游AI costs $0.085 a run, 3x the same model on LingAI or ChorAPI ($0.019-0.026) and 4x tazuna's
estimate; the log has no provider prices for it. MiniMax M3.1 Flash free changed no file in its first ~90 calls (1.2 min and
~5K output tokens each) and still passed 3/3 at 6 for $0: free models now run without the no-edit stop (time limit only).

Bench tooling: `uno_route.py MODEL --effort` asks a long question twice at high, xhigh and max (streamed, in parallel) and
prints the highest level that reasons more than the one below (`EFFORT <level>`, None when a level is cut or unmeasured);
`sub_summary.py` merges new runs into `sub-summary.json` and flags runs that shared a window with another run of the same
model (v174, v175, v177: their spend is not theirs alone), which `site_summary.py` then leaves at tazuna's estimate;
`site_summary.py` groups by effort too; `run.py` has harnesses for a key chosen per run (`ownsubx`) and MiniMax free
(`ownsubmm`). The usage guard sends its own User-Agent (`tazuna-guard/1`) instead of Claude Code's: the meter answers the same.

## SubRouter, more models: Gemini, Qwen, Opus, Grok pool, Sol family; real cost from the usage log, 2026-10-20/21 (bench only)

rclone, all on SubRouter. Real cost is SubRouter's own usage log (the console's CSV export: 500,000 quota per USD, within
5% of the account counter), read per run by `bench/realwork/sub_summary.py`, which also writes `sub-summary.json` (tokens
billed, routes and their prices, run and generation tok/s, first-token time) for ranking in the app later. Judge calls:
`judge.oct.sub4.jsonl` and `judge.oct.sol2.jsonl`, one each; DeepSeek anchor 9 in both, Codex Luna 9 and 7.

| run | route | judge | tests | turns | time | real cost |
|---|---|---|---|---|---|---|
| gpt-6.1-sol (v167) | ChorAPI | 7 | 3/3 | 44 | 16 min | $0.047 together with v168 |
| gpt-6-sol (v165) | (between the two exports) | 7 | 3/3 | 113 | 55 min | under $0.236 (that with v166) |
| Grok 4.7, X Premium+ pool, high (v161) | pool | 6 | 3/3 | 40 | 21 min | $0.020 |
| gpt-6-sol-plus (v170) | OrangeAPI | 6 | 3/3 | 125 | 83 min | $0.179 |
| gpt-5.6-sol (v163) | ModelShare | 5 | 2/3 | 81 | 18 min | $0.040 |
| gpt-6.1-sol-plus (v169) | 星球中转站 | 4 | 3/3 | 103 | 64 min | $0.096 |
| gpt-6.1-sol-new (v168) | ChorAPI | 4 | 2/3 | 31 | 12 min | see v167 |
| Opus 5.5 (v156) | fate86, viapi | 3 | 2/3 | 129 | 20 min | $0.467 |
| Opus 4.8 (v145) | BangAi | 1 | 0/3 | 73 | 11 min | $0.072 |
| for reference: DeepSeek 1017 / Luna / Sol / Astra (v131/v129/v137/v140) | | 8 | 3/3 | 33-67 | 8-16 min | $0.009 / ~$0.005 / $0.019 / $0.120 |

Cut before finishing (most at a $0.45-0.80 cap): Opus 4.7 (老六 reports ~200K tokens per call for ~35K of context,
~$0.008-0.009 per call; $0.48 and $0.52), Opus 5 (曲奇ai $0.475 at 224 calls; 老六 and the Claude shared pool at about 4x that
per call, the pool at 8.5x its token prices), Opus 4.8 on Stable AI ($0.47 and $0.67), Qwen 3.8 Max ($1.14 in 203 calls, at a6aa's $0.279 per M
input). Qwen 3.8 Flash (twice, 242 and 503 calls) and Gemini 3.8 Flash (257 calls) never changed a file.

What decides a SubRouter run is the route, not the model name: the same Opus cost $0.001-0.016 per call by provider.
Routes that drop the effort (a6aa and xcgx on Opus: reasoning_effort None in the log), add hidden prompts (老六 ~20-40K,
one-api ~68K), stop caching (BangAi on Opus 5 and later on Opus 4.8: 0-1%; LingAI's cache stalls at a fixed prefix) or
bill the official price (Claude 共享池, ratio 1.0) make a run 4-10x dearer or not a real xhigh run. A smart-routing key
also falls back to shared subscription pools and official channels when its providers fail (曲奇ai answered 503 "no
available accounts" all evening): the key settings "Include shared subscriptions" (now off) and "Maximum official-channel
price ratio" (now 0.2) close that; gpt-5.6-sol-fast is only served above the 0.2 ratio and did not run. Reasoning effort:
Gemini 3.8 Flash thinks at none and high, not at xhigh or max, Qwen 3.8 and Grok 4.7 reason the same at any level.

On this task the cheap models stay on top: DeepSeek 1017, Luna and gpt-6.1-sol at 7-8 for $0.005-0.03; Grok on the pool
passes the hidden tests for $0.02 but judges 6; the Opus models judge 1-3 at 20-50x the cost. One run per model: ±1-2.

Bench tooling: the route check (`uno_route.py`) now streams Claude calls as tazuna does (a provider left the cache fields
out of unstreamed replies, which read as 13 input tokens for a 27K conversation), counts cache writes as input, re-asks
without tools when Claude answers with a tool call, reads SubRouter's untiered price formulas, and takes
`ROUTE_CACHE_BLIND` where the bill was measured to ignore the cache; `run.py` keeps the work of a run that ends in an
error as `<run>.diff.partial` (the judge reads `*.diff` only) and has a harness for a second SubRouter key (`ownsubgp`).

## Shannon by day: DeepSeek 0.14x and Sol 0.27x, 2026-10-20 (bench only)

rclone, one judge call (`judge.oct.shn2.jsonl`):

| run | judge | tests | turns | time | cost |
|---|---|---|---|---|---|
| Sol, SubRouter one key (v137) | 8 | 3/3 | 33 | 14 min | ~$0.016 |
| DeepSeek, Shannon 0.14x by day (v135) | 7 | 3/3 | 142 | 39 min | |
| DeepSeek, Shannon 0.14x at night (v127) | 6 | 3/3 | 75 | 11 min | ~$0.009 paid |
| Sol, Shannon 0.27x (v136) | 4 | 2/3 | 103 | 99 min | ~$1.2 credit, ~$0.17 paid |
| anchors: tazuna own-v38 / Codex Luna | 9 / 7 | | | | |

The same Sol scored 4 on Shannon and 8 on SubRouter, at ten times the cost and seven times the time; the judge called the
Shannon run over-engineered (an O(N*M) pass dropping zip members, per-call directory walks). Of Shannon's GPT groups only
0.27x served Sol (0.02x forbidden, 0.12x "overloaded", 0.19x not listed, 0.37x unavailable). Shannon's DeepSeek scores
6-7 by day or night.

## GPT-6 Astra on the one SubRouter key; more runs, 2026-10-20 (bench only)

Astra's cheapest providers on SubRouter bill about 1% of its list price (老六 ¥0.595 in / ¥2.975 out / ¥0.0595 cached
per M, with a 21% "reference evaluation" against 53-56% for the next two). Check: 98% cached, the long question answered
exactly (571) after 518 s. rclone, one judge call (`judge.oct.astra.jsonl`), all on the shared key:

| run | judge | tests | turns | time | billed |
|---|---|---|---|---|---|
| Astra (v140, xhigh) | 8 | 3/3 | 38 | 14 min | 0.85 yuan (~$0.125) with its check |
| Luna (v129) | 8 | 3/3 | 67 | 8 min | ~$0.005 |
| DeepSeek 1017 (v131) | 8 | 3/3 | 62 | 16 min | ~$0.0095 |
| Sol (v137) | 7 | 3/3 | 33 | 14 min | ~$0.016 |
| anchors: tazuna own-v38 / Codex Luna | 9 / 6 | | | | |

On this task Astra scored no higher than Luna or DeepSeek at 13-25x their cost; Sol and Astra need about half the turns.
Also today: Shannon DeepSeek 0.14x by day (v135) 3/3 in 39 minutes at 55-63% cached (95% at night); GLM 5.3 Flash and
Muse Spark 1.3 on Mortera again read for an hour without changing a file (Muse stopped after 30 minutes without a reply,
GLM recovered from a 28-minute call); UnoRouter 1017: of the two cheapest groups one cached 10%, the other returned an
empty long answer after 31 minutes (the check's 15-minute limit was swallowed as an OSError; fixed).

## Is SubRouter's gpt-6-luna the real model? Codex on SubRouter, 2026-10-20 (bench only)

The same harness on two providers: Codex CLI (`codexsub`, a model provider pointed at SubRouter's Responses API with the
shared key) against the Codex reference run (Codex CLI on the user's ChatGPT plan, official gpt-6-luna). rclone, one
judge call (`judge.oct.codexsub.jsonl`):

| run | judge | tests | commands | time | billed |
|---|---|---|---|---|---|
| Codex, official gpt-6-luna (reference) | 7 | | | | ChatGPT plan |
| Codex, SubRouter gpt-6-luna (v138) | 7 | 3/3 | 162 | 11 min | 0.030 yuan (~$0.0044) |
| tazuna, SubRouter gpt-6-luna (v129) | 8 | 3/3 | 67 | 8 min | ~$0.005 |
| tazuna, SubRouter gpt-6-luna, cheapest provider (v119) | 7 | 3/3 | 115 | 15 min | ~$0.004 |
| anchor: tazuna own-v38 (DeepSeek) | 9 | | | | |

Same harness, same score: nothing points to a weaker model behind SubRouter's gpt-6-luna. The judge's notes on both
Codex runs name the same habits (double lookups in squashfs, symlink-specific offset handling in zip). tazuna on the same
provider scored a point higher with fewer than half the commands.

## GPT-6.1 Sol on the one SubRouter key, 2026-10-20 (bench only)

Sol on the shared models key: the check cached 98% and answered the long question exactly (571, 279 s). It bills at about
3% of the official list ($2 in, $0.10 cached, $10 out per M): 20 calls cost 0.079 yuan against $0.39 at list. The first
run (v134) was restarted after 20 calls because tazuna counted the list price and was about to reach its cap; with the
real price (0.06, 0.003, 0.30 per M):

| run | judge | tests | turns | time | billed |
|---|---|---|---|---|---|
| Sol, one key (v137, xhigh) | 8 | 3/3 | **33** | 14 min | 0.109 yuan (~$0.016) |
| Luna, one key (v129) | 8 | 3/3 | 67 | 8 min | ~$0.005 |
| DeepSeek 1017, one key (v131) | 7 | 3/3 | 62 | 16 min | ~$0.0095 |
| anchors: tazuna own-v38 / Codex Luna | 9 / 6 | | | | |

(`judge.oct.sol.jsonl`; v131 judged 8 the night before.) Sol solved the task in half the turns of any other model, with
"very thorough" tests, for under 2 cents.

## One SubRouter key for DeepSeek and Luna, 2026-10-20 (bench only)

The models-only key with its providers restricted to the ones that cache for DeepSeek 1017 (kriora, lingai, a6aa and one
more) and routing by stability, then cache-adjusted price. The check cached 0% on the first two calls (other providers),
then 7,424, 6,400, 9,600 and 10,624 tokens: 80% over the test, long call not cut.

| run | judge | tests | turns | time | cached | billed |
|---|---|---|---|---|---|---|
| DeepSeek 1017, one key (v131, xhigh) | 8 | 3/3 | 62 | 16 min | 97-98% | 0.065 yuan (~$0.0095) with its check |
| DeepSeek 1017, three providers (v114) | 9 | 3/3 | 113 | 37 min | ~87% | 0.32 yuan |
| DeepSeek 1017, three providers (v118) | 8 | 3/3 | 69 | 19 min | ~92% | <= 0.18 yuan |
| DeepSeek 1017, lingai + a6aa (v117) | 8 | 3/3 | 92 | 23 min | 96% | |
| anchors: tazuna own-v38 / Codex Luna | 8 / 7 | | | | | |

(`judge.oct.onekey.jsonl`.) With Luna on the same key (v129: 8, ~$0.005), one key serves both models at 8 for about a
cent a run or less. A key per model and provider is not needed: the key lists the models, allows the providers that
work for each, and routes by stability, then cache-adjusted price.

## One SubRouter key for all models: routing order, 2026-10-19 (bench only)

The models-only key (DeepSeek 1017, Luna, Haiku 5.5; no provider pinned) with its routing reordered: stability, then
price adjusted for cache hits, then first-token speed, credit, evaluation (before: stability, evaluation, credit,
first-token speed, price).
- Luna (v129, xhigh): **judge 8** in one pass with v119 (7, cheapest provider pinned), v125 (4, same key in the old
  order) and Codex with Luna (7); 3/3, 67 turns, 7.6 minutes, 3.7M input, ~0.033 yuan (~$0.005) with two checks.
- DeepSeek 1017: the check cached 0% twice, so no run. In the old order the same key put it on an official-price
  provider (v124, ~5x the fixed key). A new provider, manxueai (满血AI), joined 1017's list during the evening; one
  call that set a cookie for api.a6api.com went to a6aa. For DeepSeek the key has to allow only providers that cache
  (kriora, lingai, a6aa: judged 9 three times at ~$0.03 a run).
- Correction: the DeepSeek checks that "cached 0%" counted replies without usage as uncached; `uno_route.py` now prints
  each call and fails on a reply without usage. Re-run: with price first, the first call timed out (524) twice; with
  stability first and no provider restriction, all six calls answered with real usage and none cached (8,450 tokens
  sent twice, 0 cached), at 0.01 yuan for the check. Unrestricted, the key routes DeepSeek 1017 to a provider that
  does not cache.
- So one key can serve every model: allowed providers = the good ones per model, routing = stability, then
  cache-adjusted price.

## Provider and key comparison, night of 2026-10-19 (bench only)

rclone, one judge call (`judge.oct.night.jsonl`):

| run | judge | tests | turns | time | cost |
|---|---|---|---|---|---|
| DeepSeek 1017, SubRouter three providers (v118) | 9 | 3/3 | 69 | 19 min | <= 0.18 yuan |
| Luna, SubRouter cheapest provider (v119) | **8** | 3/3 | 115 | 15 min | ~$0.004 at the key's prices |
| DeepSeek V4.1 Flash, Shannon 0.14x at night (v127, xhigh) | 7 | 3/3 | 75 | 11 min | ~$0.06 credit, ~$0.009 paid |
| Luna, SubRouter 4 providers (v120) | 6 | 2/3 | 152 | 95 min | |
| Luna, SubRouter models-only key, smart routing (v125, xhigh) | 5 | 2/3 | 93 | 11 min | |
| Haiku 5.5 "mh-kiro", SubRouter (v121, xhigh) | 2 | 2/3 | 127 | 11 min | <= 0.045 yuan |
| anchors: tazuna own-v38 / Codex Luna | 9 / 8 | | | | |

- Luna on SubRouter is best on its single cheapest provider ($0.003 in, $0.0003 cached, $0.015 out per M): judged at
  Codex's level for about $0.004 a run; four providers or smart routing scored 5-6.
- The Kiro Haiku reports fake usage (1 token in, 0 out), thinks ~300 characters and answered the counting question wrong
  (2,411 and 2,439 for 571); its run judged 2. SubRouter's default Haiku 5.5 fails its streams after ~50 s without data,
  since its providers send nothing while Haiku thinks ("upstream stream read failed ... 等待响应超时").
- GLM 5.3 (kriora) and GLM 5.3 Flash (foxrouter) on SubRouter cached 15% and 31% in the check and 23-25% in runs;
  stopped after ~20 minutes at 0.67 yuan for both.
- Shannon at night (04:00 in China): DeepSeek 0.14x cached 100% in the check and ~95% over the run, 11 minutes against
  80 by day; Luna still waited 65-190 s for the first token; the 0.02x and 0.05x groups still answered 502/429.
- DeepSeek 1017 on a models-only SubRouter key (smart routing, v124) was stopped after ~90 calls: over 56 calls it billed
  0.87 yuan (~$0.13) for 5.1M input (98% cached) and 138K output, about the official DeepSeek price and roughly 5x the
  fixed three-provider key (v118: <= 0.18 yuan for a whole run). Smart routing ranks stability and evaluation before
  price, so for DeepSeek the providers have to be fixed in the key.
- The cost cap needs the price in real dollars: SubRouter's listed rates are a generic price (its 1017 list tripled during
  the day while real charges did not move), so `TAZUNA_PRICE` takes the provider's own price from the console.

## SubRouter: DeepSeek 1017 three times at 9, Luna at 7, 2026-10-19 (bench only)

rclone, one judge call (`judge.oct.sub3.jsonl`):

| run | judge | tests | turns | time | cached |
|---|---|---|---|---|---|
| 1017, three providers (v114) | 9 | 3/3 | 113 | 37 min | ~87% |
| 1017, three providers, price in real dollars (v118) | 9 | 3/3 | 69 | 19 min | ~92% |
| 1017, lingai + a6aa (v117) | 9 | 3/3 | 92 | 23 min | 96% |
| Luna, cheapest provider (v119) | 7 | 3/3 | 115 | 15 min | 98% |
| Luna, Mortera xhigh (v107) | 5 | 3/3 | 99 | 18 min | ~90% |
| anchors: tazuna own-v38 / Codex Luna | 9 / 7 | | | | |

- DeepSeek V4.1 Flash 1017 on SubRouter: three runs, all 9 in one pass, 19-37 minutes, about $0.03-0.05 each (one shared
  usage counter across the keys). The most consistent setup measured so far.
- Luna on SubRouter's cheapest provider matched Codex with Luna (7) in 15 minutes; Mortera's Luna at xhigh scored 5.
  SubRouter's Luna upstream adds about 4,400 tokens of `instructions` of its own to every call (cached).
- Effort on SubRouter's DeepSeek 1017 (reasoning tokens, streamed counting question): low 29.1K and 7.9K, xhigh 28.5K and
  32K+ (capped), max 23.2K and 17.4K: xhigh thought most both times, max below it, as on Mortera.

## Repeat runs, 2026-10-19 evening (bench only)

rclone, one judge call (`judge.oct.eve.jsonl`):

| run | judge | tests | turns | time | cached |
|---|---|---|---|---|---|
| 1017, SubRouter three providers (v114, afternoon) | 9 | 3/3 | 113 | 37 min | ~87% |
| 1017, SubRouter lingai + a6aa (v117) | 8 | 3/3 | 92 | 23 min | 96% |
| 1017, UnoRouter (v111) | 9 | 3/3 | 59 | 10 min | 57-78% |
| Luna, Mortera xhigh (v107, afternoon) | 5 | 3/3 | 99 | 18 min | ~90% |
| Luna, Mortera xhigh (v116) | 4 | 2/3 | 170 | 59 min | 94% |
| anchors: tazuna own-v38 / Codex Luna | 8 / 7 | | | | |

- DeepSeek V4.1 Flash 1017 holds at 8-9 on SubRouter whichever providers serve it; fixed to lingai + a6aa it was the
  fastest SubRouter run and cached 96%. Both SubRouter keys share one usage counter: v115, v117 and a check together
  billed 0.53 yuan (~$0.078).
- A second three-provider run (v115) was stopped by its own $0.50 cap at ~$0.07 of real spend: tazuna was given
  SubRouter's listed rates as dollars, about 6x its real charge (v114: tazuna $0.27, billed 0.32 yuan). For SubRouter,
  `TAZUNA_PRICE` should be about 0.17x the list (0.035, 0.0007, 0.14 per M), so the cap means real money.
- Luna at xhigh on Mortera: 5 and 4 in this pass, 2/3 hidden tests once; it varies a lot from run to run and stays
  below DeepSeek.
- Shannon's GPT groups again (18:35): 0.12x and 0.27x Pro answered the reasoning question right (109) after 67-141 s to
  the first token and ~12 minutes in all; short calls took 27-360 s, half of them empty; 0.19x and 0.37x still do not
  serve gpt-6-luna.

## SubRouter with three providers, 2026-10-19 (bench only)

The same 1017 run with the SubRouter key routed over kriora, lingai and a6aa (the site's own ranking: stability, then
reference score, provider credit, first-token speed, then price adjusted for cache hits), instead of kriora alone.
Judged in one call with the earlier 1017 runs (`judge.oct.sub2.jsonl`):

| run | judge | tests | turns | time | cached | billed |
|---|---|---|---|---|---|---|
| SubRouter, three providers (v114) | **9** | 3/3 | 113 | 37 min | ~87% at the end | 0.32 yuan, ~$0.047 |
| SubRouter, kriora only (v112) | 7 | 3/3 | 112 | 61 min | ~62% | 0.47 yuan, ~$0.069 |
| UnoRouter, zlkpro then hly (v111) | 9 | 3/3 | 59 | 10 min | 57-78% | 2.65 cents |
| anchors: tazuna own-v38 / Codex Luna | 8 / 7 | | | | | |

The pre-run check cached 55% with three providers (83% with kriora alone), yet over the run the cache rate rose to 87%:
the router's "adjust for cache hit rate" seems to keep a conversation where it caches. Faster and a third cheaper than
kriora alone, with no visible kriora 524s slowing it.

## DeepSeek V4.1 Flash 1017 on UnoRouter and SubRouter; Shannon's Luna groups, 2026-10-19 (bench only)

rclone, one judge call (`judge.oct.1017.jsonl`):

| run | judge | tests | turns | time | cached | billed |
|---|---|---|---|---|---|---|
| 1017, UnoRouter zlkpro then hly (v111, 0.0.75) | **9** | 3/3 | 59 | 10 min | 57-78% | 2.65 cents |
| 1017, SubRouter kriora (v112) | 6 | 3/3 | 112 | 61 min | ~62% | 0.47 yuan, ~$0.069 |
| V4.1 Flash, Mortera, default effort (v98) | 8 | 3/3 | 74 | 9 min | 97% | ~$0.018 |
| anchors: tazuna own-v38 / Codex Luna | 8 / 7 | | | | | |

- The first group switch in a real run: v111 left zlkpro at call 21 ("57% cached over the last 10 calls") for hly and
  finished there. UnoRouter billed it at almost the uncached price (2.65 cents against tazuna's 0.1-cent estimate), six
  times the regular V4.1 Flash runs (~0.4 cents). An earlier 1017 run on one checked group ended at call 43 when that
  group vanished (0.92 cents); the check script crashed on a group answering `"choices": null` (fixed).
- SubRouter (new-api, shown in yuan at 6.8 per dollar): the check passed (83% cached, long call not cut); the run cached
  ~62%. Some calls failed with a 524 that SubRouter logs as "json: cannot unmarshal number 1792415975.375 into Go struct
  field ... of type int64" (kriora sends a fractional timestamp); unbilled, retried by tazuna. The judge marked it down
  for reading every zip link target when listing.
- Shannon's GPT groups for gpt-6-luna, speed test (time to the first token at max effort): 0.12x 14 s to 601 s (a 504
  from its gateway), 0.27x Pro 180-248 s, 0.19x and 0.37x Fast do not serve gpt-6-luna at the moment (404, though on
  their price lists). A Luna run on 0.12x reached the 3-hour limit after ~50 calls.

## 0.0.74-0.0.75 (2026-10-19)

- **0.0.74: on Shannon the first token is waited for 600 s** (180 s elsewhere). Its GPT groups queue calls before the
  first token (gpt-6-luna on 0.12x: median 69 s, up to 396 s in its own usage export; "Say OK." took 14 s, 179 s and
  then a 504 from its gateway at 601 s), and a call tazuna gave up on still ran and was billed: the first request of a
  run went three times.
- **0.0.75: the group list can be a file** (`TAZUNA_GROUPS_FILE`), read again at each switch. `uno_run.sh` keeps the
  file: when at most one listed group still serves the model, it checks the groups not tried yet in the background
  (`uno_route.py` with `UNO_SKIP`) and adds those that pass; the run stops only when no group is left and no check is
  running. A DeepSeek V4.1 Flash 1017 run (UnoRouter, one checked group, 0.92 cents) ended at call 43 when that group
  vanished from the price list.

## Effort on Mortera, and Shannon runs, 2026-10-19 (0.0.72-0.0.73)

0.0.73: a set `TAZUNA_PRICE` skips the provider's model list (Shannon lists a model only while an account serving it is
online; gpt-6-luna came and went within the hour). rclone, one judge call (`judge.oct.xhigh.jsonl`; this pass scored the
anchors 1-2 points lower than earlier ones, so compare within it):

| run | effort | judge | tests | turns | time | cost |
|---|---|---|---|---|---|---|
| DeepSeek, Mortera (v98) | default (max ignored) | 8 | 3/3 | 74 | 9 min | $0.018 |
| DeepSeek, Mortera (v106) | xhigh | 8 | 3/3 | 214 | 48 min | ~$0.10 |
| DeepSeek, Shannon 0.14x (v108) | max | 7 | 3/3 | 203 | 80 min | $1.03 credit, ~$0.14 paid |
| Luna, Mortera (v99) | default | 4 | 2/3 | 150 | 37 min | $0.033 |
| Luna, Mortera (v107) | xhigh | 6 | 3/3 | 99 | 18 min | $0.012 |
| anchors: tazuna own-v38 / Codex Luna | | 8 / 6 | | | | |

xhigh lifted Luna two points at a third of the cost; DeepSeek scored the same at 5.7x the cost, so DeepSeek on Mortera
is best at its default effort (quality per dollar). Shannon's DeepSeek cached 67-77% over the run.

## 0.0.72 (2026-10-19)

On Mortera Cloud:
- **`max` effort is sent as `xhigh`.** Its sources take OpenRouter's effort levels, which end at `xhigh`; Mortera forwards
  the value untouched and accepts any string (a made-up "banana" passed on all four models). DeepSeek V4.1 Flash on a
  counting question, streamed, output tokens: `low` 12.2K and 10.6K, `xhigh` 21.0K and 25.0K, `max` 16.2K and 13.8K. The
  Mortera runs before this (DeepSeek 9, Haiku 7, Luna 6) ran at the model's default effort, not at its highest.
- **A `cache_affinity_key` per conversation** (a hash of its first messages): Mortera keeps the conversation on the same
  upstream source for up to an hour, for warm caches and no switch to an account that rejects earlier thinking blocks.
Haiku's effort is likely lost either way: Mortera carries thinking settings only on a native Anthropic source, Haiku's
usage comes back in OpenAI's shape, and through Chat Completions any effort field is refused (400 or 422).

Shannon (Sub2API 0.2.17, docs on Feishu: base URL `https://api.shannonapi.xyz/v1`, tools set to Chat Completions): the
DeepSeek 0.14x group (cache read $0.0028/M) cached 0-100% over ten six-call tests, about 48% on average, with or without
`session_id`/`conversation_id` headers, `prompt_cache_key` or `user` (one combination hit 100% once, then 53% and 0%):
about $0.065 a run in real money, 3.6x Mortera. Luna on the ChatGPT 0.12x group answered once (Responses, streamed,
`high`, no output cap: 311 s, 568) and otherwise came back empty or `502`. The two 0.02x/0.05x groups never answered.
Parked.

## 0.0.71 (2026-10-19)

- **A 400 on a conversation with thinking blocks drops them and goes again** (Messages API). A thinking block's
  signature holds only on the upstream account that wrote it; Mortera Cloud's failover moves a conversation to another
  account and then answers `400 "rejected the request: it is invalid"` (reproduced with a forged signature; the same
  request without thinking blocks goes through). Haiku 5.5 died at call 39 on 0.0.70; on 0.0.71 the drop fired 2 and 3
  times in two runs and each went on.
- **Mortera's `422 model_unavailable` is tried again like a 5xx**, though it says not to retry: it passed within a minute
  for Muse Spark and ended a Haiku run at call 38.

## 0.0.70 (2026-10-19)

**Mortera Cloud** (`https://mortera.cloud/v1`, rupiah pay-as-you-go, cache at cache rates): no top-level
`cache_control` there, and GPT unstreamed there.
- Mortera sets its own cache breakpoints and writes none when a request brings a top-level one: Haiku 5.5 0% cached over
  25 calls on 0.0.69, 92-96% on 0.0.70.
- Its streamed Responses carry no usage: GPT-6 Luna looked 0% cached and the cost cap counted nothing; unstreamed, Luna
  ran at 96% cached.

## Three more gateways, 2026-10-18/19 (bench only)

`uno_route.py` now checks any gateway (`ROUTE_API`, `ROUTE_KEY_ENV`; Apizio's time-of-day price formula, Mortera's
rupiah list, Shannon at the official price times the key's group rate) and streams its test calls off UnoRouter.

| gateway | model | check | run (rclone) |
|---|---|---|---|
| Apizio (new-api, $5 free) | DeepSeek V4.1 Flash (`n/`) | no reply in 100 s, 10 tries over 2 hours | - |
| Apizio | GLM 5.3 | cache passed; long call cut twice (549 s) | - |
| Mortera | GLM 5.3 Flash | cache 99%, long call 60 s, answer 566 | stopped: one call open 27 min after 27 calls |
| Mortera | DeepSeek V4.1 Flash | cache 99%, long call not cut | **judge 9**, 3/3, 74 turns, 9 min, 97% cached, ~$0.018 |
| Mortera | GPT-6 Luna | cache 79%, long call 102 s | judge 6, 2/3, 150 turns, 37 min, 96% cached, ~$0.033 |
| Mortera | Haiku 5.5 | cache 94%, long call 5 s | 0.0.69 uncached; 0.0.70 died on thinking (39 calls); 0.0.71 on a 422 (38), on Cloudflare 524 after an hour-long upstream outage (44); then, alone, **judge 7**, 3/3, 33 turns, 19 min, 144K output (its stream no longer reported input, so cache and cost only from the balance) |
| Mortera | Muse Spark 1.3 (free) | 422 in the cache test twice; streamed with an effort, "model unavailable" | - |
| Shannon (sub2api, pooled accounts) | DeepSeek (0.05x group), GPT-6 Astra (0.02x; Luna not in the group) | "upstream temporarily unavailable" / "access forbidden", 11 tries over 2 hours | - |

Judged in one pool with the anchors (`judge.oct.mrt.jsonl`; the second pool, `judge.oct.mrt2.jsonl`, with Haiku gave every other run the same score): Mortera DeepSeek 9 ("matches the reference fix"), tazuna
own-v38 9, Codex Luna 8, UnoRouter DeepSeek v91 7, Mortera Luna 6 ("an unrequested zip pre-scan ... fails that hidden
test"). Mortera spent Rp 2,074 (about $0.13) on 5 checks and 8 runs or attempts; Apizio 3.4 cents of free credit; Shannon
nothing. Five runs at once on one Mortera key: DeepSeek ran at 79 tokens/s (83.7 alone on UnoRouter); GLM's long calls
fell from about 50 to 12-24 tokens/s, unclear whether from the load or the provider.

## `--self-review` on the own loop, DeepSeek on UnoRouter, 2026-10-18 (no code change)

Weak DeepSeek runs are scope failures in the judge's notes: "over-engineered", "an unrelated DetachAfterHijack method",
"rewrites the internal types ... the hidden tests do not compile". `--self-review` (0.0.14: finish rules in the prompt,
one turn reviewing the diff when the model first stops, "revert changes the task did not ask for") already reaches the
own loop; measured only on Opus before. Three runs (harness `tazuna-ownunorev`, groups ih-cb then b2capi, no switch),
judged in one pool per task with the uno-2 runs and the anchors (`judge.oct.rev.jsonl`):

| task | uno-2 (no review) | with review | review turn |
|---|---|---|---|
| caddy-retry | 9, 2/2, 57 turns, 0.37 cents | 9, 2/2, 46 turns, 0.28 cents | 9 calls, 3 small edits |
| rclone | 6, 3/3, 61 turns, ~0.43 cents | 8, 3/3, 80 turns, 0.96 cents | 11 calls |
| caddy-unix | 9, 7/7, 57 turns, ~0.43 cents | 4, 0/7 (suite does not compile), 80 turns, 0.70 cents | 17 calls, no edit |

Mean 7.0 vs 8.0 at one run per task (judge noise 1.5 per run), billed +58% (1.94 vs 1.23 cents; the three runs shared
one counter, split by input tokens). The caddy-unix failure came before the review: the same redesign as v76 (a new
shared socket type, the map type and the `count` field changed). The review read the diff, called it all needed and
changed nothing: "revert what the task did not ask for" catches extra changes, not a fix larger than it needs to be.
Decision: stays opt-in; no evidence it lifts DeepSeek, and it does not touch the failure that costs most.

## UnoRouter: what 29 hours of prices say, 2026-10-18 (bench only)

The public price list read every 10 minutes from Saturday 14:25 to Sunday 19:18 (170 readings,
`bench/realwork/uno-prices.jsonl`, logger `uno_price_log.sh`). Per model, per hour:

| model | groups seen / listed >95% | groups appear / vanish | cheapest group changes | cheapest input, min-median-max $/M |
|---|---|---|---|---|
| DeepSeek V4.1 Flash | 50 / 26 | 3.1 / 3.1 | 2.4 | 0.0057-0.0084-0.0130 |
| GPT-6.1 Sol | 29 / 16 | 0.6 / 0.6 | 2.2 | 0.266-0.280-0.300 |
| Grok 4.7 | 15 / 8 | 0.5 / 0.5 | 3.6 | 0.0086-0.100-0.100 |
| MiMo V2.6 Flash | 17 / 6 | 0.7 / 0.6 | 1.4 | 0.024-0.044-0.121 |
| GLM 5.3 | 24 / 5 | 1.5 / 1.5 | 0.5 | 0.011-0.011-0.098 |
| GPT-6 Luna | 23 / 10 | 0.4 / 0.5 | 0.07 | 0.0125-0.021-0.021 |
| Haiku 5.5 | 7 / 4 | 0.1 / 0.1 | 0.14 | 0.043-0.043-0.050 |

Picking the cheapest group and keeping it: for DeepSeek it was gone within 30 minutes in 39% of cases, within an hour in
49%, within 12 hours in 90%; Luna's was gone within 12 hours in 11%. A group that stays rarely gets dearer by much within
an hour (at most 2x for DeepSeek, 1.2x for Sol). The one large move was model-wide: DeepSeek's output multiplier stood at
120x input for about four hours (Saturday 15:38-19:29; 3.8-4.9x otherwise), with the input price unchanged.

Groups that have been listed for a while stay: of DeepSeek's cheapest groups 43% vanished within the hour, of the cheapest
listed for 1, 3 and 6 hours 20%, 10% and 6%, at 1.10x, 1.18x and 1.25x the price (MiMo: 13% to 4% at 1.12x; Sol 8% to 2%
at 1.03x). At 0.4 cents a run the 18% costs nothing that matters, while three vanishing groups end the run. Changes:
- `uno_route.py` tries groups listed in every reading of the last 3 hours first (when the logger runs), cheapest first
  within each half;
- `uno_run.sh` stops a run when a typical run at the current price (input, cache and output) costs over 1.5x the
  estimate at the start; it compared only the input price and would have missed the 120x output.

How often to read prices: before every run (free, one request), and every few minutes during it only as a stop guard. A
daily list is stale (90% of DeepSeek's cheapest picks gone after 12 hours); a read before every call buys nothing (a group
that stays moves little within a run); switching groups mid-run for a lower price saves fractions of a cent and costs a
cache miss, so it is not built.

## UnoRouter uno-2: a first default, 2026-10-18 (no code change)

DeepSeek V4.1 Flash on UnoRouter with group switching (0.0.69; three groups passed the check: sinnode, zlkpro, zangin):

| task | tests | judge | turns | time | cached | billed |
|---|---|---|---|---|---|---|
| caddy-retry | 2/2 | 9 | 57 | 9 min | 98% | 0.37 cents |
| caddy-unix | 7/7 | 9 | 57 | 10 min | 97% | ~0.43 cents |
| rclone | 3/3 | 7 | 61 | 9 min | 98% | ~0.43 cents |

`leaderboard.py uno-2`: judge 8.4 +- 1.1, worst 7, floor 7.5, no failure: **DeepSeek V4.1 Flash is the first model to meet
the default rule** (3+ runs, floor 7 or more, at most one failure in five). For comparison, DeepSeek on CheaperInference
scored 8-9 at 2.4-5.2 cents a run. No group switch was needed in these three runs, so switching is so far tested only in
unit tests. The two runs of one launch share the billing counter; each is about half of the 0.86 cents logged.

## 0.0.69 (2026-10-18)

**A 400 that UnoRouter passes on from an upstream ("Provider returned error ... Baidu", `bad_response_status_code`) moves
to the next group** like a dropout, instead of ending the task. The first two runs with group switching (DeepSeek, rclone
and caddy-retry over ih-cb and burngate) both ended on such a 400: caddy-retry after the task was solved (its summary was
written; the 400 came in tazuna's follow-up, so the solution was not saved), rclone after 185 calls. **Group switches are
written to the run log** (`system` / `group_switch`); they went only to stderr, which no one kept.

## 0.0.68 (2026-10-18)

**UnoRouter group switching in the own loop.** `TAZUNA_GROUPS=a,b,c` (cheapest first, the groups that passed
`bench/uno_route.py`, which now prints up to three): calls go to the current group with an `X-Group` header; when it drops
out (`get_channel_failed`, "No permission to access this group", "no available provider") the same call goes at once to
the next, and when the last 10 calls on it cached under 70% the next call does. No listed group left: the task ends with
the error, as before (no fall back to automatic routing, which picked dear groups). Why: in one day four groups vanished
between check and run or mid-run; two of them ended working DeepSeek runs (99 and 146 calls, 20 and 15 edits) that a
switch would have kept going. Prices are not re-read during a run yet (`uno_run.sh` watches them). Also 0.0.67: Experiential
Labs' hourly free limit (`insufficient_quota` with code `free_limit_reached`) is waited out instead of read as an empty
balance; a flaky test server that answered before reading the whole request is fixed.

## 0.0.66 (2026-10-18)

**A rate limit is waited out for up to 70 more minutes** (the last try repeated every 5 minutes) instead of ending the
task after ~15 minutes of tries: Experiential Labs' free DeepSeek V4.1 Flash 1017 allows 166,500 output tokens an hour,
reset on the hour, and two runs hit it at once; BeatAPI's 15 requests a minute stalled runs the same way. A run can be
interrupted while it waits. Bench: `uno_run.sh` logs why it did not start (a DeepSeek group that passed the check was gone
by the start, the second group to vanish between check and run), and the launcher checks again in that case.

## UnoRouter: Grok 4.7 and GLM 5.3 through the check, 2026-10-18 (bench only)

- **Grok 4.7:** a7-bin-704 passed (100% cached, long call 527 s, 573) and was closed to the key a minute later (403 "No
  permission to access this group"); a7-bin-709 passed too (100%, 434 s, 570), but its price rose from $0.024 to $0.10
  per M input during the run (4.1 cents for 19 calls instead of ~1): stopped. Every Grok group costs $0.10 or more now
  (~20 cents a run). Since then `uno_route.py --price` reads the price again at the start and `uno_run.sh` refuses or
  stops a run on a price rise, a vanished group or a failing cache.
- **GLM 5.3 Flash:** four groups cache (80-100%; ~2-7 cents a run), but none finished a long reasoning call: empty after
  467-486 s, an error after 180-189 s, or held open for over 40 minutes. Not usable for hard steps on UnoRouter today.
- **GLM 5.3:** cache reads cost the full input price there; the groups that cache come to $0.28-0.46 a run, the
  cheapest group cached 20-32%.
- The check takes at least 50% cached now (the price at the measured rate decides above that), asks again without tools
  when a model calls one (GLM ignores tool_choice none), and gives a group at most 15 minutes.

## UnoRouter: the full check before a run, 2026-10-17 (bench only)

`bench/uno_route.py MODEL` now runs, for the cheapest groups by the price of a whole run, until one passes: the live
price (input, cache, output) against OpenRouter's public list; caching over a conversation grown like an agent's (at
least 80%); a long reasoning call with tools that must come back; an English answer near the right number. It prints
`PIN <group>`. DeepSeek V4.1 Flash: a7-sinnode-5969 (cheapest) came back empty after 296 s, a7-ipeenk-5188 cached 34%,
a7-burngate-5609 passed (0.46 cents for the check). OpenRouter's reference for a typical run: $0.12; UnoRouter's groups
$0.007-0.011. The run pinned to a7-burngate-5609: rclone 3/3, 111 turns, 27 minutes, 12.9M input, 91% cached,
**1.9 cents billed, judge 8**, the same as CheaperInference (8 and 8 in the same pool, $0.024-0.052); the references
scored as before (Codex 7; UnoRouter's default key 9 and 6).

## UnoRouter: Haiku and Sol, pinned groups, 2026-10-17 (no code change)

Group check first (long reasoning with tools): GLM 5.3 reasoned 0-156 tokens on its cheap groups and si answered 429
after 180 s, so it was left out; all four cheapest Haiku groups returned thinking blocks; one of five Sol groups
(a7-gpt-4848) finished, four cut the call at 180 s. Sol's price there had doubled ($0.30 / $1.50 per M).

| rclone, 3 runs each | tests | judge | turns | time | cost |
|---|---|---|---|---|---|
| Haiku 5.5 high, **tazuna's Claude path** (subscription) | 3/3, 3/3, 3/3 | **7, 8, 8** | 36-54 | 8-10 min | 5-hour window 7% -> 9% for all three |
| Haiku 5.5 high, UnoRouter pinned to a7-hiyo-codex-5544 | 0/3, 0/3, 1/3 | **1, 2, 3** | 43-52 | 7 min | ~6 cents together |
| Sol max, UnoRouter pinned to a7-gpt-4848 | none finished | | 25-28 calls | | ~$1.40 together |

The UnoRouter "Haiku" wrote its summaries in Chinese to an English task and scored 1-3: the group most likely serves
another model or adds its own prompt. The Sol runs cached 54% and cost ~$0.45 each by call 28 (BeatAPI's whole run:
$0.39); they emptied the $5 balance, then the group went offline (`get_channel_failed`). References in the same pool
scored as before (Codex 7, DeepSeek CheaperInference 9, Haiku BeatAPI 8, Haiku Claude Code at max 4).

## 0.0.65 (2026-10-17)

**`TAZUNA_HEADER="Name: value"` adds one header to every model call**, e.g. `X-Group: <group>` to pin an UnoRouter group
for a run without a key per group.

Why Luna scored 2-4 through UnoRouter: a long reasoning call with tools on the Responses API never returns on some groups
(CX-Sale-duck 605 s, ih-cx 992 s, a7-ai-router 1048 s: no output), so the cheap groups cut the hard steps; Chat
Completions is no way out (with tools Luna does not reason there: 0 reasoning tokens, wrong answer). Groups that finished
a long call: a7-misy-3451, a7-jisol-5564, a7-misy-5255. DeepSeek reasons fully through UnoRouter (92,801 reasoning tokens
against 99,911 on CheaperInference for the same question).

Judged with the same reference runs as the pass below (they scored within a point of it):

| rclone etc. | tests | judge | turns | time | cost |
|---|---|---|---|---|---|
| Luna, UnoRouter pinned to a7-jisol-5564 | 3/3 | 6 | 210 | 159 min | ~$0.20 counted |
| Luna, BeatAPI / Codex (reference) | 3/3 | 7 / 7 | | 19 / 7.5 min | $0.11 / plan |
| DeepSeek, UnoRouter default key, rclone x2 | 3/3, 3/3 | 9, 7 | 134-149 | 34-37 min | |
| DeepSeek, UnoRouter default key, caddy-unix x2 | **0/7**, 7/7 | **4**, 9 | 86-143 | | |
| DeepSeek, UnoRouter default key, caddy-retry x2 | 2/2, 2/2 | 9, 9 | 65-126 | | |
| DeepSeek, CheaperInference (control) | 3/3, 7/7, 2/2 | 8, 9, 8 | 60-77 | 12-15 min | $0.04-0.05 |
| DeepSeek, UnoRouter (earlier run) / CheaperInference, 0.0.64, rclone | 3/3, 3/3 | 8, 8 | 81, 77 | 17, 15 min | ~$0.01, $0.05 |

Luna on a vetted UnoRouter group works but is slower, dearer and no better than BeatAPI. DeepSeek on UnoRouter's default
key matched CheaperInference on 5 of 6 runs; one broke the package's tests. With automatic routing its runs cached less
(57-83% against 96% earlier) and took about twice the turns, and UnoRouter billed ~$1.27 for these 7 runs against ~$0.55
estimated at the cheapest group's prices: routing also used dearer groups. CheaperInference's balance ran out (402).

## Judge pass, 2026-10-17 (no code change)

One judge pool per task (Opus xhigh with the reference fix, 1 pass, so a score can swing by about 2), 3 calls: 5-hour
window 4% -> 6%, week 0% -> 1%, no extra usage.

rclone, latest run per model and provider (tests, judge, billed):

| model | provider | tests | judge | cost per run |
|---|---|---|---|---|
| DeepSeek V4.1 Flash | CheaperInference (0.0.38, anchor) | 3/3 | **9** | $0.024 |
| DeepSeek V4.1 Flash HC | BeatAPI, 0.0.57 | 3/3 | 8 | $0.18 |
| DeepSeek V4.1 Flash | UnoRouter (ih-cb) | 3/3 | 5 | ~$0.03 |
| GPT-6.1 Sol | BeatAPI | 3/3 | 8 | $0.39 |
| GPT-6.1 Sol | UnoRouter | 3/3 | 8 | $0.11 |
| GPT-6 Luna | BeatAPI, 2 runs | 3/3, 3/3 | 7, 7 | $0.08-0.11 |
| GPT-6 Luna | Codex CLI (ChatGPT plan) | 3/3 | 7 (8 in two earlier pools) | plan |
| GPT-6 Luna | UnoRouter si, xhigh / max | 3/3, 2/3 | **4, 2** | ~$0.02 |
| MiMo V2.6 Flash | UnoRouter | 3/3 | 7 | ~$0.03 |
| Claude Haiku 5.5 | BeatAPI, old route, 2 runs | 3/3, 2/3 | 8, 4 | ~$0.05-0.09 |
| Claude Haiku 5.5 | UnoRouter | 2/3 | 4 | $0.15 |
| Claude Haiku 5.5 | Claude Code (subscription) | 2/3 | 3 | plan |

The same model scores lower through UnoRouter than elsewhere (Luna 2-4 vs 7, DeepSeek 5 vs 8-9; Sol is the exception at
8), and UnoRouter reports a third of the output tokens: its upstreams likely give the model less reasoning, so part of its
low price is a weaker model. The cheap UnoRouter Luna runs are not a win.

DeepSeek HC on BeatAPI by tazuna version (rclone, caddy-unix, caddy-retry): 0.0.53 (two rounds) 6/8, 4/9, 9/5 = 6.83;
0.0.55 8, 7, 1 (no change on caddy-retry) = 5.33; **0.0.57 8, 9, 8 = 8.33**, the best of the three, with fewer turns and
less input (see 0.0.61).

## 0.0.64 (2026-10-17)

**An empty 200 to an unstreamed call is sent again as a stream** (UnoRouter): some of its upstreams cut a slow
unstreamed call at ~90 s with an empty 200 (0 tokens in and out) instead of the 413 handled in 0.0.63. (Written by
another assistant while this one was at its usage limit; reviewed, tested.)

GPT-6 Luna max on UnoRouter with automatic group routing (cheapest group of the hour, not si), 2026-10-16 evening: 1/3,
44 turns, 69 minutes, 3.6M input, 89% cached, ~2 cents, and no edit at all (four empty replies in a row above 105K, before
this fallback existed); a second run with the fallback edited and tested, then was stopped by its watch at 49% cached
after 40 calls (4.6 cents). On the si group earlier that day: 3/3 and 2/3 in 7-9 minutes. The group decides: pin a caching group
(`uno_route.py`) rather than trust automatic routing.

## 0.0.63 (2026-10-16)

**UnoRouter calls are no longer streamed** (a 413 for a long call switches that call to a stream): UnoRouter caches only
calls that are not streamed. Same conversation on its si group: streamed 0 / 0 / 0 tokens cached on calls 2-4, not
streamed everything before the new text; the billing log never showed a cache read for a streamed call. This explains
every UnoRouter GPT run so far (0-35% cached). BeatAPI caches streamed calls (97%), so streaming stays the default
elsewhere; `TAZUNA_STREAM=0/1` decides for any provider. **A call rejected for `max` effort goes again at `xhigh`**
instead of ending the task (one of si's upstreams accepts none ... xhigh only; the 400 is free and takes 1 s).

GPT-6 Luna, rclone, UnoRouter's si group (today's cheapest, $0.021 / $0.0021 cached / $0.105 per M):

| | tests | turns | time | input | cached | billed |
|---|---|---|---|---|---|---|
| 0.0.61, streamed, max | stopped by the 400 after 10 calls | | | | 0% | |
| 0.0.61, `TAZUNA_STREAM=0`, xhigh | 3/3 | 122 | 404 s | 3.7M | 92% | 1.6 cents |
| 0.0.63 defaults, max | 2/3 | 130 | 515 s | 5.9M | 96% | 1.9 cents |
| BeatAPI, cache key, max (0.0.60, 2 runs) | 3/3, 3/3 | 70, 102 | 17-19 min | 4.5-7.1M | 97% | 8-11 cents |

The fastest and cheapest Luna runs so far (not judged yet). UnoRouter reports few output tokens (12-16K per run against
42-50K on BeatAPI), though the model reasons. Group prices change by the hour (si was the dearest group the night
before): **`bench/uno_route.py MODEL`** lists a model's groups by today's price (UnoRouter's public `/api/pricing`) and
tests caching on the cheapest few with a growing conversation, through the `X-Group` header (no key per group).

Other models through UnoRouter's cheapest group (probe, then one rclone run at max):
- **MiMo V2.6 Flash:** UnoRouter 3/3, 211 turns, 105 minutes, 20.5M input, 98.5% cached, ~2.8 cents billed. BeatAPI
  ($0.098 / $0.00196 / $0.196 per M, caches streamed calls): 147 calls in 99 minutes without changing a file (searching
  and printing code only), stopped at ~15 cents. (The probe's 0% for MiMo, DeepSeek and GLM was a bug in the probe:
  UnoRouter's Chat Completions usage has `input_tokens: 0` next to `prompt_tokens`, and the probe read the first.)
- **DeepSeek V4.1 Flash:** UnoRouter 3/3, 174 turns, 30.3 minutes (1821 s), 18.7M input, 97.4% cached, ~3.2 cents billed ($0.021 counted). Both `ih-cb` and the `a7-*` groups cached ~100% in the probe once `uno_route.py` read `prompt_tokens` when `input_tokens` is `0` (`a7-*` returns `"input_tokens": 0` alongside `prompt_tokens`). **GLM 5.3** (si, $0.011 per M): 37%.

## 0.0.62 (2026-10-16)

**The server-side clearing of old tool results (0.0.60) is removed.** Haiku 5.5 lost code it had read, read it again and
never got to the change: at high effort on BeatAPI 163 turns, 0 edits, $0.45, stopped (60% cached: each clearing
rewrites the cache); at max 146 turns without finishing (~$0.8). Keeping the last 5 tool results is too few, and a
higher number would save little. Claude's context is left to grow; effort is the lever for its size.

**GPT-6 Luna through UnoRouter's a7-5053 group** (the best of five group keys in a 4-call probe: every repeat cached):
the real run cached 58% early and nothing after 10:20, calls took a median 77 s, and at 116 minutes and 37 turns the
group went offline (`get_channel_failed`), ending the run; 9.1 cents billed. Its log shows why: a miss is billed as a
cache write at 1.25x input (~10x a hit), and the input count fell five times between consecutive calls (100,236 ->
93,400) although the history only grows: the group's upstreams add hidden prompts of different sizes, so a switch is a
miss. A short probe cannot show this. GPT runs stay on BeatAPI with the cache key (97% cached, 17-19 minutes, $0.08-0.11).

## 0.0.61 (2026-10-16)

Four own-loop changes, each measured on rclone (October set) with the build named; not judged yet (weekly limit).

**0.0.58: Claude models (`claude-`) use Anthropic's Messages API.** Thinking goes back with the history (signature and
all, as Anthropic requires during tool use), `thinking: adaptive` with `output_config.effort` (so max works), a top-level
`cache_control` breakpoint that moves with the conversation, and all tool results of a turn in one user message. Through
a gateway's Chat Completions the thinking was dropped and effort rejected: one of three Haiku runs ended in nothing but
empty replies. Haiku 5.5 max on BeatAPI, 3 runs: no empty reply and no nudge in 139 calls, but kept thinking grew the
context to 143-334K, past BeatAPI's 100K line where Haiku costs 5x; 16 calls missed the cache entirely (after calls held
by BeatAPI's limit of 15 requests per minute per key, and some 12-22 s after a hit). About $3 billed for the three;
stopped at 43-48 turns.

**0.0.59: GPT models send `prompt_cache_key`** (the session id) on the Responses API. Probe on BeatAPI, same 10K-token
prompt 4 times: without it 31% cached and ~3,800 more input tokens per call; with it 99.97% from the second call.

| rclone, own loop, BeatAPI | tests | turns | input | cached | billed |
|---|---|---|---|---|---|
| GPT-6.1 Sol max, 0.0.58 | stopped | 29 | ~1.7M | 18% | $1.35 |
| GPT-6.1 Sol max, 0.0.59 | 3/3 | 42 | 3.1M | 96.5% | $0.39 |
| GPT-6 Luna max, 0.0.55, 2 runs | 3/3, 2/3 | | | 47% | ~$0.19 each |
| GPT-6 Luna max, 0.0.60, 2 runs | 3/3, 3/3 | 70, 102 | 4.5M, 7.1M | 97% | $0.08, $0.11 counted |

**0.0.60: Claude models clear old tool results on the server** (context editing, `clear_tool_uses_20250919`): above 80K
input tokens the oldest go, the last 5 stay, at least 20K at a time. The context fell from 80K back to ~22K each time,
but BeatAPI served 3 of the first 62 calls uncleared (106-198K): its upstreams differ. Haiku max still thought a lot
(1.23M output tokens in 146 turns) and hit the 3-hour limit without finishing: ~$0.8 billed, no result. Max effort is
not worth it for Haiku on this route.

**0.0.61: the 180 s call limit is on the reply's start only;** a started stream may run 15 minutes. Cut at 180 s,
UnoRouter's slow Luna calls (100-500 s) were billed anyway, with the input counted twice, and then sent again. Luna max
on UnoRouter's default group with the fix, 2 runs: both hit the 3-hour limit without finishing (~100 turns in the first 2
hours, 0% cached, calls of 100-500 s), $1.00 billed. BeatAPI did the same task in 17-19 minutes.

Also measured:
- **DeepSeek V4.1 Flash HC, 0.0.53 vs 0.0.57** (BeatAPI, same time, 3 tasks): tests 12/12 both, turns 528 vs 332,
  input 48.4M vs 21.8M, $0.68 vs $0.30. With the round before (0.0.53 vs 0.0.55): tests 17/24 vs 23/24, input -32%, cost
  -42%. Times not comparable (rate limit).
- **GPT-6.1 Sol on UnoRouter** (0.0.58): 3/3, 70 turns, 4.3M input, 95% cached, $0.11 billed.
- **UnoRouter** routes each model through groups of upstream accounts, set per API key. Luna probe, same 9K prompt 4
  times per group key: a7-5053 and ih-cx hit the cache on every repeat (~$0.010 and ~$0.012 per M input effective);
  CX-Sale-duck (the default) 1 in 3 (~$0.017); si (list price) 2 in 3 (~$0.068); a7-hlgbao1908-3844 never, and adds
  ~2,500 prompt tokens per call. Its Luna reasons (77-322 output tokens for a two-character answer) but reports no
  reasoning tokens; its Haiku returns no thinking at all.
- **BeatAPI:** 15 requests per minute per key across all models; more than 2-3 runs at once only add waiting. It bills
  cache writes at the 1-hour rate and settles minutes late.

## 0.0.57 (2026-10-15)

**Claude models on a gateway's Chat Completions route:** no `reasoning_effort` for `claude-` models (BeatAPI rejects
Haiku 5.5 with one: "requires adaptive thinking"; the model then runs at the gateway's default effort). **Streamed tool
calls are keyed by their `index`:** BeatAPI counts indexes across content blocks (text 0, tools 1, 2, ...), which left an
empty call at index 0 and failed the next request ("custom tool name is invalid").

Haiku 5.5 on rclone (October set; hidden tests, not judged yet):

| | tests | turns | time | input (cached) | output | cost |
|---|---|---|---|---|---|---|
| Claude Code through tazuna (subscription, max) | 2/3 | 118 | 3697 s | 47.6M (98%) | 441K | plan ($5.88 reported by the CLI) |
| own loop, UnoRouter, max | 2/3 | 91 | 2023 s | 6.4M (76%) | 174K | $0.15 billed |
| own loop, BeatAPI, default effort, 3 runs | 3/3, 1/3, 2/3 | 45, 19, 48 | 873-1353 s | 0.6-2.7M (73-95%) | 50-97K | $0.03-0.06 counted, billed ~1.5x |

On average the own loop matches Claude Code with Haiku at about 1/40 of the cost, but BeatAPI's runs vary. The 1/3 run
changed nothing: after 17 turns every reply came back empty, through 3 retries and both nudges. Likely cause: the
OpenAI-format translation drops Claude's thinking blocks, so a turn that ends in thinking alone arrives empty, and asking
again repeats it. Next: the own loop speaks Anthropic's Messages API for Claude models (thinking kept, effort set, cache
control).

## 0.0.56 (2026-10-15)

**The own loop streams its model calls** (`stream: true`; `TAZUNA_STREAM=0` turns it off) and puts the pieces back into a
whole reply. The answer is the same; gateways cap replies that are not streamed (UnoRouter: complete within 90 s, which a
130K-token prompt cannot meet: HTTP 413, and the task ended). Checked live on BeatAPI, Experiential Labs and UnoRouter.
**An empty reply (no text, no call) is asked again** up to 3 times (5, 15, 30 s) before the nudge; an error inside a
stream is retried like a 5xx. **Usage in either API's field names** (UnoRouter answers the Responses API with Chat
Completions usage).

GPT-6 Luna max on rclone, one judge pool (Opus xhigh with reference, 1 pass):

| | tests | judge | cost per run |
|---|---|---|---|
| Codex CLI (ChatGPT plan) | 3/3 | **8** (8 in the earlier pool too) | plan |
| tazuna own loop, BeatAPI, 0.0.55, 2 runs | 3/3, 2/3 | 8, 5 | $0.19 |
| tazuna own loop, BeatAPI, 0.0.54 | 3/3 | 6 (8 in the earlier pool) | |
| tazuna own loop, UnoRouter, 0.0.55, 2 runs | 1/3 (three empty replies), 2/3 | 1, 4 | $0.05 |

Codex is consistently at 8; tazuna with Luna reaches 8 but varies (5-8), and the same patch scored 6 and 8 in two pools,
so one judge pass swings by about 2 points. UnoRouter's Luna route returned empty replies and failed with "All accounts
failed. Tried 3 accounts": it pools accounts, so its GPT models are of the same unclear origin as apinex's. Not used for
GPT or Claude models.

## 0.0.55 (2026-10-15)

**A headless own-loop task no longer ends the moment the model answers without a tool call while nothing has changed.**
It gets up to two nudges ("you stopped without changing any file; continue, or reply DONE and say why"); an empty reply
is nudged in chats too. Before, any reply without a tool call counted as done: two rclone runs (BeatAPI's regular
DeepSeek route, UnoRouter) stopped after a plan or an empty reply, changed nothing, and were reported as successes; the
repo's own tests could not catch it, since they still pass with no change. Nudges show in the transcript.

**Luna vs Codex, again** (rclone, one judge pool, Opus xhigh with reference): Codex 8; tazuna 0.0.54 8 (input 6.3M vs
4.7M); 0.0.53 8; 0.0.52 (BeatAPI) 5; 0.0.38 (CheaperInference) 7. Quality equal now; input 1.3x Codex's.

**UnoRouter** (named German operator, OpenAI-compatible, `https://api.unorouter.com/v1`), DeepSeek V4.1 Flash max,
unpinned (`owned_by: openrouter`), rclone: before the fix 1/3 (stopped on an empty reply after 35 turns, no change,
$0.037); with it 3/3, 83 turns, 1138 s, 4.3M input, $0.16. No cached tokens reported; input $0.01/M, output $1.20/M:
6-8x CheaperInference (~$0.02) and BeatAPI HC ($0.027) for this task. Not used.

## 0.0.54 (2026-10-15)

**`read` returns at most 250 lines unless the model gives a limit,** with a note on the rest ("lines 1-250 of 900; read
with offset=251 for more"). **On the own loop, a repeat of an unchanged read points back to the earlier result** instead of
sending it again (nothing leaves the conversation, unlike the elision tried in 0.0.38). **Background processes no longer
outlive a task:** what a command leaves running (`server &`) is recorded (pid and start time) and killed when the task
ends, or by the next engine if this one was killed; a background process holding the output pipe no longer blocks the
tool call (2 s, then a hint to redirect). The benchmark runner kills the whole process tree at its time limit. Found
because timed-out runs had left a Caddy server, two test backends and an engine running for a day and a half.

A/B on BeatAPI, old (0.0.53) vs new, same time, one run each:

| | old: tests | old: turns / input | new: tests | new: turns / input |
|---|---|---|---|---|
| GPT-6 Luna max, rclone | 3/3 | 127 / 10.1M | 3/3 | **100 / 6.3M (-37%)** |
| DeepSeek V4.1 Flash HC max, caddy-retry | 2/2 | 90 / 5.3M | 1/2 | 31 / 0.8M |
| DeepSeek HC, caddy-unix | 0/7 | 139 / 8.4M | **7/7** | 133 / 7.9M |
| DeepSeek HC, rclone | 3/3 | 195 / 19.0M | 3/3 | 240 / 25.0M |

Luna: a third less input at the same result (Codex used 4.7M on this task). DeepSeek: tests 11/12 vs 5/12, tokens about
equal; BeatAPI was slow and erratic that day (rclone took 195-240 turns, 58 the night before), so the DeepSeek pairs are
noisy. In the failed caddy-retry run every read had an explicit range: the window was not the cause. No process was
left behind after these runs.

## 0.0.53 (2026-10-15)

**GPT models use the Responses API on any provider** (by model id `gpt-`; BeatAPI lists every model as "openai").
**Benchmark kit: Codex CLI as a harness** (`codex@MODEL:EFFORT`, the user's own ChatGPT plan through the official
client, a clean `CODEX_HOME` with only the login, a minimal environment).

First "own loop vs the model maker's harness" data point, rclone (October set), one run each, one judge pool (Opus xhigh,
with reference):

| | tests | judge | time | turns | input | cache | cost |
|---|---|---|---|---|---|---|---|
| GPT-6 Luna max, **Codex CLI** | 3/3 | **8** | **453 s** | 106 actions | **4.7M** | 96% | plan |
| GPT-6 Luna max, tazuna own loop, CheaperInference (0.0.38) | 3/3 | 7 | 1451 s | 119 | 14.6M | 99% | $0.133 |
| GPT-6 Luna max, tazuna own loop, BeatAPI | 2/3 | 5 | 728 s | 72 | 4.4M | 47% | $0.111 |
| DeepSeek V4.1 Flash max, own loop, CheaperInference | 3/3 | **9** | 1575 s | 77 | 4.4M | 98% | $0.024 |
| DeepSeek V4.1 Flash **HC** max, own loop, BeatAPI | 3/3 | **9** | 641 s | 58 | 3.2M | 97% | $0.027 |
| DeepSeek V4.1 Flash max, own loop, BeatAPI (regular) | 1/3 | 1 (no change) | 965 s | 39 | 1.8M | 39% | $0.102 |

With Luna, Codex is a point better at a third of the time and input tokens: the own loop has a real gap with GPT
models (next: where the 3x tokens go). With DeepSeek the own loop is the best result in the pool. BeatAPI's high-cache
route (`deepseek-v4.1-flash-hc`, $0.105/$0.0021/$0.42 per M, doubled on weekdays 09-12 and 14-18 Beijing time) matches
CheaperInference at about the same cost and faster; its regular route caches poorly and its run changed nothing.

## 0.0.52 (2026-10-14)

**`TAZUNA_PRICE=input,cached,output`** (USD per million tokens) for providers whose model list has no prices: the own
loop's dollar cap needs one.

First use, apinex (DeepSeek V4.1 Flash max, own loop, rclone from the October set; the provider reports no cached
tokens and bills two identical requests the same):

| | result | time | turns | cost |
|---|---|---|---|---|
| CheaperInference (earlier runs) | 3/3 | 352-1575 s | 39-89 | $0.010-0.026 |
| Experiential Labs | 3/3 | 593-1119 s | 60-91 | $0.086-0.204 |
| apinex free tier | stopped: 10M free tokens used up | 2354 s | 84 | $0 |
| apinex paid (5 requests/minute) | stopped by hand, unfinished | 2120 s | 115 | $0.465 |
| apinex `claude-opus-5.5` medium (own loop) | 2/3 | 391 s | 25 | $0.270 |
| BeatAPI DeepSeek (cache hits 39%) | 1/3 | 965 s | 39 | $0.102 |

DeepSeek there: about $0.06 per million input tokens, but every re-sent token is billed in full: agent loops cost 20x and
more. Its Opus 5.5: a flat ~$0.50 per million tokens (about a tenth of Anthropic's list price, so of unclear origin), fast
and few turns, but 2/3 tests at 10-25x DeepSeek's cost on CheaperInference. BeatAPI passes caching through, but only 39%
of input came from cache (97-99% elsewhere) and the run solved 1 of 3 (CheaperInference: 3 of 3 in every run). None is
used; CheaperInference stays the cascade's provider.

## 0.0.51 (2026-10-14)

**`--review-model` uses the five-lens review prompt** (bench/review-lens.txt: acceptance criteria with a counterexample,
every other reader and writer of the touched data, partial failure and retries, lifecycle of new state, actors and
variants). Only Critical and Major findings go back, each with a failure example, and the implementer is told to fix
with the smallest change. **Fixed:** with boss mode the review started at the first result, while subagents were
still working in the background (3 of 5 runs below), so it saw half a change; it now waits until no background task
runs.

First measurement (5 of the user's company tickets, boss + Opus 5.5 high reviewer, 1 run; 3 of the 5 reviews hit the
bug above): the peer's round-1 defects that apply, 9 of 16 with the review as without it; cost $14.68 vs $8.90 (+65%).
The reviews raised real issues the peer only found in later rounds (a gate a product swap never closes, mismatched
`anchorStepKey`), which this check does not count. Stays opt-in; a clean rerun of the 3 affected tickets and a judge
pass decide.

## 0.0.50 (2026-10-13)

**rustls instead of the system's TLS, and a size-tuned release build (strip, LTO, one codegen unit).** Linking the macOS
Security framework for the own loop (0.0.28) cost every tazuna process ~4.4 MB of memory at start, used or not: the UI
went from 7.2 to 11.6 MB and the tool server from 2.1 to 6.4 MB (bisected over 71 commits; 0.0.41's "UI 7 MB" was Tier 0
at 0.0.20). rustls is plain Rust code that stays out of memory until a provider is called. It made the binary 1.3 MB
larger; strip and LTO took that back and more.

| Tier 0 | 0.0.49 | 0.0.50 |
|---|---|---|
| binary | 4.04 MB | 3.35 MB (−17%) |
| UI memory (animating) | 11.6 MB | 7.3 MB (−37%) |
| tool server memory | 6.3 MB | 2.1 MB (−67%) |
| startup | 9.1 ms | 7.2 ms |
| UI CPU | 2.0% | 1.2-1.7% |
| replay render | 10 ms | 8 ms |

Own loop, one small fix (`bench/agent_footprint.py`): fixed on CheaperInference (22.2 MB peak, engine 19.3 MB) and on
Experiential Labs (20.8 MB), against 27 MB at 0.0.41. Root certificates now come from the bundled Mozilla list
(webpki-roots), not the system keychain: a provider behind a private CA would need its certificate added there. A clean
release build takes ~45 s.

## 0.0.49 (2026-10-13)

**Boss mode is the default for `--run` on Opus on the claude path.** Opus only directs; Haiku subagents read, edit and
run the tests (`--boss haiku`, 0.0.32). `--no-boss` turns it off; `--boss MODEL` picks another worker model. Interactive
sessions, the tiny-repo Sonnet lane and the own loop are unchanged (not measured with boss). Fixed on the way: `--boss`
switched an untrusted repo from the lean profile to the repo profile, so the repo's hooks and settings ran without trust.
Boss now turns itself off in an untrusted repo (with a warning when it was asked for).

Company tickets (5 company tickets × 2 runs, Opus 5.5 medium; one judge pool, Opus xhigh with reference; 698 and 870 from
the 0.0.37 pool with 2 passes, 872, 921 and 946 judged again with 1 pass to include the 3 new boss runs):

| | judge | cost per ticket | turns | time | new type errors / failing unit tests |
|---|---|---|---|---|---|
| stock Claude Code (cc) | 6.15 | $2.67 | 49 | 12 min | 0 / 0 |
| tazuna default until now (repo profile) | 5.90 | $2.18 | 33 | 31 min | 0 / 0 |
| tazuna `--boss haiku` | 5.25 | $1.38 (−37%) | 14 | 23 min | 0 / 0 |

Judge −0.65 against the old default, within the ±0.75 noise threshold; cost −37%, past it. On the Go tasks boss was −0.13
at −32% (0.0.48 table). By the quality-per-dollar rule this makes boss the default. The drop is close to the threshold
and concentrated in the 3 new runs (4, 5 and 2 on 872, 921 and 946, each the lowest on its ticket; the judge named missed
edge cases, e.g. a removed guard that re-opens T-619). Edge cases: 2.90 vs 3.45. If later tickets confirm a real
drop, the next lever is a reviewer pass on the boss's diff, not dropping boss. The 3 new boss runs cost $0.94-0.99 each
and finished in 15-18 minutes.

Benchmark note: `tazuna` harnesses in `bench/` now run with boss unless they pass `--no-boss`.

Follow-up, same day: **boss + an Opus 5.5 high reviewer** (`--review-model claude-opus-5-5 --review-effort high`, 1 run
per ticket) to buy the edge cases back. Fresh judge pool over all 5 tickets (1 pass, with reference, 7 candidates each):
stock 5.90 at $2.67, tazuna without boss 5.90 at $2.18, boss 5.20 at $1.38, boss + reviewer 5.20 at $2.15. The reviewer
found problems in 4 of 5 patches (review $0.11-1.12, mean $0.63); edge cases rose (3.2 vs 2.8) but scope fell (2.8 vs
3.2): the fixes it asked for widened the patches. Same score at the old default's price: not adopted. The boss gap held
in the second pool (−0.70), so on tickets boss is consistently ~0.7 lower; it stays the default for `--run` by the
quality-per-dollar rule, and `--no-boss` is the choice for a ticket where quality matters more than cost.

## 0.0.48 (2026-10-13)

**`--explorer MODEL@URL` (opt-in): Opus hands code questions to a cheap model on tazuna's own loop.** `tazuna
explore-mcp` serves one MCP tool, `explore`, answered by MODEL with read-only tools of its own (`read`, `search` = grep,
`list` = find; no shell, paths inside the repo only, so no key files or other projects reach the provider). The code
leaves the machine, so the host must be trusted or `--data any`. The explorer's cost lands in the result
(`explorer_cost_usd`, and in the total). A security review caught the first version, which gave the explorer bash behind a
word list (`rg --pre`, `git -c core.pager`, `sed 'w file'` and `sort -o` got through) and an unrestricted `read`.

Measured on the 6 Go tasks (Opus 5.5 medium, DeepSeek V4.1 Flash max as explorer, 1 run; judge 1 pass with reference):

| | hidden tests | judge (with ref) | cost (6 tasks) |
|---|---|---|---|
| tazuna default (Haiku explorer, 2 runs) | same | 7.13 | $3.97 |
| Opus + DeepSeek explorer | same (terraform 1/3, hugo-template 7/8, rest full) | 7.33 | $4.31 (+9%) |
| `--boss haiku` (2 runs) | same | 7.00 | $2.70 |

No saving: Opus asked the explorer 2-3 questions per task and read and searched on its own the rest of the time (25 own
calls against 2 questions on hugo-template-return); each DeepSeek answer took ~4 minutes on CheaperInference, so runs got
up to 3x longer. Stays opt-in. Opus only stops paying for reading when it cannot read at all, which is what `--boss` does.

## 0.0.47 (2026-10-13)

**A model call that times out gets twice the time on the next try** (180 s, then 360, 720, at most 15 minutes). At the
official speed (~30 tok/s), MiMo V2.6 Pro's reasoning answers take over 3 minutes; every try was cut off at 180 s, and a run
made 26 calls in 2 hours.

**Gauge run for the model check's first flag** (MiMo V2.6 Pro for the cascade's cheap step: +0.08 over DeepSeek V4.1 Flash
on public benchmarks). caddy-unix (Opus fails it, DeepSeek solves it), own loop at max, one Opus judge call:

| | hidden tests | judge | cost | time | output tokens |
|---|---|---|---|---|---|
| DeepSeek V4.1 Flash, CheaperInference (0.0.38) | 7/7 | 9 | $0.02 | 44 min | 37k |
| MiMo V2.6 Pro, Experiential Labs (156 tok/s) | 7/7 | 9 | $0.67 | 59 min | 555k |

Same result at ~30x the cost: MiMo writes 15x the output. DeepSeek stays the cheap step. Experiential Labs serves MiMo at
5x the speed Artificial Analysis measures for the official API, with no quality loss on this task. The other four tasks
were stopped when the Experiential Labs balance ran low; the CheaperInference run (official speed) hit the timeout above.

## 0.0.46 (2026-10-12)

**`ctrl-x` stashes the message:** it goes aside and the composer clears; after the next message is sent it comes back by
itself, and `ctrl-x` on an empty composer brings it back at once (with both, they swap). **`/vim`: modal editing in the
composer**, remembered across sessions: esc for normal mode (`h l w b e 0 ^ $ x X D C dd cc dw cw j k`), `i a I A o` to type
again; enter still sends, ctrl keys work as always, and esc in normal mode with nothing typed stops the run (it never clears
the text). The composer shows `-- NORMAL --` / `-- INSERT --` while typing. Checked in a pseudo-terminal: stash and unstash,
`/vim` on and off, and "fix the parser bug" + esc `0 w dw` became "fix parser bug" in normal mode.

## 0.0.45 (2026-10-12)

**`/rewind`: undo a message and everything after it.** It lists the messages sent so far; enter rewinds files and
conversation, `f` files only, `c` the conversation only. Files: claude's own file checkpoints
(`CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING`, live sessions only) and its `rewind_files` request, with a dry run first that
names the files. Conversation: claude restarts at the last reply before that message (`--resume-session-at`, as a fork of
the session), and the message comes back into the composer to edit and send again. Each typed message carries an id
tazuna gives it, which is what both take. Checked in a pseudo-terminal against Haiku: after "create a.txt with one" and
"append two", `/rewind` + enter reported "restoring 1 file(s): a.txt (+1 −2)", a.txt held only "one" again, the second
message was back in the composer, and asked about its previous message claude named only the first. Limits: claude
checkpoints only its own edit tools, so in the lean profile there is nothing to restore (tazuna says so); not on the own
loop yet.

**Text from outside cannot drive the terminal.** Every transcript row now passes the same filter as permission questions
and the task view: escape sequences are dropped whole and other control or invisible characters show as `�`; the Cockpit's
file list and tool names too. Before, model replies, tool output and notices (a file name in the rewind notice, an error
text) reached the screen unfiltered, so a crafted file name or command output could have set the window title, written the
clipboard or cleared the screen (found by a security review of the rewind notice). Replay render time unchanged (9 ms).

## 0.0.44 (2026-10-12)

**`ctrl-b`: the background tasks of a session** (commands claude runs with `run_in_background`, Monitors, background
subagents): status, age and the latest output of the selected one, refreshed every second; `x` stops the selected task, the
run goes on. While one runs, the composer shows `[N background · ctrl-b]`. Built on claude's own stream: `task_started`,
`task_updated` and `task_notification` events, and the `get_task_output` and `stop_task` control requests (the same data as
Claude Code's `/tasks` view). Checked in a pseudo-terminal against Haiku: a 60-second loop showed as running with its
output ticking, and `x` stopped it. Only with Claude Code's own tools (repo profile); the lean profile's bash and the own
loop run every command to its end. Task output and descriptions pass through the same filter as permission questions: every
escape sequence is dropped whole (CSI, OSC up to BEL or ST, DCS/APC/PM/SOS) and any other control or invisible character
shows as `�`, so a command's output cannot set the window title, write the clipboard or move the cursor (a security
review caught the first version, which only removed colour codes).

## 0.0.43 (2026-10-12)

**`ctrl-g` opens the message in your editor** (`$VISUAL`, else `$EDITOR`, else `vi`; a command like `code --wait` works).
tazuna steps out of the screen while the editor runs; what you save comes back into the composer, and a failing editor
leaves the message as it was. Checked in a pseudo-terminal: the edited text is back in the composer and the screen redraws.
The temporary file is created exclusively with mode 0600 under an unguessable name (a security review flagged the first
version's predictable name: in a shared /tmp a planted symlink could have redirected the write).

## 0.0.42 (2026-10-12)

**The own loop asks before commands and edits.** With `--provider`, the ask mode now asks before every `bash`, `write` and
`edit` (reading stays free) and the edits mode before `bash`; shift-tab switches mid-run. The engine sends claude's own
`can_use_tool` request, so tazuna's question UI, "always" answers and an interrupt while a question is open work as on
claude. Checked against DeepSeek over the engine's protocol: it read the file, asked before its edit, the answer "no" left the
file unchanged, and the model explained the fix instead. Plan mode stays claude-only (it needs claude's plan approval);
shift-tab skips it with `--provider`. `--run` now says that `--mode` does not apply to headless runs instead of ignoring it.

## 0.0.41 (2026-10-12)

**The cascade is the own loop's default.** With `--provider`, a task the own loop cannot finish (tests still failing, an
error, no change, the budget spent) goes to Opus 5.5 medium on claude without `--escalate`; `--no-escalate` keeps the own
loop's result. The `cascade` preset no longer needs the flag. **Model calls time out after 180 s** (was 300): of 15,505
recorded DeepSeek and Luna calls, the median took 15 s, 99% under 83 s and 0.1% over 180 s, while a provider that accepts a
call and never answers stalled a run for an hour across the retries.

## 0.0.40 (2026-10-12)

**Own loop on Experiential Labs** (`--provider https://api.experientiallabs.ai/v1`): its model list gives prices in nano-USD
and names the upstream provider in `data_policy`; both are read now, so GPT-6 Luna there goes through the Responses API.
**Retries span ~15 minutes** (a free model "at capacity" ended all seven runs of a benchmark at 4 minutes), but a 429 that
waiting cannot fix (`insufficient_quota`, a model locked until a purchase) ends the run at once.

**Cheap models next to DeepSeek V4.1 Flash** (own loop, max effort, October tasks; no judge yet):

| | provider | runs | cache hits | speed | cost vs DeepSeek | result |
|---|---|---|---|---|---|---|
| Qwen3.8 Flash | CheaperInference | rclone, gitea (stopped at ~70 min, balance) | 82-95% | 25-40 tok/s | 2-3x | none finished; DeepSeek: 12-26 min |
| GLM-5.3 Flash | CheaperInference | same | 16-58% | 8-28 tok/s | 4-10x | none finished |
| GLM-5.3 Flash | Experiential Labs | rclone (call hung 20+ min), gitea (stopped at $0.20, 84 min) | 79-96% | 30-50 tok/s | 5-6x | none finished |
| Qwen3.8 Flash Next (free) | Experiential Labs | 7 tasks | - | - | free | "at capacity" for free accounts; unusable |
| Qwen3.8 Flash | Experiential Labs | - | - | - | - | locked until credits are bought |
| DeepSeek V4.1 Flash | Experiential Labs | rclone | 95% | 76 tok/s | 8-14x (list price 4x, more output) | 3/3, judge 9.5 / 7.5 |

None beats DeepSeek on CheaperInference on price or speed; DeepSeek stays the cascade's first step.

**"Few turns" prompt for the own loop, measured and kept off** (`TAZUNA_BATCH=1`: bundle independent tool calls, read whole
files, run targeted tests until the end; DeepSeek made 1.14 tool calls per response):

| task | turns | total tokens | cost | hidden tests |
|---|---|---|---|---|
| rclone | 39 vs 77 | 1.6M vs 4.5M | $0.010 vs $0.024 | 3/3 both |
| caddy-unix | 71 vs 60 | 3.7M vs 3.3M | $0.036 vs $0.020 | 7/7 both |
| telegraf | 100 vs 129 | 5.7M vs 9.9M | $0.051 vs $0.047 | 2/2 both; package suite failed with the prompt |
| gitea | stopped at 59 vs 99 | 5.0M vs 8.3M | $0.112 (stopped) vs $0.035 | - |

Turns -21% and tokens -38% on the three finished tasks, but cost rose: with fewer turns DeepSeek writes 2-4x more output,
and its output costs 200x a cache read. Worth retrying only with a model whose input is expensive relative to its output.

## 0.0.39 (2026-10-12)

**Own loop: no time limit by default, $1 per task.** A cheap model's extra hour costs cents, so the own loop now runs until
it is done or has spent $1 on the task (was 60 minutes and $0.50: on lazygit and prometheus, DeepSeek reached $0.28-0.49
after about 2 hours, still working). `--max-minutes N` brings a time limit back for whoever wants it fast (with
`--escalate`, the hand-over comes after N minutes); `TAZUNA_MAX_USD` still overrides the dollar cap. The turn backstop rises
to 2000 (200 had cut DeepSeek off after ~75 minutes). The provider's model list at startup is retried like model calls:
one run died when that request hung.

**Benchmark: cascade on the 7 October tasks** (DeepSeek V4.1 Flash max first, Opus 5.5 medium on failure; 2 runs; Opus
5.5 xhigh judge with / without reference):

| | fully solved | judge without ref | with ref | cost (14 runs) | hours (sum / longest run) | Opus hand-overs |
|---|---|---|---|---|---|---|
| tazuna on Opus 5.5 medium (0.0.34) | 9/14 | 6.79 | 6.93 | $38.90 | 16.8 / 8.6 | - |
| cascade 0.0.34 (60 min, reset by each follow-up) | 12/14 | 7.47 | 7.97 | $5.04 | 12.3 / 2.1 | 6 |
| cascade 0.0.38 (no time limit, $0.50) | 13/14 | 7.79 | 8.32 | $8.36 | 14.1 / 2.7 | 5 |
| cascade 0.0.39 ($1), lazygit and prometheus only | 3/4 | 5.50 / 8.00 | 6.25 / 8.25 | $0.85 (4 runs) | 4.1 / 2.0 | 0 |
| GPT-6 Luna max, own loop, no fallback (1 run) | 5/7 | 6.79 | 6.14 | $0.85 (7 runs) | 3.7 / 1.4 | - |

Without the time limit, quality and solved runs move within noise (+0.3 judge, +1 solved) and the sum of hours by +15%;
cost rose 65%, nearly all from one prometheus hand-over ($3.79). The $1 cap is untested so far: none of its four runs got
near $0.50. DeepSeek solved lazygit in 10-17 minutes in both runs here and needed 2.7 hours in both runs at 0.0.38, so a
single task's time swings far more than any setting does. One prometheus run claimed success with the visible tests green
and failed the hidden ones, a miss the cascade cannot catch: it hands over only on visible failures. Luna is quick (5 tasks
under 30 minutes) but judged ~1 point below the cascade, which has Opus behind it.

## 0.0.38 (2026-10-11)

**Own loop: the time and dollar budget count per task.** tazuna's follow-ups (test failures, review) used to start a fresh
hour and a fresh $0.50 each; one DeepSeek run passed the benchmark's 90-minute limit that way, and a cascade waited that
much longer before handing over to Opus. **Model calls retry for about 4 minutes** (was 40 s): a short network outage
ended a 38-minute run.

**Two own-loop ideas from arXiv 2609.20804, measured and dropped** (DeepSeek V4.1 Flash max, own loop, 7 October tasks):
- *Eliding old tool outputs* (stubs once outputs pass ~30k tokens). Prompts shrank to ~60k tokens per call from 100-118k,
  but calls were not faster (23-29 s vs 15-27 s: the provider's wait dominates, not prompt size), and with 99% cache hits
  it saves almost nothing. Eliding every old output made the model re-read one file 16 times; eliding only stale reads
  and old bash output fixed that, still without a speed gain.
- *A `plan` tool* (checklist the model writes and updates, plus one system-prompt line; without that line it was never
  called). 1 run each:

| task | own loop | own loop + plan |
|---|---|---|
| caddy-retry-match-expr | over 90 min (budget bug above) | 2/2 |
| caddy-unix-socket-close | 7/7 | stopped at 60 min |
| lazygit-mnemonic-prefix | stopped at 60 min | 3/3 |
| gitea-actions-cancelling | 2/2 | 2/2 |
| rclone-archive-symlinks | 3/3 | 3/3 |
| telegraf-snmp-reconnect | 2/2 | 1/2 |
| prometheus-exemplar-compaction | stopped at 60 min | stopped at 60 min |

4 of 7 fully solved either way, cost $0.02-0.09 per run either way: no effect, so the code is gone. Most useful side
result: DeepSeek alone runs out of its hour on 2-3 of these 7 tasks per run, which is the cascade's hand-over to Opus doing
its job.

## 0.0.37 (2026-10-11)

**`--advisor MODEL` (opt-in until benchmarked):** sets Claude Code's `advisorModel`, which gives the main model an
`advisor` tool to consult MODEL when it is stuck (checked: with Sonnet 5.5 as main model and `opus` as advisor the tool
appears). Idea from a thread suggesting Opus as advisor with cheaper models doing the work.

**Benchmark: popular plugins and the advisor** (6 Go tasks, 1 run each, Opus 5.5 xhigh judge, each run alone):

| | judge without ref | with ref | cost (6 tasks) |
|---|---|---|---|
| stock Claude Code (Opus 5.5 medium, 2 runs, earlier) | 7.58 / 7.58 | 6.83 / 7.08 | $5.46 avg |
| + ECC | 7.67 | 7.08 | $5.56 |
| + superpowers | 7.50 | 6.83 | $5.18 |
| + caveman | 7.75 | 7.17 | $6.35 |
| + graphify alone | 7.58 | 6.92 | $5.24 |
| + GStack (skills; browser binary not built) | 7.08 | 6.75 | $5.32 |
| + all five together | 7.42 | 7.17 | $5.36 |
| tazuna default (Opus 5.5 medium + Haiku explorer, earlier) | 7.42 / 7.50 | 7.17 / 7.08 | $3.97 avg |
| tazuna, Sonnet 5.5 medium + Haiku explorer | 6.33 | 6.17 | **$1.35** |
| **tazuna, Sonnet 5.5 + `--advisor claude-opus-5-5`** | **7.33** | 6.75 | **$2.17** |

No plugin, alone or all together, moves quality past noise or lowers cost (−5% to +16% vs stock). The advisor lifts Sonnet
by +1.0 judge to about Opus's level (−0.1 vs tazuna's Opus default) at −45% cost: about `--boss haiku`'s quality and cost
(7.33, $2.70). One run each; a second run decides.

**Second run** (Go tasks again; company tickets 5 × 2 runs, judged in one pool with stock and tazuna on Opus):

| | Go judge without ref | with ref | Go cost (6 tasks) | tickets judge | ticket cost per run |
|---|---|---|---|---|---|
| stock Claude Code, Opus 5.5 medium | 7.58 | 6.96 | $5.46 | 6.15 | $2.67 |
| tazuna default, Opus 5.5 medium | 7.46 | 7.13 | $3.97 | 5.70 | $2.18 |
| tazuna `--boss haiku` | 7.33 | | $2.70 | 5.79 (7 runs) | $1.56 |
| tazuna Sonnet 5.5 + Opus advisor (2 runs) | 7.33 / 6.83 | 6.75 / 6.33 | $2.17 / $2.29 | 5.10 | $0.61 |

On Go the advisor holds up (7.08 mean without reference, −0.4 vs the Opus default, within noise) at −44% cost. On the
company tickets it falls 0.6 below the Opus default and 1.05 below stock, at −72% cost; no new type errors or unit failures,
PR-test counts identical in both runs. It stays opt-in: cheap, but the tickets show a drop larger than noise relative to
stock. `--boss haiku` keeps Opus-level quality on both sets.

## 0.0.36 (2026-10-11)

**`--preset NAME`: a model and effort per role, bundled.** Built in: `default` (Opus 5.5 medium + Haiku explorer), `boss`
(`--boss haiku`), `max` (Opus 5.5 at max effort, opt-in: terraform 3/3 at about 5× the cost of medium), `cascade`
(DeepSeek V4.1 Flash max on CheaperInference with `--data any`, Opus 5.5 medium on failure). `~/.config/tazuna/presets`
adds or overrides presets (`name: --flag value ...`); flags on the command line win over the preset's.

## 0.0.35 (2026-10-11)

**`--data trusted|any` (default `trusted`).** With `trusted`, `--provider` only accepts hosts listed in
`~/.config/tazuna/trusted-providers` (one per line); Anthropic through the claude CLI is always allowed. Providers that may
store or use the code (for example DeepSeek routes) need `--data any` or an entry in the list. A strict zero-retention mode
was considered and left out: none of CheaperInference's 97 models offers a ZDR route today, and the Claude subscription
follows the account's own retention terms.

## 0.0.34 (2026-10-10)

**Own loop: one hour per run.** A run still going after 60 minutes ends with an error `result`; with `--escalate` the
task then moves to the stronger model on claude. DeepSeek on the prometheus hard tasks ran into the benchmark's 3-hour
limit at 15-24 s of provider wait per call; the cascade could not take over.

Second cascade run (0.0.34): the same 8 tasks all pass every hidden test again, none breaks a passing test, $0.11 in total,
no escalation. Judge (Opus 5.5 xhigh, each run alone): Go 10 / 10 / 10 / 9 / 10 / 9, **mean 9.67** (run 1: 9.42); hard
caddy-tls 10, hugo-eq 9. Prometheus hard tasks: the hour ran out (replay-mmap) or the tests failed (wbl-checkpoint), and
both moved to Opus as designed.

**The judge anchors on the reference fix.** Same runs judged again without the merged PR's code (`JUDGE_NOREF=1`, task,
diff and test facts only). Go task means, with → without reference:

| | with | without |
|---|---|---|
| stock Claude Code r0 / r1 | 6.83 / 7.08 | 7.58 / 7.58 |
| tazuna default r0 / r1 | 7.17 / 7.08 | 7.42 / 7.50 |
| `--boss haiku` r0 / r1 | 7.08 / 6.92 | 7.33 / 7.33 |
| DeepSeek, own loop, no effort r0 / r1 | 8.33 / 8.20 | 7.67 / 7.70 |
| **cascade (DeepSeek max) r1 / r2** | **9.42 / 9.67** | **8.17 / 8.17** |

DeepSeek's solutions resemble the merged fixes (reference: up, no reference: −0.5 to −1.5); the Opus setups' solutions
differ in design (no reference: +0.3 to +0.8). The cascade's lead on the Go tasks shrinks from ~2.4 to ~0.7. Hard tasks
(caddy-tls, hugo-eq; merged after DeepSeek's release), no reference: cascade 9.0 / 7.5, tazuna Opus 7.25 / 7.0. Also: Opus
5.5 medium on the own loop (one agent, four tools, like DeepSeek) got terraform 1/3, like every Opus setup on claude: the
loop is not what makes the difference.
Effort is: tazuna default with Opus 5.5 at **max** solved terraform 3/3 (judge 9 with and without reference; 79 turns,
50 min, $4.71), where Opus at medium gets 1/3 in every harness (judge 4-5). DeepSeek at max: 3/3 for $0.01. Opus max stays
an opt-in profile (about 5× the cost of medium on this task).

**Clean benchmark: 7 tasks merged 1-10 October 2026** (after DeepSeek's release; caddy ×2, gitea, lazygit, prometheus,
rclone, telegraf), 2 runs each, judge Opus 5.5 xhigh with and without the reference fix:

| | judge without ref r0 / r1 | judge with ref r0 / r1 | cost r0 / r1 (7 tasks) |
|---|---|---|---|
| **cascade** (DeepSeek V4.1 Flash max, Opus 5.5 medium on failure) | **6.86 / 8.07** | 7.29 / 8.64 | **$2.25 / $2.79** |
| tazuna default (Opus 5.5 medium + Haiku explorer) | 7.21 / 6.36 | 7.21 / 6.64 | $20.31 / $18.59 |

On average the cascade scores +0.7 (no reference) at about 1/8 of the cost; without the prometheus task (Opus there:
$10-12.7 per run, 5-8.6 h, part of it while the Mac slept) the default costs $7.6 / $8.6 and the cascade $0.82 / $0.91.
The cascade escalated on rclone, telegraf, gitea (once) and prometheus (twice). Opus failed caddy-unix-socket-close in both
runs (0/7 hidden tests, a passing test broken; judge 4) where DeepSeek solved it alone (7/7, judge 9-10). Prometheus split
both ways: cascade 2.5 / 8, default 8 / 3. Telegraf breaks a passing test in every run of both setups.

Benchmark fixes found on the way: the diff was taken against HEAD, so an agent that commits left an empty diff (Opus on
lazygit, two planner runs, one tester run were judged as empty); it is now taken against the base commit. The usage gate
skipped jobs on a stale meter reading after a guard restart; a stale reading now waits.

## 0.0.33 (2026-10-10)

**Cascade: `--escalate MODEL[:EFFORT]` with `--provider`.** The cheap model works on tazuna's own loop first; when its
tests still fail, or it stops with an error or changes nothing, the task moves to MODEL on the claude CLI in a fresh session
with the task, a note that a cheaper model's changes are in the working tree, and the test failures. Smoke: Gemma 3 4B
changed nothing, Haiku 5.5 took over, fixed and verified.

Benchmark (DeepSeek V4.1 Flash max first, Opus 5.5 medium on failure; 1 run): all 8 tasks pass every hidden test, none
breaks a passing test, $0.17 in total; no task needed the escalation (DeepSeek's own tests passed each time). Go: k6 5/5,
prometheus 1/1, terraform **3/3** (every Opus run 1/3), caddy 5/5, hugo-section 2/2, hugo-template-return 8/8. Hard
(merged after DeepSeek's release): caddy-tls 1/1 (every Opus setup 0/1), hugo-eq 4/4. Prometheus hard tasks left out
(DeepSeek runs out of time there; the cascade has no time budget yet).
Judge (Opus 5.5 xhigh, each run alone): Go 10 / 10 / 9 / 10 / 9 / 8.5, **mean 9.42** (Opus default 7.12, stock 6.96,
DeepSeek without effort 8.33 / 8.20); hard caddy-tls 10, hugo-eq 9.

Also (0.0.32 follow-up, T-698 and T-870, all setups judged in one pool): `--boss haiku` 6.5 / 6.0 vs the default
6.75 / 5.75 and stock 7.0 / 7.0, at $2.26 / $1.75 vs the default's $2.26 / $2.29 (two runs each; boss mode's cost varies
run to run, the earlier −45% was partly one lucky run). `--boss sonnet`: 7 / 6 at $3.54 / $1.98, no gain: dropped.

## 0.0.32 (2026-10-10)

**`--boss MODEL` (opt-in until benchmarked): the main model only directs.** Explorer, implementer and tester subagents on
MODEL do all reading, editing and test runs; a PreToolUse hook (`tazuna boss-hook`) denies the main model every tool but
delegation (subagent calls carry an `agent_id`, the main model's do not; `--tools`/`--disallowedTools` would block the
subagents too). Implies the repo profile. Why: in the default, Opus still did ~27% of the reading, all test runs and every
edit itself (T-872: Opus 19 reads, 11 runs; Haiku explorer 52 reads). Smoke (Python fixture, Opus medium + Haiku):
Opus 2 delegations, Haiku 3 Bash, 1 Read, 2 Edit; verified, $0.13.

**Benchmark (2026-10-09/10, Opus 5.5 medium everywhere, judge Opus 5.5 xhigh, 2 passes).**

Go tasks, 2 runs each, every run judged alone:

| | judge r0 / r1 | cost r0 / r1 (6 tasks) |
|---|---|---|
| stock Claude Code | 6.83 / 7.08 | $5.50 / $5.42 |
| tazuna default (Haiku explorer) | 7.17 / 7.08 | $4.26 / $3.68 |
| **tazuna `--boss haiku`** | **7.08 / 6.92** | **$2.36 / $3.04** |
| Opus plan → Haiku executes → Opus checks | 5.92 | $6.53 |
| DeepSeek V4.1 Flash, own loop (CheaperInference) | 8.33 / 8.20 | $0.53 / $0.40 |

Company tickets, one judge pool per ticket (all setups side by side):

| | judge | cost per run | runs |
|---|---|---|---|
| stock Claude Code | 5.75 | $2.67 | 10 |
| tazuna default | 5.50 | $2.18 | 10 |
| tazuna without the explorer | 6.00 | $5.34 | 4 (1 hit 90 min) |
| **tazuna `--boss haiku`** | **5.20** | **$1.19** | 5 (5 more hit 90 min under load) |

Boss mode: same quality on the Go tasks at −32% vs the default and −51% vs stock; on the company tickets −45% vs the
default and −55% vs stock for −0.30 / −0.55 judge (one run per ticket; within noise but lower on 3 of 5). Opus needs 4-17
turns instead of 12-40. The five first-batch ticket runs hit the 90-minute limit while 11 runs and their test suites shared
the machine; the second batch, alone, took 19-26 min. Stays opt-in until a second ticket run.

Also measured: without the explorer the tickets score +0.5 at 2.4× the cost (the explorer stays); Opus plan → cheap
executor costs more than Opus alone (planning at high effort alone cost $0.47-1.21) and a wrong plan steers the executor
wrong (caddy-tls: DeepSeek alone 1/1, DeepSeek following Opus's plan 0/1); hard tasks (merged after DeepSeek's release):
DeepSeek solved caddy-tls (judge 10, $0.017) where every Opus setup failed, but timed out on the prometheus tasks
(CheaperInference adds 15-24 s per call; the agents rerun a 10-minute suite).


## 0.0.31 (2026-10-09)

**Own loop: a model call that hangs is retried.** Two of 18 benchmark runs hung on a call that never answered (the engine
waited 600 s, then gave up; the benchmark's 90-minute limit ended the run). Calls now time out after 300 s, and timeouts and
dropped connections get the same three retries as rate limits and server errors (2, 8, 30 s apart).

## 0.0.30 (2026-10-09)

**Six Go tasks, every run judged alone (Opus 5.5 xhigh, 2 passes).** Opus 5.5 medium is tazuna's default on claude; the
others run the own loop on CheaperInference. A run that hit the benchmark's 90-minute limit counts 0.

| Task | Opus r0 | Opus r1 | DeepSeek V4.1 Flash r0 | DeepSeek r1 | DeepSeek max | GPT-6 Luna max (Responses) |
|---|---|---|---|---|---|---|
| caddy-quoted-braces | 9 | 8.5 | 10 | 9 | 7 | 9 |
| hugo-section-slug | 9 | 8 | 9 | 9 | timeout | 7 |
| hugo-template-return | 4.5 | 5 | 9 | 9 | 9.5 | 3 |
| k6-run-once | 7 | 7 | 7.5 | timeout | 10 | 7 |
| prometheus-duration-parens | 9 | 9 | 9.5 | 9 | 9.5 | 3.5 |
| terraform-import-foreach | 4.5 | 5 | 5 | 5 | 4 | 5 |
| **Judge (finished runs)** | **7.17** | **7.08** | **8.33** | **8.20** | **8.00** | **5.75** |
| Hidden tests | 87% | 87% | 94% | 93% | 87% | 66% |
| Cost (6 tasks) | $4.26 | $3.68 | $0.53 | $0.40 (5) | $0.39 (5) | $0.37 |

Opus is consistent across its two runs. DeepSeek scores at or above Opus on every finished task at ~1/10 the cost; most of
the gap is hugo-template-return, which no harness in this pool has fully solved before (cc, OMP, Hermes, pi: at most 88%
of hidden tests) and DeepSeek solved in all three runs. Possible causes beyond the model: 4-8× the turns, the own loop,
training-data overlap on public repos (unchecked). Max effort shows no clear gain over the default. Luna stays behind and
breaks passing tests on two tasks. Two of 18 DeepSeek runs hung on a model call that never answered (the engine waits
600 s and does not retry a timeout): fix before the next benchmark.

**OpenAI models go through the Responses API.** Through Chat Completions with tools, GPT-6 Luna does not reason at all
(0 reasoning tokens at `xhigh` and `max`, with or without `max_tokens`); through Responses it does (54-98 on the same
prompt) and keeps `max` (Chat Completions on CheaperInference turns it into `xhigh`). Stateless (`store: false`): reasoning
comes back encrypted and goes out again with the history. Chosen by the model's owner in `/v1/models`. Every 0.0.28 and
0.0.29 Luna result is void. Smoke: GPT-6 Luna max fixed the Python fixture in 7 turns, $0.0005.

## 0.0.29 (2026-10-09)

**The own loop sends `--effort` as `reasoning_effort`.** 0.0.28 sent none, so every own-loop run used the provider's
default. On a hard prompt DeepSeek V4.1 Flash reasoned 152 tokens without it, 130 at `low` and 2,439 at `max`: the 0.0.28
DeepSeek results are near its lowest effort. GPT-6 Luna barely changes (109 / 53 / 93).

## 0.0.28 (2026-10-09)

**Own agent loop, first slice (`--provider URL [--key-env VAR]`).** tazuna runs its own loop on an OpenAI-compatible API
instead of `claude`: `tazuna engine` speaks claude's stream-json, so the run log, verification and the reviewer work
unchanged. Chat Completions without streaming, the four lean tools in-process, prices from the provider's `/v1/models`,
a $0.50 cap per run (and 200 turns as a backstop). The key is removed from the environment before any tool runs. Design and scope:
docs/OWN_LOOP.md.

| Metric | 0.0.27 | 0.0.28 |
|---|---|---|
| Binary | 2.77 MB | 3.80 MB (ureq with the system's TLS; rustls would be 5.17 MB) |

Smoke (DeepSeek V4.1 Flash on CheaperInference, two-bug Python fixture): fixed and verified in 6 turns, $0.0007, 75% of
input tokens from cache.
Go task smoke (hugo-section-slug, 1 run): hidden tests 2/2, $0.043, 57 turns, 28 min. tazuna on Opus 5.5 medium (0.0.15):
2/2, $0.52-0.60, 16-22 turns. Not judged yet. CheaperInference adds 15-24 s before the first byte of every call (a 7-token
prompt with a 2-token answer took 18 s), so its times say nothing about the model.

Six Go tasks × 1 run, each run judged alone (Opus 5.5 xhigh, 2 passes, same day):

| Task | Opus 5.5 medium (claude, 0.0.28 default): hidden, cost, turns, judge | DeepSeek V4.1 Flash (own loop): hidden, cost, turns, judge |
|---|---|---|
| caddy-quoted-braces | 5/5, $0.43, 14, 9.0 | 5/5, $0.10, 108, 10.0 |
| hugo-section-slug | 2/2, $0.53, 13, 9.0 | 2/2, $0.04, 57, 9.0 |
| hugo-template-return | 7/8, $1.36, 40, 4.5 | 8/8, $0.08, 60, 9.0 |
| k6-run-once | 5/5, $0.79, 23, 7.0 | 5/5, $0.12, 116, 7.5 |
| prometheus-duration-parens | 1/1, $0.71, 19, 9.0 | 1/1, $0.08, 105, 9.5 |
| terraform-import-foreach | 1/3, $0.44, 28, 4.5 | 2/3, $0.10, 124, 5.0 |
| **Total** | 87% hidden, **$4.26**, judge **7.17**, 64 min | 94% hidden, **$0.53** (−88%), judge **8.33**, 287 min |

One run per side, so within noise per task, but DeepSeek is equal or higher on all six. It takes 4-5× the turns; the time
is mostly CheaperInference's 15-24 s wait per call. The comparison mixes model and loop (claude CLI with the Haiku explorer
vs the own loop with four tools).

Also: the own loop refuses the ask, edits and plan modes for now (it never asks before a tool runs; found by a security
review); cost is the provider's billed `usage.cost` when reported.

## 0.0.27 (2026-10-09)

**`--review-model` reviews once per task, against the real task.** A run that claude starts on its own after a background
command (the Haiku explorer, so nearly every run) counted as a new run: the reviewer ran again for each wake-up, with the
placeholder "(claude continued on its own…)" as its task instead of the user's message. The reviewer now gets the user's
last message and runs once per message. First Fable 5.1 xhigh reviewer gauge (0.0.26, with this bug) is void.

Fable 5.1 xhigh reviewer gauge (T-872, 1 run, same judge pool as the default's 2 runs): one review per run confirmed in
the run log. Judge 5.00 vs 5.00, cost $3.56 vs $1.04 (3.4×; the review alone $2.15, 209 s), PR tests 58/86 both. The review
made Opus revert its backend change, which the judge called the root cause. Full run skipped; `--review-model` stays opt-in.

## 0.0.26 (2026-10-08)

**Headless runs no longer end while claude is about to wake up.** One run ended after 8 turns with no change ("Still
waiting on the explorer…"): its last background explorer finished during a turn, the 5-second settle counted from that
moment and had passed when the turn's result came, but claude started another turn 70 ms later. The settle now restarts at
each result while a finished background task is pending.

**`--tester <model>`** (opt-in): a second subagent runs tests, type checks, builds and linters and reports only the
failures, so their output stays out of the main model's context. All 5 company tickets, 2 runs each, all 10 at once, Haiku
explorer and Haiku tester against 0.0.24's Haiku explorer alone, one judge pool per ticket:

| Ticket | Explorer: cost, judge | Explorer + tester: cost, judge |
|---|---|---|
| T-921 | $1.24, 6.75 | $1.09, 6.25 |
| T-870 | $1.80, 6.50 | $1.61, 6.75 |
| T-946 | $1.87, 4.00 | $1.41, 3.00 |
| T-698 | $2.09, 7.50 | $1.86, 6.75 |
| T-872 | $1.04, 5.00 | $0.97, 5.00 |
| **Mean per ticket** | **$1.61, 5.95** | **$1.39 (−14%), 5.55 (−0.40)** |

The run that ended early (T-946, judge 1.0) is left out. Cheaper on every ticket, but the saving sits at the noise line
and the judge drop is larger than the explorer's (lower on 3 of 5 tickets): inconclusive (judge up on T-870, equal on T-872).
Stays opt-in until a retest with a second judge model. Usage: 10 runs + judge ≈ 19% of the 5-hour window.

## 0.0.25 (2026-10-08)

**Haiku explorer on by default** (repo profile; `--no-explorer` turns it off, `--explorer <model>` picks another model). The
user's measure is price to performance, not quality alone: 0.0.24's −28% cost for a judge −0.25 (within noise) is a better
ratio, and a strong reviewer can buy quality back where it matters. The default's numbers are now 0.0.24's Haiku column
(mean per ticket $1.61, 26 turns, judge 5.70).

## 0.0.24 (2026-10-08)

**Headless runs answer permission questions themselves.** A benchmark run hung for 25 minutes: Opus called
`AskUserQuestion`, and with nobody to answer, tazuna waited forever. With `--run`, every `can_use_tool` request is now
denied at once with "No user is present in this run … decide with your best judgment and continue." Live mode is unchanged.

**Haiku 5.5 explorer** (`--explorer haiku`, opt-in): all 5 company tickets, Opus 5.5 medium, 5-minute cache, one judge pool
per ticket. Default runs: 0.0.21 on T-921/870, 0.0.23 on the other three (the 0.0.12 runs there predate the 5-minute
cache). 2 runs per arm and ticket; one Haiku run on T-946 hung on the bug above and is excluded.

| Ticket | Default: cost, turns, judge | Haiku explorer: cost, turns, judge |
|---|---|---|
| T-921 | $1.38, 29, 5.75 | $1.24, 21, 6.50 |
| T-870 | $2.20, 42, 6.75 | $1.80, 33, 6.25 |
| T-946 | $3.54, 78, 4.25 | $1.87, 30, 3.50 |
| T-698 | $2.75, 47, 7.25 | $2.09, 31, 7.50 |
| T-872 | $1.33, 28, 5.75 | $1.04, 17, 4.75 |
| **Mean per ticket** | **$2.24, 45, 5.95** | **$1.61 (−28%), 26 (−41%), 5.70** |

Cost down well past noise on every ticket; judge −0.25, within noise, though lower on 3 of 5 tickets. No run added type
errors or unit failures, and each pair passes the same PR tests (one test fewer in one T-872 Haiku run). Haiku answers
cost a fraction of Opus reading the same files, unlike the Sonnet explorer (+12%). Made the default in 0.0.25.
Usage for this batch: 12 runs + judge ≈ 28% of the 5-hour window.

## 0.0.23 (2026-10-08)

**`--explorer` rule made firm.** With the first wording Opus called the explorer once in 4 runs and kept exploring with
`cat`/`sed`/`grep`. Now: no exploring yourself, every code question goes to the explorer, read a file only right before
editing it. Opus then delegated (its own shell commands dropped to 0-31 per segment; the explorers run in the background,
so each return shows as a separate run in the run log).

T-921 + T-870, 2 runs each, Opus 5.5 medium, Sonnet 5.5 explorer, 5-minute cache, one pool per ticket:

| Arm | 921 | 870 | Judge avg | Cost (4 runs) | Turns |
|---|---|---|---|---|---|
| default (0.0.21) | 6.0, 6.0 | 7.0, 7.0 | 6.50 | $7.15 | 24-50 |
| explorer, first wording (0.0.22) | 5.5, 6.5 | 7.0, 6.0 | 6.25 | $7.66 (+7%) | 29-45 |
| **explorer, firm rule (0.0.23)** | 6.0, 7.0 | 6.0, 6.0 | **6.25** | **$8.03 (+12%)** | **19-31** |

Fewer turns on the main model, but more money: the explorer reads the same code on Sonnet (only ~40% cheaper per token
than Opus) and its answers come back into Opus's context. Quality within noise. Stays opt-in; a Haiku 5.5 explorer is the
untested cheaper variant.

## 0.0.22 (2026-10-08)

**`--explorer <model>`** (opt-in until benchmarked, repo profile): a custom subagent (`claude --agents`) on a cheaper model
reads and searches the code and answers in short (paths, line ranges, the lines that matter); one appended rule tells the
main model to ask it and to read a whole file itself only right before editing. Reading is most of a run's cost and the
repo map did not reduce it; this moves the reading off the expensive model and out of its context.

## 0.0.21 (2026-10-08)

**`--repo-map`** (opt-in until benchmarked): the session's first message starts with a map of the repo, the folders with
file counts and, for the source files whose path or definitions match the task's words, the names they define (top-level
definitions by plain line matching; tests ranked below the code they test; capped at 12,000 chars). `tazuna map <task-file>`
prints it. On the company tickets it lists the files the real fixes changed (T-921: 1st and 7th of 25), in 0.7 s.

A/B on T-921 + T-870 (2 runs each, Opus 5.5 medium, 5-minute cache in both arms, judged with the afternoon's runs):

| Arm | 921 | 870 | Judge avg | Cost (4 runs) | Turns | Code read (median) | Searches (median) |
|---|---|---|---|---|---|---|---|
| default | 6.0, 6.0 | 6.5, 7.0 | 6.38 | $7.15 | 24-50 | 150k chars | 23 |
| `--repo-map` | 6.5, 6.0 | 7.0, 6.0 | 6.38 | $7.38 (+3%) | 23-59 | 153k chars | 19 |

No gain: the agent searched a little less but read as much, because it reads the files it changes in full; knowing where
to look does not shrink what it reads. Stays opt-in (`tazuna map` is still handy for a look at a task's files).

## 0.0.20 (2026-10-08)

**Prompt cache lifetime by mode.** claude writes its prompt cache with a 1-hour lifetime, billed at 2× input; a 5-minute
cache is billed at 1.25×. Cache writes are ~30% of a run's cost, and within a run turns come seconds apart, so headless
runs (`--run`) now use 5 minutes; live sessions keep 1 hour, where a pause over 5 minutes would re-write the whole context.
`--cache-ttl 5m|1h` overrides; a `CLAUDE_CODE_PROMPT_CACHE_TTL` the user set always wins.

A/B on T-921 + T-870 (2 runs each, Opus 5.5 medium, repo profile, same hour, side pool judged together):

| Arm | 921 | 870 | Judge avg | Cost (4 runs) | Turns |
|---|---|---|---|---|---|
| default (1-hour cache) | 6.5, 7.0 | 6.5, 6.5 | 6.62 | $8.16 | 30-46 |
| **5-minute cache** | 7.0, 7.0 | 6.5, 6.5 | **6.75** | **$7.35 (−10%)** | 32-44 |
| Bash output capped at 8,000 chars (`BASH_MAX_OUTPUT_LENGTH`) | 8.0, 6.5 | 6.0, 7.0 | 6.88 | $10.59 (+30%) | 40-61 |
| stock Claude Code (reference, earlier) | 6.0, 7.0 | 6.5, 6.0 | 6.38 | | |

Every 5-minute run was cheaper than every default run, as predicted from the cost breakdown (−11%). Capping Bash output
backfired: the agent ran more commands to see what was cut (54-61 turns on T-870 vs 42-46); ruled out. Benchmarks of
tazuna from this version on run with the 5-minute cache.

## 0.0.19 (2026-10-08)

Daily-driver features, part 2 (headless runs unchanged).

- **Slash commands** reach claude, which runs them in stream mode: built-ins (`/compact`, `/cost`, `/clear`, `/model`,
  `/context`, `/init`) and the repo's own commands and skills. tazuna shows output that has no model turn (`/cost`),
  marks `/clear` and `/compact` in the transcript, and completes commands with `tab` from the list claude reports.
- **`@` file completion** from the repo's tracked files (`tab` cycles).
- **Claude's to-do list** (TodoWrite) shows as a checklist (☐ ◐ ☑).
- **Images:** a message the user types that names an image file (`@shot.png`, a dragged-in path) sends it as an image;
  `ctrl-v` saves the clipboard's image to a private temp folder and names it in the message. Only typed messages attach:
  after a security review, text tazuna sends on its own (test failures, reviewer findings, `!cmd` output, `--run`
  prompts) stays text, because claude's or a command's output could name any file and bypass the permission mode.
- **`!cmd`** runs a command in the repo, shows the output and hands it to claude.

## 0.0.18 (2026-10-08)

Daily-driver features (no benchmark change: headless runs keep the "auto" mode and behave as before).

- **Permission modes** (`--mode`, `shift-tab` cycles live): **auto** (never asks, the default), **ask** (before edits and
  commands), **edits** (edits go ahead, commands ask), **plan** (read-only; the plan appears in the transcript and
  approving it switches to edits). claude routes its questions to tazuna (`--permission-prompt-tool stdio`); the
  composer shows "allow Write: b.txt  (always = this tool)   y yes · a always · n no". A stop answers open questions with no.
  Hardened after a security review of the first version: the question owns the keyboard and ignores keys for 600 ms after
  it appears, so typing cannot approve by accident, and Enter no longer means yes; the whole action is shown (every line
  of a command, control characters made visible, cuts marked) so a first line cannot hide the rest; "always" covers one
  exact command for shells and the tool otherwise, and the question says which; questions from a process that died are
  dropped instead of being answered later. A second review pass: the question on screen is now drawn from the same queue
  the answer applies to (a stop or a dead process can no longer leave a stale question showing), bidirectional overrides
  and zero-width characters are made visible too (in the plan text as well), and ctrl-c/ctrl-d still stop or quit while a
  question is open (the stop answers it with no).
- **Input editing:** cursor movement, `ctrl-a/e/u/k/w`, `alt-backspace`, and message history on `↑↓`, kept across
  sessions. `esc` stops a run when nothing is typed. Expand moved from `ctrl-e` to `ctrl-o` (Claude Code's detail key).
- **Resume:** `tazuna -c` continues this repo's latest session, `--resume <id>` a given one, with the earlier transcript
  on screen.
- **Subagents:** their messages stay under the call that started them ("12 steps · Read src/a.ts") instead of mixing into
  the main transcript.

## 0.0.17 (2026-10-08)

**repo-lean reads before it relies on a name.** Recorded runs showed why repo-lean scored lowest: with Claude Code's own
tools and the short prompt it read ~25% less code than Claude Code's own prompt (150k vs ~197k chars, median over 10
company-ticket runs) and ran the type check less (2 vs 3); on T-921 it read 102k vs 118-167k and the judge flagged a
guessed database column. Two lines now go into repo-lean's prompt (~60 tokens): read the code you change, its callers and
the definition of every name you rely on; run the type check and the relevant tests before finishing.

T-921 + T-870, 2 runs each, side pool of 12 per ticket judged together, Opus 5.5 medium:

| Arm | 921 | 870 | Judge avg | Cost (2 tickets, medians) |
|---|---|---|---|---|
| tazuna repo profile + diagnostics (0.0.12, the default since 0.0.13) | 7.0, 7.0 | 6.5, 8.0 | **7.12** | $4.53 |
| tazuna repo profile, no diagnostics (0.0.12) | 6.5, 7.0 | 7.5, 7.0 | 7.00 | $5.42 |
| stock Claude Code | 6.0, 7.0 | 7.5, 6.0 | 6.62 | $4.63 |
| **tazuna repo-lean 0.0.17** | 6.5, 5.5 | 7.0, 7.0 | **6.50** | $4.62 |
| tazuna lean | 5.5, 6.0 | 6.5, 7.0 | 6.25 | $3.82 |
| tazuna repo-lean 0.0.11 | 6.0, 6.0 | 6.0, 5.5 | 5.88 | $3.55 |

The two lines lifted repo-lean by 0.62 to stock level, by reading more, and its cost rose to stock's. It no longer has an
edge: the default (repo profile with diagnostics) scored higher at about the same cost. repo-lean stays opt-in.

## 0.0.16 (2026-10-08)

**Background commands.** When claude starts a command in the background and ends its turn, it wakes up again once the
command finishes. tazuna now tracks claude's running commands: the session is not idle (and `--run` does not exit) until
they are done and claude has had 5 s to start the turn it wakes up for. That turn is logged as a run of its own (prompt
"(claude continued on its own …)") with its cost, and `--run` output sums every run of the session (`tazuna.runs`).
Before, `--run` exited at the first result, cutting claude off where `claude -p` would have continued; none of the 25
tazuna runs in the cross-harness table used a background command, so those numbers stand.

**UI.** Multi-line input (the composer grows to 6 rows; `ctrl-j` everywhere, shift-enter where the terminal reports it);
`ctrl-s` hands the mouse to the terminal to select text; cache misses next to the Cockpit's cache gauge; Claude Code's own
Edit/Write show as a diff like the lean tools (they showed raw JSON); the session panel shows the real profile.

**Tier 0** now also measures startup to first frame (6.4 ms), UI CPU and memory while animating (1.6%, 7.1 MB) and the
tool server's memory (2.1 MB); stock Claude Code's UI: 190 MB, 2.2% idle, 0.45 s to first output.

## 0.0.15 (2026-10-08)

**`--review-model M [--review-effort E]`: an independent reviewer** (opt-in until benchmarked). When claude first says it is
done and the run changed files, a separate `claude -p` on model M reads the task and the diff (new files in full) in a fresh
context, with read-only tools, and answers `ok` or a list of concrete problems. Problems go back to the implementer once;
then verification runs. The reviewer's cost is added to the run (`total_cost_usd` in `--run` output is now tazuna's own
total for the run, every process included). Meant for a cheap implementer with a strong reviewer, e.g. Haiku 5.5 implements
and Opus 5.5 reviews. Smoke test (Haiku 5.5 low + Opus 5.5 low, a two-function fix): review in 2-5 s for $0.006-0.027.

Gauge on one company ticket and one Go task (2 runs each, all arms the same hour, judged in side pools):

| Arm | T-921 judge | T-921 cost | hugo-section-slug judge | hugo cost | Turns |
|---|---|---|---|---|---|
| Opus 5.5 medium (default) | 5.75-6.75 (earlier same-day runs) | $1.4-2.6 | **8.00** | $0.56 | 16-45 |
| Haiku 5.5 high + Opus 5.5 medium reviewer | 5.00 | $1.06 | 6.75 | $0.71 | 60-71 |
| Haiku 5.5 high alone | 4.50 | $0.45 | 7.00 | $0.26 | 44-67 |

The reviewer flagged a problem in 1 of 4 runs and passed implementations the judge called "diverges most from the spec";
each review cost $0.25-0.48 (Opus reading code), more than a Haiku run. Haiku 5.5 needs 2-3× the turns of Opus and
~25 min on the company ticket. Verdict: Haiku + Opus review is not competitive with Opus medium alone (lower score on both
tasks; on hugo also more expensive). `--review-model` stays opt-in. Usage: 10 runs and both judges, 37% → 46% of the 5-hour
window.

## 0.0.14 (2026-10-08)

**`--self-review`** (opt-in until benchmarked): three sentences of finish rules in the system prompt (finish only when every
requirement is met and checked; do not stop to ask; read a name before relying on it), and one review turn when claude first
says it is done and the run changed files: read the whole diff, map every acceptance criterion to code, revert what the task
did not ask for, check unread names, re-run tests. The review comes before verification, so its fixes are tested too.

A/B on T-921 and T-870 (the two company tickets whose cause the ticket names), repo profile with diagnostics, Opus 5.5
medium, 2 runs per arm per ticket, both arms the same morning, each ticket's whole pool re-judged:

| Arm | 921 | 870 | Judge avg | Median cost (sum of 2 tickets) | Turns (median) |
|---|---|---|---|---|---|
| tazuna 0.0.14 `--self-review` | 7.5, 7.0 | 7.0, 6.5 | **7.00** | $5.36 (**+31%**) | 45 |
| tazuna 0.0.14 without | 6.0, 6.0 | 7.5, 7.0 | 6.62 | $4.10 | 38 |

+0.38 judge (within the 0.75 noise threshold) for +31% cost. On T-921 the review lifted correctness (4.5 vs 3.5-4: the
judge called both reviewed runs "close to the reference"); on T-870 it scored 0.5 lower, one run extending into frontend
code the ticket scoped out. Earlier arms in the same re-judged pools moved by up to 0.5. Decision: stays opt-in. The 8 runs
and judging used 25 points of the 5-hour window.

## 0.0.13 (2026-10-08)

**Diagnostics after each edit are on by default** (`--no-diagnostics` turns them off), after this A/B on the five company
tickets (acme/app, Opus 5.5 medium, repo profile, 2 runs per arm per ticket, both arms the same evening, every
ticket's runs judged as one pool):

| Arm | 872 | 921 | 946 | 870 | 698 | Judge avg | Total cost (median per ticket) | New type errors |
|---|---|---|---|---|---|---|---|---|
| **tazuna 0.0.12 `--diagnostics`** | 5.00 | 6.25 | 3.50 | 7.00 | 7.00 | **5.75** | **$12.66 (−11%)** | 0 / 10 |
| tazuna 0.0.12 without | 5.00 | 6.25 | 3.50 | 7.00 | 7.00 | 5.75 | $14.18 | 0 / 10 |
| stock Claude Code (previous afternoon) | 5.00 | 7.00 | 4.50 | 6.50 | 7.00 | 6.00 | $13.19 | 0 / 10 |

Identical judge scores on every ticket; 11% cheaper and ~12% fewer turns, below the 15% cost threshold, so suggestive rather
than proven, at no quality cost. No run broke the type check, so the gain is errors caught right after the edit instead of
by the agent's own later type-check runs. The 20 runs and judging took the 5-hour window from 45% to 100%.

Tier 0: binary 2.52 MB (+84 KB); input tokens per turn unchanged (2,983; the hook adds nothing to the prompt).

## 0.0.12 (2026-10-07)

**`--diagnostics`: compiler errors right after an edit** (opt-in until benchmarked). tazuna adds a `PostToolUse` hook to
claude (`--settings`, so it runs beside the repo's own hooks, in every profile). After any tool call that changed files,
including shell commands (agents make most edits with `python3`/`sed` through Bash), it runs the repo's `typecheck` script
or `go vet` on the changed Go packages and tells claude about errors the change added, once, while the edit is fresh.
Errors the repo already had when the session started are left out (same comparison as verification).

## 0.0.11 (2026-10-07)

**`--profile repo-lean`.** The lean prompt with Claude Code's own tools (`Bash`, `Read`, `Edit`, `Write`, `Grep`, `Glob`,
`Skill`) and the repo's settings, hooks, skills, plugins and `CLAUDE.md`: the repo's rules at close to lean cost. It uses
Claude's tools, not the lean MCP tools, because repo hooks match Claude's tool names (`Write|Edit`) and would never fire on
`mcp__lean__edit`; the bash output cap does not apply. `AGENTS.md`, which Claude Code does not read, goes into the prompt
unless `CLAUDE.md` imports it. Not the default yet: it needs the real-work benchmark first.

**Fix: the repo profile loaded the user's claude.ai connectors.** They come with the account, not a settings file, so
`--setting-sources project,local` did not keep them out: in a personal setup with Atlassian, Slack and Claude Docs
connected, every turn carried 76 extra tool schemas (~42k tokens), and the first tool call broke the prompt cache when they
finished connecting. Both repo profiles now pass `--strict-mcp-config` and load only the repo's `.mcp.json`
(`--user-settings` keeps everything). Benchmarks ran on an empty config and were not affected.

Input tokens per turn, probe repo with CLAUDE.md, one skill, one hook and a `.mcp.json` server (Haiku 4.5, claude 2.1.292):

| Profile | Tokens per turn | Hook fired | Skill used | Repo MCP server |
|---|---|---|---|---|
| repo, 0.0.10, personal setup | ~51,900 | yes | yes | — |
| repo, 0.0.11 | 21,763 | yes | yes | yes |
| **repo-lean, 0.0.11** | **9,724** | yes | yes | yes |
| lean | 2,977 | no | no | no |

Tier 0: binary 2.43 MB (+3 KB), lean 2,977 input tokens per turn.

**Real work, repo-lean vs a same-day stock baseline** (five acme/app tickets, 2 runs per arm per ticket, Opus
5.5 medium, all runs of a ticket judged as one pool; repo-lean and stock ran 15:00-16:10 the same day):

| Arm | 872 | 921 | 946 | 870 | 698 | Judge avg | Total cost (median per ticket) |
|---|---|---|---|---|---|---|---|
| stock Claude Code, same day | 5.50 | 6.75 | 5.00 | 6.75 | 7.75 | **6.35** | $13.20 |
| stock Claude Code, earlier | 5.00 | 6.25 | 4.50 | 6.75 | 7.50 | 6.00 | $13.38 |
| tazuna lean (0.0.9) | 4.25 | 6.25 | 5.00 | 7.00 | 7.50 | 6.00 | $10.88 |
| tazuna repo (0.0.9) | 5.00 | 6.25 | 4.50 | 6.00 | 7.00 | 5.75 | $12.66 |
| cc-mid via `claude -p` | 4.75 | 6.25 | 3.50 | 7.25 | 6.00 | 5.55 | $10.98 |
| **tazuna repo-lean (0.0.11)** | 5.50 | 5.00 | 4.50 | 6.25 | 6.00 | **5.45** | **$11.62 (−12% vs same day)** |

repo-lean is 12% cheaper than same-day stock (cheaper on 4 of 5 tickets) but scores 0.90 lower, beyond the 0.75 noise
threshold, and lowest of the tazuna arms. The judge's notes point at unchecked assumptions (a guessed database column in
T-921, swallowed lookup errors in T-946), not at repo rules. Lean, with the same prompt, scored 6.00, so the drop comes
from the combination of Claude's tools, its CLAUDE.md loading and the repo's hooks with the short prompt; not isolated yet.
Decision: repo-lean stays opt-in; the repo profile stays the default. Stock Claude Code itself moved 0.35 judge and up to
±20% cost per ticket between two batches on the same and the previous day. The 16 runs and judging used 26 points of the
5-hour window and 5 points of the weekly limit.

## 0.0.10 (2026-10-07)

**Verification checks types.** When the repo has a `typecheck` (or `type-check`) script, verification runs it beside the
tests and fails only on type errors the run added: the check runs once when the run starts and again at the end, and errors
are compared without line and column, so known errors that moved are not new. Test runners like `tsx` strip types, so
before this a run that broke the type-checked build still passed as "verified". Monorepos without a root test script now
run the tests of the packages whose files changed (`npm --prefix <pkg> test`) instead of skipping verification.

**Fixes.** Parallel runs garbled `runs.jsonl` (each line was written in pieces); every line is now one write, also in
`labels.jsonl`. Sessions started in the same second in same-named directories wrote one recording; the file name now ends in
the process id.

Real work, five acme/app tickets (T-872, 921, 946, 870, 698), 2 runs per arm per ticket, Opus 5.5 medium,
each ticket judged as one pool. Arms ran 0.0.9:

| Arm | Judge avg | Total cost (median per ticket) | New type errors |
|---|---|---|---|
| tazuna lean | 5.65 | $10.88 (−19%) | 0 / 10 runs |
| stock Claude Code | 5.55 | $13.38 | 0 / 10 |
| cc-mid via `claude -p` | 5.50 | $10.98 (−18%) | 7 in 1 / 10 |
| tazuna repo profile | 5.35 | $12.66 (−5%) | 0 / 10 |

Quality is tied (all within 0.3). The lean profiles are consistently ~18% cheaper; cc-mid was cheaper than stock on 5 of 5
tickets. On two tickets (T-872, T-946) no arm found the real root cause.

0.0.10 vs 0.0.9 on T-698 (all 12 runs re-judged together):

| Arm | Judge | Median cost | Verification time | New type errors |
|---|---|---|---|---|
| tazuna lean 0.0.9 | 6.75 | $2.79 | 97-101 s | 0 |
| **tazuna lean 0.0.10** | **7.00** | **$3.10** | **65-73 s** | **0** |
| tazuna repo 0.0.9 | 5.75 | $3.17 | 96-103 s | 0 |
| **tazuna repo 0.0.10** | **6.50** | **$3.08** | **72-75 s** | **0** |

All differences are within noise; the type check adds no time (it runs beside the tests; the lower times came from 4
parallel runs instead of 8). No 0.0.10 run broke the build, so the check had nothing to catch here. Replayed on cc-mid's
broken T-698 diff, it reports exactly the 7 new errors against the repo's 361 known ones. Re-judging moved the 0.0.9
arms by up to 0.75, the noise threshold.

Tier 0: binary 2.43 MB (+20 KB), 2,983 input tokens per turn (unchanged), claude 2.1.292.

## 0.0.9 (2026-10-07)

**Repo config is respected by default.** In repos with agent config (`CLAUDE.md`, `AGENTS.md`, `.claude/`, `.mcp.json`),
tazuna runs the **repo profile**: Claude Code's own prompt and tools with the repo's settings, hooks and skills, and
Claude Code's own loading of `CLAUDE.md` (nested files and `@imports` included). The user's personal `~/.claude` setup stays
out unless `--user-settings`. Repos without config, tiny repos and `--profile lean` run the lean profile (cc-mid, ~30%
cheaper; the bash output cap only exists there).

**Trust.** When a repo's config can run code (any settings file, skills, commands, subagents, MCP servers), the first live
start asks "Trust this repo? [y/N]" and remembers the answer (`~/.local/share/tazuna/trusted.json`); headless runs need
`--trust`. Without trust the run is lean: nothing from the repo runs, and its `CLAUDE.md` still reaches the prompt. The check
fails closed: any settings file counts, not only ones with hooks (`statusLine`, `apiKeyHelper`, `env` and plugins can run
code too).

Real-work test on T-872 / PR #1068 (same task as 0.0.8), all 15 runs judged together, Opus 5.5 medium:

| Arm | Runs | Judge | Mean cost | New type errors | Verification |
|---|---|---|---|---|---|
| Stock Claude Code, repo hooks off | 3 | 5.67 | $1.91 | 0 | — |
| Stock Claude Code, repo hooks on | 2 | 5.50 | $2.02 | 0 | — |
| **tazuna 0.0.9 (repo profile)** | 3 | **5.17** (5.5, 5.0, 5.0) | **$1.79** | **0** | 3/3 verified |
| cc-mid via `claude -p` | 2 | 5.00 | $1.46 | 0 | — |
| tazuna 0.0.7 (lean) | 2 | 5.00 | $1.31 | 1 | 2/2 verified |
| tazuna 0.0.8 (lean + CLAUDE.md) | 3 | 4.83 | $1.37 | 1 | 3/3 verified |

The repo profile is within noise of stock Claude Code (−0.33 to −0.5) at 11% lower cost, with no new type errors and the
most consistent scores. Against lean it is +0.3 (within noise) at ~30% higher cost. Turning the repo's hooks off did not
lower stock Claude Code's score, so its earlier lead came from its prompt and tools, not the hooks. Across all 15 runs the
spread between arms (4.8-5.7) is small next to the spread within arms; only 2 runs found the backend root cause. One task:
an anecdote, not a benchmark.

Tier 0 (lean probe in a repo without config): 2,983 input tokens per turn (unchanged), binary
2.41 MB.

## 0.0.8 (2026-10-06)

**Project instructions.** The repo's own `CLAUDE.md`, `.claude/CLAUDE.md` and `AGENTS.md` are added to tazuna's system prompt
(duplicates skipped, cut at 80k chars); nested instruction files are listed so the agent reads them before working in that
directory. The text is the same every turn, so it is cached. Hooks and skills from the repo are still not loaded.
`--no-project-instructions` turns it off; the run log records which files were included.

First test on real company work: acme/app, T-872 / PR #1068 (TypeScript monorepo, 3k files; the agent gets
the Jira ticket plus the one log line, the PR's non-test diff is the judge's reference). All arms Opus 5.5 medium, judged
together:

| Arm | Runs | Judge | Mean cost | Mean time | New failing unit tests (of 17,812) | New type errors |
|---|---|---|---|---|---|---|
| Stock Claude Code (repo CLAUDE.md, hooks, skills) | 2 | 6.00 | $2.02 | 271 s | 0 | 0 |
| cc-mid via `claude -p` | 2 | 5.25 | $1.46 | 298 s | 0 | 0 |
| **tazuna 0.0.8 (with CLAUDE.md)** | 3 | 4.83 | $1.37 | 261 s | 0 | 0, 1, 0 |
| tazuna 0.0.7 | 2 | 4.50 | $1.31 | 376 s | 0 | 0, 1 |

Project instructions: +0.33 judge (within noise), +5% cost (CLAUDE.md is ~10k tokens, re-read from cache at 95-97% hit).
No arm found the backend root cause the PR fixed; all built a frontend workaround (correctness 3/5 for every run). Stock
Claude Code led in both judge passes; the repo's hooks (a comment linter after every Write/Edit) and Claude Code's full
prompt and tools are the likely reasons and are not yet separated. One task and 2-3 runs per arm is an anecdote, not a
benchmark.

Security: instruction files are only read when they are regular files whose real path is inside the repo (a symlinked
`CLAUDE.md` or `.claude` directory could otherwise put any file on the machine into the prompt). Repo instructions are trusted input; the README says to use `--no-project-instructions`
in repos you did not write.

Tier 0: 2,980 input tokens per turn in a repo without instruction files (unchanged), binary
2.35 MB.

## 0.0.7 (2026-10-06)

**Labels for runs**, the training data for routing by task type later. Kept in `~/.local/share/tazuna/labels.jsonl`
(append-only, next to the run log):
- `/good` or `/bad` (with an optional note) in the live UI rates the last finished run; it is never sent to claude.
- `tazuna --verdict good|bad [--note "..."] [--id RUN]` does the same from the shell (default: the latest run).
- `tazuna --label-git` labels older runs from git: `kept` when a run's output was later committed unchanged, `discarded`
  when a day has passed and it is in no commit and gone from the working tree. Runs in the current repo are labelled this
  way automatically when tazuna starts. A user verdict always wins over a git label.
- Run log lines now have an `id` and the content hash of every file the run changed (what the git check looks for).
  `tazuna --log` shows a verdict column.

No change to what claude sees or does. Binary 2.35 MB (0.0.6: 2.31 MB); other Tier 0 metrics
unchanged (2,980 input tokens per turn, 7 ms replay render).

## 0.0.6 (2026-10-06)

**Rules router v1.** Without `--model`/`--effort`, tazuna picks a lane per session from the number of tracked files:
tiny repos (≤ 50 files) start on Sonnet 5.5 medium, everything else on Opus 5.5 medium (unchanged default). If
verification fails on the cheap lane, tazuna switches the session to Opus 5.5 high (resuming it; one cache rebuild) and
runs the fix rounds there. The lane and reason show at the top of the transcript and go into the run log, with whether the
run escalated. `--model`/`--effort` turn routing off.

Why only repo size: in the cc-lean sweeps Sonnet medium matched Opus medium on easy and medium tasks in tiny repos at about a
third of the cost, but no cheap text signal separated hard tasks, and on real tickets in large repos Opus medium was the best
value. Routing by task type needs labelled outcomes from the run log (the Jev step).

Also: Python verification finds `test_*.py` files, uses pytest only when it is installed (else `uv run pytest`, else
`unittest`), and treats "no tests ran" (exit 5) as nothing to verify instead of a failure.

Tier 1 (4 tiny-repo tasks, 3 easy and 1 medium, × 3 runs; router vs always Opus 5.5 medium, judged together):

| Metric | Always Opus medium (= 0.0.5) | Router | Change |
|---|---|---|---|
| All hidden tests pass | 12/12 | 12/12 | same |
| Judge | 8.62 | 8.08 | −0.54, within noise (lower on 2 of 4 tasks) |
| Mean cost | $0.086 | $0.029 | **−67%** |
| Median time | 19 s | 11 s | −42% |
| Escalations | — | 0 of 12 | verification passed or found no tests |

Large repos route to Opus medium as before, so the real-work numbers are unchanged. Escalation is exercised by a live test
(Sonnet medium → failed verification → Opus high → verified), not yet by a benchmark task.

Tier 0:

| Metric | 0.0.5 | 0.0.6 | Change |
|---|---|---|---|
| Input tokens per turn before any work | 2,977 | 2,980 | within noise |
| Binary size | 2.27 MB | 2.31 MB | |
| Replay render | 7 ms | 7 ms | |

## 0.0.5 (2026-10-06)

**Bash output cap.** Bash output over 8,000 characters (~2k tokens) is shrunk before claude sees it: passing-test chatter
(`=== RUN`, `--- PASS`, `ok`) goes first, then the start (~2.5k chars) and the end (~5.5k chars) are kept with a note saying
how many lines were omitted and where the full output was saved (a private temp directory outside the repo; claude can read
any part of it). `--bash-cap N` sets the limit, `0` turns it off. `read` and short output are unchanged.

Tier 1 (6 real-work Go tasks × 2 runs, **Sonnet 5.5 high** to stay inside the 5h usage window, same binary with and without
`--bash-cap 0`, interleaved, judged together):

| Metric | Cap off (= 0.0.4) | Cap on | Change |
|---|---|---|---|
| Judge | 6.79 | 6.58 | within noise |
| All hidden tests pass | 8/12 | 8/12 | same |
| Hidden tests passed | 84% | 84% | same |
| Mean cost | $0.45 | $0.40 | −12%, within noise |
| Mean input tokens | 833k | 676k | −19% (mostly fewer turns: 17 vs 20) |
| Tool output chars per run | 61.5k | 58.8k | −4% |
| Outputs shrunk | — | 7 in 12 runs | |

Long bash output is rare on these tasks, so the direct saving is small (−4% of tool output). The cap costs no quality and
guards against blowups that would otherwise be re-sent every turn (live check: `seq 1 20000`, ~27k tokens, became ~2k, and
claude read the one line it needed from the saved file). Kept on by default.

Also: saved outputs go to a private directory (0700, unpredictable name) as new 0600 files, so on a shared /tmp nobody else
can read them or plant a symlink.

Tier 0:

| Metric | 0.0.4 | 0.0.5 | Change |
|---|---|---|---|
| Input tokens per turn before any work | 2,983 | 2,977 | within noise |
| Binary size | 2.27 MB | 2.27 MB | |
| Replay render | 8 ms | 7 ms | within noise |

## 0.0.4 (2026-10-06)

**Lean tool server in Rust.** The bash/read/write/edit tools are now `tazuna mcp`, a mode of the same binary, instead of a
bundled Node script. tazuna no longer needs Node. Tool names, descriptions and schemas are byte-identical, and replies match
the Node server's byte for byte on a captured request set (now a unit test). One behavior fix: a command that hits the
120 s timeout is killed with everything it started (process group); the Node server killed only `bash`, which left
children running (seen with graphify's 30-minute orphans in the addon benchmark).

| Metric | 0.0.3 | 0.0.4 | Change |
|---|---|---|---|
| Input tokens per turn before any work | 2,980 | 2,983 | within noise (same tools) |
| Tool server memory | 53 MB (Node) | 1.8 MB | −97% |
| Binary size | 2.20 MB | 2.27 MB | +3.2% |
| Replay render | 6 ms | 8 ms | within noise |
| Runtime dependencies | claude, node | claude | Node dropped |

Tier 1 not run: what claude sees (tool definitions and replies) is identical, so a Tier 1 run would measure only noise.
Remaining differences are error wording for failed file operations and the timeout fix.

## 0.0.3 (2026-10-06)

**Verified, not claimed.** When claude says a run is done, tazuna runs the tests for what the run changed (Go: `go test`
on the changed packages; Rust, Python and JS when set up; `--verify "<cmd>"` to override, `--no-verify` to disable).
Failures go back to claude as the next message, up to 2 extra rounds in the same process. The run log records
`verified`, `verify_failed`, `claimed` (nothing to test), `skipped` or `off`.

Tier 1 (6 real-work Go tasks × 2 runs, Opus 5.5 medium, same binary with and without `--no-verify`, interleaved, judged
together):

| Metric | Verification off (= 0.0.2) | Verification on | Change |
|---|---|---|---|
| Judge | 6.71 | 7.38 | +0.67, within noise (see below) |
| All hidden tests pass | 8/12 | 8/12 | same |
| Hidden tests passed | 87% | 90% | within noise |
| Mean cost | $0.67 | $0.71 | +5%, within noise |
| Median turns | 22 | 23.5 | within noise |
| Time added by verification | — | median 27 s (10-112 s) | zero tokens |

Verification passed on the first try in all 12 runs: claude already tests its own work on these tasks, so it never had to
send a failure back. Both arms saw identical inputs, which makes the +0.67 judge difference pure noise and is why the
judge threshold is now ±0.75. Verification stays on by default: it costs no tokens when tests pass, it is a safety net for
runs that skip or break tests, and `verified` vs `claimed` is useful data for routing. Possible follow-up: skip it when
claude's own last test run already covered the same packages after its last edit.

Also:
- Auto-detected test commands only include plain path characters, so a file name can't inject shell syntax.
- The run log and Tier 0 now record the `claude` CLI version.

Tier 0:

| Metric | 0.0.2 | 0.0.3 | Change |
|---|---|---|---|
| Input tokens per turn before any work | 2,873 (claude 2.1.289) | 2,980 (claude 2.1.291) | +104 from Claude Code's update, not tazuna |
| Binary size | 2.13 MB | 2.20 MB | +3.2% |
| Replay render | 5 ms | 6 ms | within noise |

## 0.0.2 (2026-10-06)

**Run log.** Every run (one message until claude's result) appends a line to `~/.local/share/tazuna/runs.jsonl`: why it
stopped (`completed`, `stopped`, `max_turns`, `budget`, `error`, `crashed`), cost, time, turns, per-turn tokens, cache hit
rate and the turns where the prompt cache missed, tool calls and failures, the files this run changed, and an empty
`verdict` to label later. Live and headless runs are both logged. `tazuna --log [N]` prints the last runs as a table.

Tier 0 only (no change to what claude sees or does):

| Metric | 0.0.1 | 0.0.2 | Change |
|---|---|---|---|
| Input tokens per turn before any work | 2,876 | 2,873 | within noise |
| Binary size | 2.02 MB | 2.13 MB | +5.4% |
| Replay render (median of 7) | 6 ms | 5 ms | within noise |

Measurement fix: replay render time is now the median of 7 warm runs. The first launch of a new binary includes a ~200 ms
macOS scan, which made the 0.0.1 figure (231 ms) wrong; re-measured at 6 ms.

## 0.0.1 (2026-10-06)

First version: live mode driving `claude` over stream-json with the cc-mid profile, replay, four UI designs, headless mode.

Baseline (no previous version to compare against):

| Metric | Value |
|---|---|
| Real work, Sonnet 5.5 high (12 runs) | judge 6.29 · all hidden tests 8/12 · median $0.31 · 240 s · 30 turns |
| Real work, Opus 5.5 medium (12 runs) | judge 7.25 · all hidden tests 8/12 · median $0.70 · 254 s · 29 turns · cache 94% |
| Parity vs `claude -p`, same profile | judge +0.55 (noise) · mean cost +3% (noise, same day) · per-turn overhead +58 tokens |
| Input tokens per turn before any work | 2,876 |
| Binary / replay render | 2.0 MB / 6 ms |

Fixes found while measuring:
- Exact cost was wrong after a resumed process (claude reports cost per process); now summed.
- `ctrl-c` used to kill and resume, which left a "No response requested." turn in history; now uses the stream-json interrupt.
- The auth token was visible to commands the agent runs; the tool server now removes it from its environment.
