# Using tazuna

[First task](../README.md#start) · [Desktop](#desktop) · [Sessions](#sessions) · [Providers](#providers) · [Local models](#local-models) · [Permissions](#permissions-and-data)

## Terminal

Install Git first. On Windows, install Git for Windows so tazuna can run commands in Git Bash.
The [install scripts](../README.md#install) put the binary in `~/.local/bin`. Set `TAZUNA_INSTALL_DIR` to choose another folder.
On Windows the installer adds that folder to your user PATH. On macOS or Linux, if your shell can't find `tazuna`,
add `export PATH="$HOME/.local/bin:$PATH"` to your shell profile and start a new terminal.

For a manual install, [download the CLI](https://github.com/suwandre/tazuna/releases/latest), extract the archive,
and place the binary on your PATH. Choose `aarch64` for Apple silicon or ARM64 Linux, and `x86_64` for Intel Mac,
64-bit Intel/AMD Linux or Windows. To build from a checkout with Rust installed, run `cargo install --path .`.
Use `tazuna update` for a newer release.

## Desktop

Find the latest `desktop-v` entry in [Releases](https://github.com/suwandre/tazuna/releases).
The desktop app includes the agent. You don't need to install the tazuna CLI separately.

- **macOS 13.3 or later (Apple silicon):** Open the `.dmg` and drag tazuna to Applications. The build isn't notarized. If macOS reports it as damaged, verify that the image came from the official release before following the [release instructions](https://github.com/suwandre/tazuna/releases).
- **Windows:** Run the `.msi` or `-setup.exe` installer.
- **Linux:** Choose the AppImage, `.deb` or `.rpm` for your system.

Open a folder and select a model. To add a provider, open **Settings → Providers**. The terminal and the desktop app share their
conversations: `/desktop` in the terminal opens the one you are in there, and **Open conversation in CLI** in the folder's menu goes the other way.
It can stay open in both. What you send in one shows in the other; while one works, the other keeps your message in the box.

On the start page, the sentence under the message box says what goes with your first message: the project and branch, the model, and what it may do without asking.
Click a word in it to change it.

### Branches

Click the branch in that sentence to see all branches of the project, those that are only on GitHub too. In a conversation they are in the folder's menu at the top, under **Branches**.

- **This folder** switches your folder to the branch you pick. Changes you have not committed stay. If they are in the way, nothing happens and you see which files it is about.
- **A folder of its own** leaves your folder as it is: your first message makes a new branch from the one you picked, in a new folder that tazuna keeps for it. Good for a second task while the first one runs.
- Switch in the terminal or your editor if you like. The agent is told with your next message that the folder is on another branch.

### The browser

Ask for something on a page ("order the blue mug on …", "why does the button on my local page do nothing?") and the **Browser** tab opens in the work panel: tazuna reads, clicks and types there while you watch. `⌘⇧B` (`Ctrl+Shift+B`)
opens it for you alone, and what is only read online still goes the cheaper way, without a page.

- **Yours at any time.** Click into the page, or on **Take over**, and tazuna stops and waits. **Give it back** and it looks again and goes on.
- **Several sites.** "Look at these five and tell me which is the calmest": tazuna goes through them one after the other, in the one tab. From the second on they stand in a row under the address, and a click leads back to each. One that does
  not open is marked there, and the others are still looked at. Some models would rather start a browser of their own from the shell, where you see nothing: on somebody's website that is held back once, and the model is sent to this tab.
- **What is asked.** Each new site once, for the conversation or for good; several opened together are one question. Before something is sent, bought, deleted or opened to others the place is marked and you decide; files are saved into the project after a yes. A yes is for that one press and for the site's own "are you sure?" after it. Your phone can answer too. With full access only signing in is left to you.
- **Signing in** is yours: tazuna waits until you are in, and never sees or types a password. These sign-ins are apart from your own browser's; **More → Sites and sign-ins** forgets one. Some sites, Google's sign-in among them, may refuse a
  browser that is not one of the big ones. Mind a site's own rules: some do not allow automation.
- **Copying a design.** "Build this card with the same colours and movement" gets the page's own values, timings and curves included. It can save a page's pictures and sounds; whether you may use them is between you and their owner.
- **Sound.** "Give my button the click of this page" works too. tazuna listens while it uses the page: which sound plays when, its file, or how the page's script makes it (tone, length, volume). It can save each file as it is, and a recording of
  what the scripts played. The model reads this as text; for how it sounds, let [a model that hears](#let-a-model-that-hears-listen) listen. Videos and music that are protected against copying, as on Netflix or Spotify, cannot be saved. While tazuna works on a page you do not see, the page is quiet.
  A part of a page that comes from another site is not listened to; tazuna opens that one by itself if you want its sounds. What you type into a field is never part of what it hears.
- **Too loud?** While a page plays, a speaker stands in its address bar: click it and the page is quiet, click again and it plays. A sound the agent made or names [plays right in its answer](#a-model-without-a-music-setting-can-make-sounds-too).
- **Pick an element** (the arrow in the tab's bar) and it goes along with your next message.
- **Files and small windows.** A file a page offers lands in your downloads folder. A sign-in's small window opens as one, and closes itself when it is done.
- **Sizes.** More → Phone, Tablet or Desktop shows a page as wide as there.

### Commit and open a pull request

Open **Review** and press `c`, or choose **Commit…** in the work panel. Write what changed and why. The sentence beside the button says what it does, for example
"Commit all 6 files to fix/retry-backoff, and push it to GitHub." Click its words to commit only what you staged, to start a new branch, to push, or to open a pull request.

- **Write it for me** has a model write the message from the changes: Claude Haiku on your plan, or the conversation's own model on an API key.
- Nothing is committed if a file changed after you looked at it. A key or password in the changes, or in earlier commits that would go along with a push, is shown to you first.
- You can stop a commit. Your files, what was staged and the branch are then as they were.
- **Undo** takes the commit back while nothing else came after it.
- Pull requests need GitHub's [`gh`](https://cli.github.com), signed in once with `gh auth login`.

### Share a receipt

Click what an answer cost to see its receipt. **Copy** takes it as text. **Picture…** makes a picture of it, dark or light, to copy or save. The picture is drawn on
your computer and sent nowhere. What you asked is left out unless you switch it on.

### Keys

| Task | macOS | Windows and Linux |
| --- | --- | --- |
| Next or previous conversation | `⌃Tab`, `⌃⇧Tab` | `Ctrl+Tab`, `Ctrl+Shift+Tab` |
| The first nine conversations | `⌘1` to `⌘9` | `Ctrl+1` to `Ctrl+9` |
| Review the changes | `⌃⇧G` | `Ctrl+Shift+G` |
| The terminal | `⌘J` | `Ctrl+J` |
| The browser | `⌘⇧B` | `Ctrl+Shift+B` |
| The sidebar, the work panel | `⌘B`, `⌘\` | `Ctrl+B`, `Ctrl+\` |
| Close what is on top, then the conversation, then the window | `⌘W` | `Ctrl+W` |
| A new chat, from any app | `⌥Space` | `Ctrl+Alt+Space` |
| All keys | `⌘/` | `Ctrl+/` |

To change the key for a new chat, open **Settings → General**, click it and press the keys you want. While a reply, a command, a commit or a push runs, closing the window or quitting
asks first; **Close when they are done** closes the window once they have finished.

## Sessions

Use `tazuna -c` to continue the latest session in this repository, or `/resume` to choose one; `p` there pins it. `tazuna --resume ID`
goes on with that one in its own folder, wherever you are. `/exit` or Ctrl+D leaves, also while a model works.
A message left without an answer is in the box when you come back. `/rewind` goes back
to an earlier message. `/diff` shows the changes from this conversation. Click a line of steps to open it, or press
Ctrl+O for all of them. PgUp and the mouse wheel scroll back; what you read stays in place while a reply goes on. Sessions are saved under
`~/.local/share/tazuna/sessions/`. Replay a recording with `tazuna path/to/session.jsonl`. After a week without a new line a recording is packed
(`session.jsonl.gz`, about a fifth of the size); tazuna opens it as before, and `gunzip` gives the plain file back. `TAZUNA_PACK=0` keeps them plain.

Refer to earlier work in a project ("do you remember yesterday, when we…") and the agent looks it up in that project's conversations, on this machine.
`/recall off` ends that from the next conversation on, `/recall on` brings it back; in the desktop app it is a switch in **Settings → General**.

Claude keeps a conversation cached for an hour. Come back later and your next message stores all of it again, at twice the input price. So tazuna renews the
cache of a Claude conversation you leave open: after about 50 minutes and once more after 100, which carries it over a break of about two and a half hours.
A renewal reads the conversation for about a fortieth of what storing it takes; a line under the last reply says what it cost. It asks Claude a side question,
so nothing is added to the conversation and no tool runs. tazuna does this only

- from 100,000 tokens of context on, with nothing running and the conversation still open,
- while your computer is awake (after an hour's sleep the cache is gone, and tazuna leaves it at that),
- while your plan's 5-hour and weekly use are under 90%,
- where no `SubagentStop` hook of yours or the project's would go off.

`/keep-warm off` ends it, `/keep-warm on` brings it back; in the desktop app it is a switch in **Settings → General**. `TAZUNA_KEEP_WARM=0` turns it off for one start.

### Pause Claude at 99% of the plan

Past 100% of the 5 hours or of the week Claude ends a run in the middle, or goes on as paid extra usage where your account has that on. With
**Settings → General → Pause Claude at 99% of the plan** (or type `/pause-at-limit on`) tazuna stops before that. It is off until you switch it on.

- Every open Claude chat on the plan waits between two of its steps, its subagents too, and goes on by itself about 20 seconds after the window has started again. The step it was about to take runs then.
- A message sent meanwhile waits and goes then. Stop puts it back in the box.
- **Go on now** (`/pause-at-limit skip`) lets this one chat go on, up to that window's end.
- An answer already being written is finished: the pause comes at its next step.
- tazuna has to stay open. A computer that was asleep at the reset goes on once it wakes.
- After more than an hour the cache of a conversation is gone, so its first call after a pause stores it again.
- Chats on other models go on. Automations start after the reset.

`TAZUNA_PAUSE_AT_LIMIT=1` switches it on for one start, also for `tazuna --run`.

### Big jobs with /build

`/build a parser for our config files, with tests and docs` gives the job to one lead with subagents. The lead is your conversation, on the model you picked. It writes a
plan, builds what everything else needs, hands parts that don't depend on each other to subagents, up to three at the same time, and checks what comes back. `/build` alone
works through the open items of a `TODO.md` in the folder.

- **The plan** is a list you can follow: above the message box and in the work panel in the desktop app, one row that `ctrl-p` opens in the terminal app. It says who is at which step.
- **A subagent** is a row under the conversation. Click it to see what it does, and to stop only that one. Stop ends them all; your next message goes on with the plan.
- **What it would ask you**, you are asked, with the subagent's name. It has your conversation's mode and your "always" answers.
- **What it costs** is in the receipt, on a line of its own where a subagent was paid to another provider. Lead and subagents share your cap on API spend.
- **A server or another command** a subagent leaves running in the background ends with the subagent. One on Claude waits up to three minutes for it before it reports.
- **`/rewind` in the terminal app** puts back files that Claude changed, not those of subagents on other models. The desktop app puts back both.

Until the plan is there, the same place says **Reading the project first, then the plan**: in a large project that can take a few minutes.

Which model does what is up to you: **Settings → Models by job → Subagents**, or typed, as in `/subagents auto`. There are a reader, a worker and a reviewer, one list for when Claude leads and one for other
models, and roles you add yourself. A frontier model can lead while a cheap or free one works: `/subagents worker mortera-cloud`. A provider that isn't on your trusted list gets no code, as everywhere in tazuna.

**When a role runs.** The reader and the worker run where the work needs them. For the reviewer and the roles you add, you say when, in the same place or typed (`/subagents tester when end`):

- **When it helps**: the lead decides. That is the default.
- **At the end of every build**: always once, when everything is put together. The lead repairs what it finds.
- **Only when you ask**: name it in your message, as in "use the tester".

The lead reads this with its job. No extra call checks whether it is time for a role.

Without `/build` nothing changes: the model you picked does everything itself. **Auto** in the same place gives every new conversation its subagents; the lead then decides when a job is big enough.
In our tests subagents made big jobs faster on Claude, and seldom better. On other models one good model alone did best.

### Point to a chat by its ID

Every chat has a short ID. Copy it, paste it into a message in any project, and the agent knows which chat you mean: "set up the retries as in chat k7m2p".

| Where | How to copy it |
| --- | --- |
| Desktop | Right-click the chat in the sidebar, **Copy chat ID** |
| Terminal | `/id` for the chat you are in, `i` on one in `/resume` |
| Phone | **More → Copy chat ID** |

In the box and in your message the chat's title stands in place of the ID, and a click on it (a tap on the phone) opens that chat. A message can name several.

What was said there goes along with your message: a short chat whole, a long one by its outline, about 2,000 tokens at most, and the agent reads the rest where it needs it. The line under your message says how much it was and shows it. It goes along
once; name the chat again, and only what was said since goes. A message that names no chat costs nothing extra. `tazuna --resume k7m2p` opens a chat by its ID, wherever you are.

An ID works on the computer its chat is on. A chat of another computer has none to copy, and an ID that is no chat's here stays as you wrote it, with a line that says so.

### Have pictures made

Pick an image model once, and your agent can have pictures made while it works: a logo, art for a game, a header for a page. Or ask for one yourself, without the agent, so nothing of your plan is used.

| Where | How |
| --- | --- |
| Desktop | **Settings → Models by job → Pictures**, then ask in the chat, type `/image a paper fox`, or pick a picture model at the message box and just describe it |
| Terminal | `/image` shows the models, `/image 1` picks the first, `/image find muse` searches, `/image a paper fox` makes one, `/image off` ends it |

It is **off until you pick a model**, since what a picture should show then goes to that model's provider. OpenRouter, SubRouter, Mortera, Antseed, Cheaper Inference, Qwen Cloud's Token Plan and OmniRoute have such models. **All of them are listed**, uncensored ones too, each with its price where its provider names one, and what is special about one stands beside it.

- In the desktop app the pictures come on a card: pick one, **Change it…** ("taller ears"), **More like these**, or **Put in the project**. The agent sees them small, and can choose too.
- **From a picture of yours**: attach it, then write what should change, or what it should be like. Some models only change pictures; the list says so, and the box asks you to attach one.
- **Antseed is a market**: tazuna goes to the cheapest seller of a model and shows that price. If that one is gone or busy, the next is asked, unless it costs half as much again. The seller sees your words and your picture.
- OpenRouter lists some models a second time, "(batch)": half the price, made hours later. tazuna cannot do that yet, so those cannot be picked.
- **They are kept on your computer**, in `~/.local/share/tazuna/made`, a folder for each chat. Nothing goes into your project until you or the agent put one there, never over a file of yours. **Settings → Models by job** shows how much room they take and deletes them.
- **You are asked first** from $0.10 on, and when the price is not known. You can set that to always, $1 or never. What it cost is on the card, and your spending cap counts it.
- In a `/build` the lead has them made, not its subagents.
- **Stop** returns at once. Pictures already on their way may still come, and are paid for.
- `tazuna make "a paper fox" [how many]` does the same by hand.

### Have a text read aloud, or music made

The same for sound: a line for your game or video, a theme that loops, the click of a button. Pick who does it once, and your agent can ask for it, or you do.

| Where | How |
| --- | --- |
| Desktop | **Settings → Models by job → Voices** or **Music and sounds**, then ask in the chat, or type `/speak The forest folds itself at dusk.` or `/music a slow theme for a forest, harp` |
| Terminal | `/speak` and `/music` alone show the models, `/speak 1` picks the first, `/speak find sonic` searches, `/speak` and a text reads it, `/speak off` ends it |

- **Several voices read your line**, three if you don't say otherwise. Play them one after the other on the card and choose. In the box you can change how many, or take the voice you chose last, so that a whole game speaks with one.
- **Change it…** tells the same voice how to speak ("slower, like a secret"), where the model takes directions. **Other voices** has it read by others.
- Some models name no voices. They go by your description, and the box says "three times" instead of "three voices".
- **Music**: one track at a time. **Change it…** ("slower, with a flute") makes a new one, and the old one stays on the card.
- The agent cannot hear what came out. It says what it asked for and leaves the choice to you.
- **What it costs** stands in the box before you send: a voice by its letters, music by the track. A few make sounds by the second, and how long one gets is mostly theirs to decide, 2 minutes at most: there the price of a second is shown, and what it cost afterwards. ElevenLabs' music at Cheaper Inference gets as long as you write ("20 seconds", "1:30"), half a minute if you write nothing.
- OpenRouter, SubRouter, Mortera, Antseed, Cheaper Inference, Mistral and Qwen Cloud's Token Plan have voices, some free. OpenRouter, SubRouter and Cheaper Inference have music. What a plan pays for says "on your plan" where the others have a price. All else is as with pictures: off until you pick a model, asked first from $0.10 on, kept in tazuna's own folder, never over a file of yours.
- `tazuna make "Good night." 2 voice "a calm older man" "softly"` does the same by hand, `tazuna make "a slow theme, harp" music` for music.

### Speak your message, or have a recording written down

Pick a speech to text model once. Then you can speak instead of typing, and a call or a voice note becomes text: who said what, and when.

| Where | How |
| --- | --- |
| Desktop | **Settings → Models by job → Speech to text**. A microphone then stands at the message box. For a recording, attach it and ask about it, or type `/transcribe` and attach it or write its path |
| Terminal | `/transcribe` shows the models, `/transcribe 1` picks the first, `/transcribe find scribe` searches, `/transcribe call.m4a` writes one down, `/transcribe off` ends it |

- **Speaking**: click the microphone, talk, press Enter. What you said stands in the box for you to read and send; nothing is sent by itself. Escape throws it away. One goes up to 10 minutes. Your computer asks once whether tazuna may use the microphone.
- **A recording in a message**: your agent can't hear, so it has the recording written down first and then answers. The line in the box says by whom and for how much before you send.
- On the card each line plays from where it was said. Click **Speaker 1** to say who that is: the name then stands in every line, and your agent knows it too. **Put in the project** saves it as text, or as subtitles (`.srt`).
- **Models differ.** Some say when each line was said and who spoke, some only the words. tazuna shows what the model told and makes nothing up. Any of them can mishear a word.
- Long recordings are cut at quiet moments and go in parts. Each part counts its speakers anew, so one person can be there twice: give both the same name. A card's player stops at about 15 minutes for now; the text is whole.
- On Windows and Linux `ffmpeg` is needed for a format your model does not take, for recordings too long for one piece, and for films.
- **What it costs** goes by the length, from nothing to about a dollar an hour. What you speak and your recordings go to that model's provider. Your spoken messages are not kept; a recording's text lies in `~/.local/share/tazuna/made`.
- OpenRouter, SubRouter, Mortera, Cheaper Inference, Mistral and Qwen Cloud's Token Plan have such models. Those for live talk alone are listed too, and cannot be picked.
- `tazuna transcribe call.m4a` does the same by hand.

### A model without a music setting can make sounds too

Claude, GPT and most others put out text only, but they can write a script that makes a sound: a chime, a jump, a short loop for a game. Just ask: "make a two-note chime as `assets/paid.wav`". It costs nothing beyond the chat itself, and changes are exact ("slower", "without the flute"). For real instruments and singing, pick a music model above.

- **In the desktop app the sound stands in the answer** with a play button, its wave, and a button that plays it round and round. Several share one card. Nothing plays by itself.
- MP3, WAV, OGG, FLAC, M4A and AIFF play, up to 64 MB. MIDI files do not: ask for a WAV.
- In a chat on another computer it plays here too, up to 16 MB, once both have 0.37.0. The phone only names it.

### Let a model that sees look

Claude, GPT and most new models see pictures. A few, such as GLM 5.3, take words alone: a screenshot you attach never reaches them. Choose a model that sees, and it looks for them and writes down what is there, with the text in it word for word.

| Where | How |
| --- | --- |
| Desktop | **Settings → Models by job → What a picture shows**. Or attach a picture: the line under it says who looks at it and what that costs, or lets you pick somebody |
| Terminal | `/see` shows the models, `/see 1` picks the first, `/see find haiku` searches, `/see off` ends it |

- **It reads a test picture first**, five digits nobody knows before. Some providers take a picture and lose it on the way, and the model describes one all the same. Only one that reads the digits is picked.
- Every model of your providers that may see is listed, also Claude on your plan and models on your own servers. Where no list says whether one sees, that stands on it. How many take no pictures, and so are not listed, stands at the end.
- **It is never asked where it isn't needed**: a model that sees looks for itself, and its chats are not told of this. While it is off it costs nothing.
- Only the picture and your agent's question go to that model. In the desktop app the step in the answer has the picture, what was asked and what came back; the receipt says what it cost and who was paid.
- **It can miss a detail**, and the agent is told so. For exact colours or positions a model that sees for itself is the better choice.
- `tazuna see FILE ["your question"]` does the same by hand.

### Let a model that hears listen

Claude and most other models take text and pictures, no sound. Asked "does this jump sound right?", they can only read the numbers of the file. Choose a model that hears, and it listens for them and writes down what it hears and when:
a sound tazuna just made for your game, a voice note, the sound of a video, what a page in the browser played.

It is **off until you choose who listens**, because a recording then goes to that model's provider. Only the recordings the agent asks about go there, never anything else of your conversation but the agent's question.

| Where | How |
| --- | --- |
| Desktop | **Settings → Models by job → How something sounds**, then pick one of the models your providers have |
| Terminal | `/listen` shows them, `/listen 1` picks the first, `/listen off` ends it |

Picking one plays it a test sound first: some providers say their model takes sound and lose it on the way, and the model answers all the same. Only one that heard the test sound is chosen. SubRouter, Antseed, Mortera and OpenRouter have models that hear; GPT-6.3 Astra
through SubRouter did best in our test, 31 of 32 details right at about $0.0002 a recording.

- In the desktop app the step in the answer has the recording to play, and what was heard line by line; a click on a line plays from there. The receipt says what listening cost and who was paid.
- **It can mishear.** The agent is told so, and gets what needs no trust beside it: length, loudness, silence and clipping are measured on your computer.
- One call hears up to three minutes; the agent asks for a longer recording part by part. WAV files work everywhere. Other formats and videos go through what the Mac brings, or through `ffmpeg` where that is installed.
- `tazuna hear FILE ["your question"]` does the same by hand, without an agent.
- Your spending cap counts here too. While it is off, no model is told of it and it costs nothing.

| Task | Command |
| --- | --- |
| Pick a model at startup | `tazuna --pick` |
| Set the model and effort | `tazuna --model claude-sonnet-5-5 --effort high` |
| Change effort without changing models | `/effort` |
| Switch between Zen and Cockpit to see cost, tools and files | `Ctrl+T` |
| Paste an image, or text | `Ctrl+V` |
| Move or delete by words | `Option` with an arrow or `⌫`; `Ctrl` on Linux and Windows |
| Write a long message in your editor | `Ctrl+G` |
| Edit the message with Vim's keys | `/vim` |
| Run a command and send its output to the model | `!git status` |
| Open connected tools | `/mcp` |
| Review recent runs | `tazuna --log` |

### Pages that block tazuna

Some sites turn programs away, some pages are empty without a browser, and some are PDFs. With any model but Claude, tazuna then asks [Firecrawl](https://www.firecrawl.dev) for the page,
and the step says "(through Firecrawl)". It also searches the web when Exa, which tazuna asks first, doesn't answer or its free limit is reached. (Claude has its own way to the web. Only where a chat on Claude hands a question to the agent does tazuna read the pages.)

- The first time, tazuna tells you and waits for **OK** or **Turn off**, in every mode. Nothing goes to Firecrawl before your OK, and you are not asked again. Runs that nobody watches (automations, `tazuna --run`) can't ask you, so they do without it until you have said OK.
- Firecrawl gets the page's address or the search's words, never your code, files or conversation.
- An address that looks private stays here: with a login, a token, a key or an e-mail address in it, a long random ID, or on Jira, Slack, SharePoint or Google Docs. So does any address on your own network.
- tazuna can't tell that another site is private. If your company has pages of its own on the internet, their addresses can go to Firecrawl when tazuna can't read them; turn it off if that matters.
- Behind a proxy (`HTTPS_PROXY`) Firecrawl is never asked, so what your company blocks stays blocked.
- It needs no account and is free up to a daily limit. For more, save the key of a Firecrawl account as `FIRECRAWL_API_KEY` in `~/.config/tazuna/keys.json`; its pages then count against that account. A key in the environment isn't used.
- tazuna is a hobby project, and Firecrawl's free access isn't meant for commercial use. If you use tazuna for work, save a key of your own or turn it off.

`/firecrawl off` ends it, `/firecrawl on` brings it back; in the desktop app it is a switch in **Settings → Privacy & spend**. `TAZUNA_FIRECRAWL=0` turns it off for one start, `TAZUNA_FIRECRAWL=1` on, without the question.

### Automations

An automation is a message that sends itself. In the desktop app, open **Automations** in the sidebar: write the message, then change the words of the sentence under it
("Every weekday at 09:00 in api-gateway, only if there are new commits. It only reads, with Opus 5.6, low."). **Try it** runs it once before you turn it on. In the terminal,
`/automations` lists them, and these work there and as `tazuna automations …`:

| Task | Command |
| --- | --- |
| A brief on weekdays, when something came in | `/automations add "weekdays 09:00" --if-commits What changed since yesterday?` |
| Tests at night, a fix on a branch of its own | `/automations add "daily 02:00" --may copy Run the tests and fix what fails` |
| Once, when the 5-hour limit resets | `/automations add reset Go on with TODO.md` |
| Run it now, switch it off or on, take it away | `/automations run NAME`, `off NAME`, `on NAME`, `remove NAME` |
| How its runs went | `/automations runs NAME` |

`/automations help` has every form of the time and every flag. What it may do with nobody there:

| `--may` | |
| --- | --- |
| `read` (the default) | Files, the web, tests and commands known to change nothing; any other is left out |
| `copy` | Works in a copy of the repository on a branch of its own, for you to look at and merge. Files git ignores go when the copy goes |
| `folder` | Edits the folder itself and runs commands, but no risky ones and nothing that writes outside it (temporary folders are fine) |
| `all` | Risky commands too, such as a force push |

What it may not do is left out and listed on the run. tazuna reads each command line before it runs; that is not a sandbox. A test or a script of yours runs with your
rights, whatever it does inside. In `copy` and `folder`, connected services such as Slack or Jira can be written to, as in auto; in `read` only looked at.

Automations run while a tazuna is open, in any window or terminal. To have them run while it is closed, switch on **Run while tazuna is closed** on that page, or
`tazuna automations closed on`: your computer then starts tazuna at the minute and it ends after the run. A run missed while the computer slept is made up once, when it wakes.
A Mac on power stays awake for the length of a run; on battery, or when you close the lid, it can still fall asleep in the middle of one.
On Windows a run that ended while tazuna was closed shows when you open it, without a notification. Off again takes the entry out of the system.

### On your phone

Follow what runs on your computer, answer its questions and start something new, from any network. Type `/phone`, in the terminal or in the desktop app (there it is also under **Settings → Phone**):

1. The first time, it shows what is missing for [Tailscale](https://tailscale.com/download), a free app that puts your phone and your computer in one private network: install it on both, sign in on both with the same account, and
   switch on MagicDNS and HTTPS Certificates, under DNS in its [admin console](https://console.tailscale.com/admin/dns). The code comes by itself after that.
2. Scan the picture with your phone's camera. On an iPhone, first put the page on your Home Screen as it says, open tazuna from there and type the code: only from there can it notify you.
3. Both screens show a number. If it is the same, allow the phone on the computer. It then asks once whether your phone should reach it while tazuna is closed too.

Your phone says that the computer can't be reached? It is asleep or offline, tazuna is closed there and "Reachable while tazuna is closed" is off, or Tailscale is off on the phone.

The phone tells you when tazuna needs an answer, when what you asked for is done, and when a plan or a balance runs low; each can be switched off there. What you write while the computer sleeps goes when it is back.

| Setting | |
| --- | --- |
| Goes through | **Tailscale**, your own network with nobody in between, and the phone's page from your own computer. Without Tailscale: [a relay of your own](PHONE.md#a-relay-of-your-own), which is then a choice here |
| Reachable while tazuna is closed | A small part of tazuna keeps running, for the phone alone. Off, the phone reaches the computer while a tazuna is open |
| Keep this Mac awake while plugged in | Asleep, a computer cannot be reached |
| Read and write, only read | For each phone. **Remove** cuts it off at once |

A phone can't choose Full access, trust a folder or change settings. [How it works, and who is trusted with what](PHONE.md).

### All your computers together

See what tazuna used on all your computers, added up. Type `/sync` in the terminal, or open **Settings → Sync** in the desktop app, once on each computer:

1. tazuna opens the web app, app.tazuna.fyi. A passkey signs you in: your fingerprint, face or PIN, no email and no password. The first time, it makes your account.
2. Both show a number. If it is the same, say so on both: `y` in the terminal, **It is the same** in the desktop app and in the browser.

New accounts are not open to everyone yet: for now you need one, or an invitation.

From then on `/sync`, **Usage** in the desktop app and app.tazuna.fyi show all of them, or one. New runs arrive within five minutes, and when you close tazuna.

| | |
| --- | --- |
| Sent | Cost, tokens, model, provider and hour, and the computer's name. Sealed first: the server cannot read any of it |
| Never sent | What you asked, answers, files, folder names, API keys, settings |
| Unlink | `u` in `/sync`, or in Settings. A lost computer: at app.tazuna.fyi, under **Computers** |
| Recovery key | Six words, under **Account**. Make one: without it, a lost passkey is a lost page (your computers keep their numbers) |

[How it works, and how to run your own server](SYNC.md).

### The chats of your other computers

Read, answer and start the chats of your PC on your Mac, and the other way round. Nothing is copied: each chat stays on its computer, works there with that one's files and models, and is shown here live.

1. Link both computers with `/sync` (above). That alone shows no chat to anybody.
2. In the desktop app each computer then has a tab over the list of chats; in the terminal, `/resume` has them side by side, and `Tab` goes from one to the next. Choose the other one and ask it.
3. Both screens show a number. If it is the same, allow it on the other computer: **Read and answer**, or **Only read**.

In the terminal a chat from there takes the place of your own, which goes on behind it: `/back` returns to it. `/diff`, `/model`, `/mode`, `/rewind`, `ctrl-b` and the questions work as they do here. On the list itself:

| Key | |
| --- | --- |
| `Tab`, or `←` `→` | The next computer |
| `Enter` | Open the chat, live |
| `/` | Find, in all of that computer's chats |
| `n` | A new one, in the folder of the chosen chat |
| `r`, `d`, `u` | Rename, take off the list, put back |
| `o` | What that computer may do with the chats here |

**Its pages and its terminal.** The agent on your PC made a `report.html`? Click its name in the chat and it opens in the Browser tab here, with its styles and pictures, and follows as the agent goes on. What runs there opens too: type its port, like `5173`, or choose it from the list the empty tab shows. A link in such a chat or its terminal opens there as well: `localhost` means your PC then. With `⌘` (Ctrl) held it opens in your own browser. The terminal (`⌘J`) is one on the PC in a chat from there. Your PC asks you once whether it may be, since it can run any command.

| In the terminal | |
| --- | --- |
| `/open report.html` | The page, in your browser. A port (`/open 5173`) is what runs there; `/open` alone lists both |
| `/terminal` | A terminal there, in the chat's folder; `exit` leads back to the chat |
| `tazuna shell pc ~/shop` | The same from any shell, without a chat |

What else there is to know:

| | |
| --- | --- |
| A page while the PC is off | Stays as it was, and is live again when the PC is back. A command in its terminal goes on when only the connection broke |
| Files that never open | Hidden ones, like `.env` and `.git` |
| Take the terminal back | **Settings → Sync** on the PC, or `t` in `o` of `/resume`. What still runs in it ends |
| The other direction | A yes of its own, in **Settings → Sync** (or `o` in `/resume`) on the computer whose chats are to be shown |
| The other computer is asleep or tazuna is closed there | Chats you had opened can still be read. **Reachable while tazuna is closed**, in Settings there, keeps it in reach |
| Only there | Full access, trusting a folder or allowing its checks, commits, worktrees, settings, and the browser its agent works in |
| Take it back | **No** in the same place, at any time |
| Its name | The one your system has for the computer. `TAZUNA_COMPUTER="Studio"` gives it another |

They reach each other as your phone reaches them: through Tailscale, or a relay. [How it works, and who is trusted with what](COMPUTERS.md).

### Tests and automation

By default, tazuna looks at changed files to pick tests. For example, a change to a Go file can trigger tests for
its package. To choose your own command, start a session with `tazuna --verify "cargo test"`. `--no-verify` turns
off this automatic step. A failure goes back to the model twice at most; the last check says what all rounds came to.
In Go, Rust and Python (pytest), a test that fails on the last commit too, for the same reason, is not counted against
the change. After a change by a model on an API key or a sign-in, a Go check goes on to the two packages that use the
changed ones the most, for up to two minutes. In a chat it stops there as soon as you send a message.
Esc stops the checks. Use `--review-model` with a model ID for a separate review.

In a folder tazuna hasn't worked in before, the project's own checks wait for your yes, since a project's tests can do anything on
your computer: **Allow checks** in the desktop app, `/verify on` in the terminal. Once is enough for a repository and its worktrees.
A folder you trusted, a command you name with `--verify` and an empty folder count as a yes.

A project can name its own checks in a file `.tazuna.json` at its top. All of it is optional:

```json
{
  "verify": "make test",
  "typecheck": "mypy src",
  "typecheck_extensions": [".py", "pyproject.toml"],
  "worktree": { "include": ["local.settings.json"] }
}
```

`verify` runs in place of the tests tazuna would pick; `--verify` and `--no-verify` still go first. `typecheck` runs after a change to a
file with one of those endings, or to any file without a list, and only errors that are new count. `include` names files Git
ignores that a new worktree gets too. The two commands run only in a folder you trusted.

`tazuna --run task.txt` reads a prompt from a file and prints JSON. It runs without interactive approvals, even if
`--mode ask` is set. Use it only in a trusted checkout. It starts on the same model and effort as a session, or on the ones
you name with `--model` and `--effort`. `/loop` works through `TODO.md`. The command-line version,
`tazuna --loop`, commits each item.

`/build` is for one big job with a plan and subagents ([more](#big-jobs-with-build)); `/boss` lets Opus delegate all work to Haiku. For tools, add a server with `/mcp add NAME URL` and enable it with
`/mcp on`. The server list is in `~/.config/tazuna/mcp.json`. `/jira ABC-123` adds a ticket to your message without MCP.

## Providers

For Claude, tazuna runs the official `claude` CLI. Sign in with `claude auth login`, before starting or in another
terminal while tazuna is open. With nothing set up yet, the first screen names the ways to a model, and a message you
send before one is ready stays in the box. With other providers, use `/login` to enter an API key or choose a supported sign-in. Type `/model` to search
providers and choose a model. A greyed-out provider may need a key. You can switch models without starting over. `/login` asks the
provider about a key before it saves it, with one free request; Ctrl+X on a saved key takes it out.

**Check what you share.** Selecting a provider sends it your prompts and relevant project context. Adding an API key
normally marks the provider as trusted. The terminal stores keys in `~/.config/tazuna/keys.json`; a key set in your
shell takes precedence. Prices in the picker are estimates, and provider availability can change.

### Plan sign-ins

ChatGPT uses OpenAI's sign-in for open-source apps and counts toward your ChatGPT plan. Check usage at
[chatgpt.com/settings/usage](https://chatgpt.com/settings/usage).

GitHub Copilot, SuperGrok, Gemini CLI, Antigravity and Devin integrations use another client's identity.
Read each provider's terms and the warning in tazuna before connecting. Google prohibits outside use of the
Gemini CLI and Antigravity sign-ins and may suspend accounts. Cognition restricts using Devin to build competing products.

Signing out locally does not necessarily revoke a provider's grant or sign you out of the original client.
Revoking a connection at [Google](https://myaccount.google.com/connections) also affects the original app.
Devin CLI sessions and Windsurf-issued keys are separate from tazuna's local sign-out.

### API providers

- **Antseed:** Pick a model, then open **Any seller** (or the pinned seller's name): a window compares all its sellers. Each column sorts them; point at a column and the foot says what it means. Click a seller for its numbers in sentences; click it again, or **Use this seller**, to pin it. Search by name, or show only sellers whose model is **Verified**, that give **Free calls**, or that were **Used today**. In the terminal's `/model`, Tab or Shift+Tab cycles sellers and Ctrl+O changes their order. Sorting never pins a seller.
  - **Agent call** (the default order) is the number to go by: what an agent's call costs per million input tokens at the seller's own cache rate. `~` marks an estimate: too few calls to know the rate, so the other sellers' usual one is used. **Input**, **Cached** and **Output** are list prices. **Cache rate** is the share of input read from cache, across all buyers over seven days, for sellers with at least 20 calls averaging 10,000 tokens.
  - **TTFT** (time to first token) is your gateway's own measurement where it has one, else what the seller reports. The first call to a seller takes about 5 seconds more, to open a payment channel. **Success** is the share of calls that worked in the last hour, by the seller's own report.
  - **Tokens/s** counts the whole call, the wait for the first token included: 1,000 tokens in 10 seconds are 100 a second. It comes from your own calls of 150 tokens and more where you made 5 in the last 7 days. Otherwise it has a `~` and is worked out from the seller's report and the length of its answers. Antseed's own figure divides by the time after the first token alone, so a seller that holds its answer back and sends it in one go shows thousands. A seller's sentences name that claim too.
  - A seller that reports the very same figures for five models or more has not measured them. Its TTFT, speed and success are left out, and its sentences say so.
  - **Trust** is Antseed's score from 0 to 100: ANTS staked on the seller (up to 70 points), its paid use last week (30), a proven identity (20) and a free model (5), more or less by how its models did in checks. A seller's sentences say how its score adds up.
  - **1 h**, **24 h** and **Last served** are calls of this model by all buyers, as settled on Antseed's chain. Sellers settle in batches, so the newest calls may be missing.
  - **Free/day** is how many calls the seller gives away; `*` marks a period other than a day, and **Stakers** a seller that gives them only to who stakes ANTS on it. A seller's sentences list what a stake adds, as ANTS locked for a year. Locked for two years, half as many do. A stake counts for less as its lock runs down.
  - **Verified model**, **Different model** and **Token count off** come from Antseed's auditors, who put about 100 questions to a seller and compare its answers with the real model's. Antseed calls the last two DIFF. **Token count off** means that the answers passed, but the seller counts input tokens differently from the model. No label: not checked, no clear result, or an expired one. Auditors check 19 models so far (December 2026). For the others the column shows how the seller's other models did, such as "12 of 13 right". To check a seller of an audited model yourself, run `antseed verifier check` from Antseed's own command line; it costs about 100 short questions.
  - Antseed's own **$/answer** is among a seller's sentences. It mostly rates speed, not cost: (list price of 9 tokens in and 400 out, nothing cached, plus $0.0002 for each second) divided by the chance of success. Fast sellers win it even when they cost far more for an agent.
  - Browsing sellers asks two places, without sending a prompt. Your gateway's console, briefly signed in with your API key, for $/answer, its measured TTFT and the times and token counts of your own calls. And Antseed's public explorer, antscan.co, without a key, for use (kept 5 minutes), checks and trust (kept an hour) and cache rates (kept 12 hours): it sees your IP address, the model and its sellers. In a chat of another computer, that computer asks.
  - A pin uses the seller's stated context window; **Any seller** or a missing seller limit uses the smallest reported window for the model.
- **SubRouter:** Use a key you manage or `tazuna subrouter --manage` to create one with tested providers. `tazuna subrouter --apply` changes the provider selection on your key. SubRouter doesn't say what a call cost, so tazuna reads what your account used before and after each run. A reply ends with `≥`, the least it can have cost; about ten seconds later, once SubRouter has booked it, that turns into `≈`, what your account was charged. `--run` waits for that figure before it prints its result.
- **Mistral:** The API bills per token. Vibe uses a separate plan key. Mistral reserves the Vibe allowance for its own tools, so third-party use may violate its terms.
- **Mortera and Kenari:** The picker shows models from the provider's catalog. A listing doesn't mean tazuna has tested that model.
- **OpenRouter:** The picker includes models that support tools. Free endpoints may rate-limit requests and retain or train on submitted code.
- **TokenRouter:** The catalog shows estimated base prices. Account access and long-context pricing may differ. TokenRouter may reuse cached responses across undisclosed upstream providers. It has no published privacy policy or terms and stays untrusted until you allow it.

## Local models

1. In the desktop model picker, choose **Add model server…**.
2. Enter a name and an OpenAI-compatible Chat Completions base URL, such as `http://127.0.0.1:8080/v1`. Enter a key only if required.
3. Leave **Model ID** blank to discover models via `/models`, or enter an exact ID to skip discovery.
4. Save the server, then choose its model in the desktop picker or the terminal's `/model`. Saving does not select it.

The selected server receives your prompts and project context. A failed connection doesn't fall back to a cloud model.
For another machine, use a trusted network and an encrypted connection. Plain HTTP isn't encrypted.
To change or remove a server, return to **Add model server…**. Editing keeps the existing list unless you provide a
new ID or choose **Refresh the model list**.

If the server advertises effort levels, the picker and `/effort` show them. **Default** sends no override. For a
manually entered ID or a model with no effort metadata, set **Advanced → Effort fallback** only if you know what
the server accepts. Refresh older saved lists to pick up new metadata.

Server authors can include `"reasoning_effort_levels":["none","low","high","xhigh"]` beside each `id` in
`GET /models`. Supported values are `none`, `off`, `on`, `minimal`, `low`, `medium`, `high`, `xhigh` and `max`.
An empty list disables the override. Omit `default`; tazuna adds it.

tazuna reads the model's context size from the same list when a conversation starts: `context_length`, `max_model_len` (vLLM)
or `meta.n_ctx` (llama.cpp). It keeps a quarter of it free for the reply, 16,384 tokens at most, and compacts the conversation
before the rest is full (Settings › General › Auto-compact, 90% by default). A server that lists no size still works: the conversation
is compacted once the server refuses a request or cuts a reply off. To set the size yourself, start tazuna with
`TAZUNA_CONTEXT_WINDOW=65536`.

For a one-off terminal connection, use `tazuna --provider URL --key-env VAR --model ID` with a trusted host or saved server.
A headless run (`--run`) stays with that model. Add `--escalate MODEL[:EFFORT]` to hand the task over when the run fails
or changes no file, for example `--escalate claude-opus-5-5`.

## Permissions and data

- In a Git project, the default `auto` mode can edit files and run commands. It asks about commands it recognizes as destructive, and before a command or an edit changes `~/.ssh`, tazuna's hooks file or a repository's Git hooks. Every mode that asks says what such a call does and asks each time: there is no "allow for this session" for it. That check isn't a sandbox. Review changes with `/diff` or `git diff`.
- Use `--mode ask` for approvals, `--mode plan` to plan without editing, or `Shift+Tab` to cycle modes. `full` skips approvals. Outside a Git repository, project sessions start in ask mode by default.
- The desktop app opens a conversation in the mode you left it in. `full` comes back only while the window still shows it, never on another day.
- In a folder that is new to tazuna, nothing of the project's runs by itself: its [checks](#tests-and-automation), hooks, skills and servers wait for you. Where a repository's own Git settings start programs, tazuna says so and leaves Git off there until you trust the folder.
- Undo puts back what a reply changed. It keeps no copy of files over 10 MB that Git doesn't know; the change card marks them, and Undo leaves them alone.
- `tazuna upgrade` and the desktop app install only what this project's release has signed for that version.
- `CLAUDE.md` and `AGENTS.md` can supply project instructions. Use `--no-project-instructions` to skip them. Only approve repository hooks and skills you trust.
- API keys stored by tazuna aren't exported to the shell. Keys you export yourself can be visible to commands Claude runs. Plan logins and MCP credentials are stored separately in `~/.config/tazuna/logins/` and `~/.config/tazuna/mcp-auth/`.

[Security model](../SECURITY_MODEL.md) · [Back to the README](../README.md)
