# The chats of your other computers

The chats on your PC, live on your Mac, and the other way round: in the desktop app a tab for each computer, in the terminal a switch in `/resume`. Nothing is copied or synced. Each chat stays on the computer it was started
on, works there, with its files, keys and models, and is shown on the other one as it happens. So are the pages it makes, what runs there on a port, and, once allowed, a terminal there. How to set it up is in the [guide](GUIDE.md#the-chats-of-your-other-computers); this page is how it works and what is trusted.

## Allowing it

1. Link both computers for usage ([SYNC.md](SYNC.md)): that is how they know of each other. It shows no chat to anybody.
2. On the one where you want to see the chats, choose the other computer and "Ask". Both screens show a number of six digits.
3. On the other computer, look whether the number is the same, choose "Read and answer" or "Only read", and say yes.

Each direction has a yes of its own. Once a number was compared, the other direction needs no second one: it is a choice in Settings > Sync (`o` in the terminal's `/resume`) on the computer whose chats are to be shown. There it can be
changed or taken back at any time, and what the other computer had kept to read is deleted there with the next word it hears.

A terminal has a yes of its own on top of "Read and answer", asked for the first time somebody wants one, because it can run any command there. It is off until then, and a switch in the same place takes it back.

## What another computer may do

"Read and answer": everything a phone may ([PHONE.md](PHONE.md#what-a-phone-may-do)), and undo a turn, put it back, edit an earlier message, look through the uncommitted changes and give a chat another name. "Only read" takes away
all that changes something.

What only the computer itself does with its own chats: Full access, trusting a folder or allowing its checks, commits and pull requests, worktrees, settings, keys and signing in. The computer whose chat it is checks that, not the one
that asks (`link::may_pc`). A new chat starts only in a folder tazuna has worked in there.

A picture comes over when an answer shows it, or a message has it beside it (`files::shows_all`), and a page when you open it.

| | Only read | Read and answer | With its own yes |
| --- | --- | --- | --- |
| A page of the chat's folder, with its styles, scripts and pictures | yes | yes | |
| What answers a browser there, like `localhost:5173` | | yes | |
| A terminal | | | yes |

Of a folder everything can be opened but what is hidden: nothing whose name starts with a dot (`.env`, `.git`), no link that leads out of it. A page outside of it opens for "Only read" where the chat shows it, with what the page itself names, and for
"Read and answer" with what pages are made of beside it; in a hidden folder never. What was opened with more rights than are left closes. Files are read, never written (`src/phone/pages.rs`).

## The parts

```
 your Mac                                                      your PC
 window or terminal ── host ──┐                          ┌── host ── the tazuna the chat runs in
   (far.rs: works on nothing) │                          │
                              └── tailnet, or a relay ───┘
```

- **The host** (`src/phone/host.rs`, `src/phone/host/pcs.rs`) is the same small process that serves a phone. With two linked computers of this version it runs while tazuna does. It answers the other computers, and calls them while
  something here shows them: one line each (`src/phone/line.rs`), however many windows look at their chats. A minute after nobody looks it ends the line.
- **A chat from there** has a tazuna of its own here, as every chat (`src/far.rs`). It works on nothing: what you do goes to the tazuna over there, and the view comes back, only what changed (`src/phone/view.rs`). A message stands there at
  once, and goes again under the same mark if the line breaks, so it is not lost and not done twice. Where the other computer stays away it is back in the box after 25 seconds, and tazuna says whether it may have arrived. The same message
  sent again keeps its mark.
- **In the terminal** the view is turned back into the conversation (`src/session/back.rs`) and drawn as every other (`src/far/term.rs`); the terminal's own stays open behind it. Until `/resume` is opened, a terminal only hears whether another
  computer asks: nothing is called for it.
- **A page from there** has an address here, `http://127.0.0.1:…` or the port it has there, where that is free (`src/phone/near.rs`). Only this computer reaches it, and of the browsers on it only the one tazuna opened it in: the first look
  brings a key that is good once. Each request goes over the line as a stream of its own (`src/phone/tunnel.rs`), live connections too, so nothing is copied and nothing has to be started or let through a firewall there. The chat's own
  words go first: only so much of a page is on the way at once that a message waits a moment at most. In the window a page follows what its agent changes, and stays as it was while the other computer is away.
- **A terminal there** is a shell of the other computer's host (`src/phone/shells.rs`), in the user's own name. What runs in it goes on when the line breaks, and the last 1.5 MB it wrote come after. A computer has at most twelve, and one it
  does not come back to for a day is closed. In the window it is the Terminal tab, in the terminal `/terminal`, and by itself `tazuna shell PC [FOLDER]`, which ends with the shell's exit code.
- **How they find each other**: usage sync carries each computer's public key and where it is reached, sealed like the rest of it; the server cannot read either. They meet through your Tailscale network or a relay, as a phone does. A
  computer without a relay takes the one your other computer has, if that lets it in.
- **Out of reach**: a chat you had opened can still be read, as it was. The last 50 of each computer are kept for that, in `far/` in tazuna's private folder. They are deleted when the other computer stops showing its chats, or is unlinked.

No tokens are spent on any of it, and no model hears of it. A chat costs what it costs on its own computer, with that one's keys, and counts there.

## How it is sealed

The seal is the phone's ([PHONE.md](PHONE.md#how-it-is-sealed)): fresh keys for each connection, every packet AES-256-GCM. The number both screens show is made from both sides' keys, so whoever sits in between has one guess in a million.
Before a computer may even ask, it proves that it knows the account's key: a stranger who finds the address gets no question onto your screen.

## Who is trusted with what

| | sees | could, if it turned against you |
| --- | --- | --- |
| Another account on this computer | that a page of the other one is open, and on which port | see what runs on a port there while you have a page of it open, as it could on that computer itself. No files, no terminal |
| The relay | that two computers talk, when, how much, and both addresses | cut the connection |
| The sync server | that an account has so many computers | hide one from the other, or keep an old address. It cannot show a chat: the key was compared by you |
| The other computer | every chat on this one and the files of their folders, and with "Read and answer" it works here as you do and sees what runs here on a port | **what you could do in a chat here**, and with a terminal **anything you can do here at all.** Allow it only for a computer that is as safe as this one |

## Checks

All of them run on stand-ins and cost nothing:

| | |
| --- | --- |
| `cargo test pcs:: far:: line:: pages:: near:: tunnel:: shell` | the question and its number, what may be done, messages that wait, what is kept; which files open, who is let in, many streams on a slow line |
| `node bench/computers_check.mjs` | two computers with the real binary, end to end |
| `node bench/far_check.mjs` | a page there with all it is made of, what runs there, a terminal: in the window's way, as `tazuna shell` and with `/open` and `/terminal`; what is refused, taken back, and the other computer gone |
| `node bench/browser/window.mjs far` | the same in the app's real window: the page as the system's web view shows it, a change there, the line broken with a command running |
| `node bench/computers_relay.mjs` | the same through the real relay's worker, and with one that has none of its own |
| `node bench/computers_terminal.mjs` | two terminals with the real binary: asking, a chat, a question answered, stop, changes, rewind, a new one, the other computer gone |
| `node desktop/review/computers.mjs DIST` | two real windows in a browser, light and dark |
