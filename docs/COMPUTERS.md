# The chats of your other computers

The chats on your PC, live on your Mac, and the other way round: in the desktop app a tab for each computer, in the terminal a switch in `/resume`. Nothing is copied or synced. Each chat stays on the computer it was started
on, works there, with its files, keys and models, and is shown on the other one as it happens. How to set it up is in the [guide](GUIDE.md#the-chats-of-your-other-computers); this page is how it works and what is trusted.

## Allowing it

1. Link both computers for usage ([SYNC.md](SYNC.md)): that is how they know of each other. It shows no chat to anybody.
2. On the one where you want to see the chats, choose the other computer and "Ask". Both screens show a number of six digits.
3. On the other computer, look whether the number is the same, choose "Read and answer" or "Only read", and say yes.

Each direction has a yes of its own. Once a number was compared, the other direction needs no second one: it is a choice in Settings > Sync (`o` in the terminal's `/resume`) on the computer whose chats are to be shown. There it can be
changed or taken back at any time, and what the other computer had kept to read is deleted there with the next word it hears.

## What another computer may do

"Read and answer": everything a phone may ([PHONE.md](PHONE.md#what-a-phone-may-do)), and undo a turn, put it back, edit an earlier message, look through the uncommitted changes and give a chat another name. "Only read" takes away
all that changes something.

What only the computer itself does with its own chats: Full access, trusting a folder or allowing its checks, commits and pull requests, worktrees, a terminal, the browser, settings, keys and signing in. The computer whose chat it is checks that, not the one
that asks (`link::may_pc`). A new chat starts only in a folder tazuna has worked in there.

A picture comes over when an answer shows it, or a message has it beside it. No other file does (`files::shows_all`).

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
| The relay | that two computers talk, when, how much, and both addresses | cut the connection |
| The sync server | that an account has so many computers | hide one from the other, or keep an old address. It cannot show a chat: the key was compared by you |
| The other computer | every chat on this one, and with "Read and answer" it works here as you do | **what you could do in a chat here.** Allow it only for a computer that is as safe as this one |

## Checks

All of them run on stand-ins and cost nothing:

| | |
| --- | --- |
| `cargo test pcs:: far:: line::` | the question and its number, what may be done, messages that wait, what is kept |
| `node bench/computers_check.mjs` | two computers with the real binary, end to end |
| `node bench/computers_relay.mjs` | the same through the real relay's worker, and with one that has none of its own |
| `node bench/computers_terminal.mjs` | two terminals with the real binary: asking, a chat, a question answered, stop, changes, rewind, a new one, the other computer gone |
| `node desktop/review/computers.mjs DIST` | two real windows in a browser, light and dark |
