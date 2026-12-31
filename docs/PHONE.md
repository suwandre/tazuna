# tazuna on your phone

The conversations on your computer, live on your phone, from any network. Everything still runs on the computer: the phone shows it, answers questions and sends messages.
How to set it up is in the [guide](GUIDE.md#on-your-phone); this page is how it works, what is trusted, and how to run a relay of your own.

## The parts

```
 tazuna (window or terminal) ─┐                        ┌─ your Tailscale ──────────┐
 tazuna (window or terminal) ─┼─ host, on 127.0.0.1 ───┤                           ├─ the page on your phone
 automations ─────────────────┘                        └─ or: a relay you set ─────┘
```

- **The host** (`src/phone/host.rs`) is one small process per computer. It starts when a phone is set up or being paired, or when another computer of yours is linked ([COMPUTERS.md](COMPUTERS.md)), and ends a minute after the last tazuna
  and the last phone are gone, unless "Reachable while tazuna is closed" is on. It holds the paired phones and nothing else has their keys.
- **Each running tazuna** has a line to it on 127.0.0.1 (`src/phone/link.rs`): one short line about how its conversation stands, and the whole view only while a phone looks at it.
  Without a phone there is no connection and no thread, only a look once a second whether a file is there.
- **The page** (`desktop/phone/`) is built from the window's own parts, so a conversation reads the same. It gets what changed, not the whole again (`src/phone/view.rs`); a step's output, older
  messages and pictures come when you ask for them or come near them.
- **Tailscale** is how a phone comes here: `tailscale serve` hands what comes to your computer's name in your own private network on to the host, on port 7443. The page comes from the computer too, so nothing of ours is in
  between. The first time, Tailscale gets a certificate for the computer, about 15 seconds; the code is shown once it is there. What is still missing before that is shown as steps, and looked for again every 4 seconds.
- **A relay** (`relay/worker.js`, a Cloudflare Worker) is the other way, for a phone without Tailscale: both connect out to it, since neither can be reached from outside. It hands on what comes and keeps no log. It stores one thing,
  for ten minutes: which computer a typed code belongs to. No relay is set in tazuna as it comes. `phone.tazuna.fyi` is the one of tazuna's author and serves their computers alone for now; [run your own](#a-relay-of-your-own).

Nothing here goes to a model, and no token is spent on it. A message from the phone is the same as one typed at the computer.

## What a phone may do

Read the conversations, send messages (with pictures and files), stop a reply, try again, answer questions, change the model and effort, and choose the permission mode: Ask, Edits, Auto, Review or Plan. Start a new conversation, in a folder
tazuna has worked in. It may not choose Full access, trust a folder, change settings, sign in or close a tazuna; the computer checks that, not the page (`link::may`). "Only read" in Settings takes the rest away.

## How it is sealed

- Both sides have a signing key (ECDSA P-256). The phone's is made in its browser and cannot be exported from there; the computer's is in `phone/phone.json` in tazuna's private folder.
- Each connection makes fresh keys (ECDH P-256, HKDF), so a key that leaks later opens nothing recorded before. Every packet is AES-256-GCM with a counter: none can be read, changed, repeated or left out unnoticed.
- Sizes are rounded up to 256 bytes, so that how long a packet is says little about its words.
- **Pairing**: the code is good for ten minutes and one phone, and it ends after six first words that did not fit. Both screens then show a number of six digits. The phone commits to its keys before it sees the computer's, so whoever sits in
  between has one guess in a million. Nothing is allowed until you say at the computer that the numbers are the same.
- **Notifications** go from the computer straight to the push service of the phone's browser (Apple's, Google's, Mozilla's or Microsoft's), sealed for that browser. The service sees that something came, not what.
- The code for it is `src/phone/seal.rs` and `desktop/phone/seal.ts`, on `ring` and the browser's own WebCrypto.

## Who is trusted with what

| | sees | could, if it turned against you |
| --- | --- | --- |
| The relay, as it passes things on | that a computer and a phone talk, when, how much, and both addresses | cut the connection. It cannot read or change what passes |
| The site the page comes from | that a phone opened it | **send your phone a changed page, and that page could read and send whatever the phone can** |
| The push service | that this computer told that phone something | hold it back |
| Your Tailscale network | the devices in it are yours | |

The relay and the site are the same server. So with a relay you trust whoever runs it with the page, as with any web app. With Tailscale the page is in the tazuna you installed, and the phone gets it from your computer. A phone that
was connected through a relay keeps the relay's page until you connect it anew: remove it, and scan the new code.

`tailscale serve` gets a certificate for your computer's name, and certificates are listed in public logs: the name (`studio.your-net.ts.net`) can be found there, not what runs on it.

A build from source has the page only with `npm --prefix desktop ci && npm --prefix desktop run phone && cargo build --release --features page`; without, the page comes from the relay's site, and where no relay is set Settings says that there is none.

## A relay of your own

It runs on Cloudflare's free plan (100,000 requests a day).

```sh
cd relay && npm install
npx wrangler login
npm run deploy      # builds the phone's page too, and prints the address
```

Then tell tazuna, on each computer:

```sh
tazuna phone relay https://tazuna-phone.YOUR-NAME.workers.dev      # tazuna phone relay off: none again
```

It says the name this computer has at the relay. To let the relay serve your own computers alone, give it their names, with spaces between them: `npx wrangler secret put ROOMS`. Others are turned away. `/phone` then has the choice between the two ways.

Phones connected before have to be connected again. `npm run dev` runs it on this computer alone, for trying.

What strangers can do there is limited: eight phones for a computer at once; when all places are taken, one that has said nothing to the computer for 20 seconds makes room; the first words are 4 kB at most; ten typed codes, six shown codes and 120 connections a minute for each address.

## The page on the phone

A newer page is looked for when it is opened, whenever you come back to it, and when the computer is reached again, as after an update of tazuna. It takes the old one's place where you were: at once while you have not touched anything, else the
next time you come back; not while a picture is held.

On an iPhone's Home Screen the page begins below the clock (`apple-mobile-web-app-status-bar-style` is `default`). iOS reads that once, from the page as it stands in Safari when it is added, and the icon keeps it for good. A page Safari had kept from The icon itself is in the page too (`icon` in `desktop/phone/vite.config.ts`): Safari opens a page it kept while the computer can't be reached, could not fetch the icon then, and put a grey "T" on the Home Screen.
before would give its old setting and its old code, so the page there makes way for a newer one, and begins again for the code of a link opened later (`putsOn` in `desktop/phone/pair.tsx`).

iOS 26 and later lays a blur over the clock and 40 points below it, a screen's title too. Three things were found in Apple's simulator (iOS 27.3), where the blur is a view of its own, 102 points high, that a UI test can list:

| | blur |
| --- | --- |
| begins below the clock, a bar of one color fixed to the top edge (`Edge` in `desktop/phone/bits.tsx`) | off: at the start, with the keyboard, after it, in light and dark, behind a sheet |
| begins below the clock, nothing fixed to the top edge | on |
| begins under the clock (`black-translucent`) | on, with a bar or without |

iOS paints the strip
under the clock in the bar's color and follows it, so the bar goes darker with the page when a sheet opens. The simulator draws the blur weaker than a phone does below the clock: ask for the view, not for how a picture looks.

## Offline messages and review

The Outbox keeps each message and its attachments for the computer that was selected when you sent it. Switch back to that computer to deliver it, or use **Take back** before it goes. If it may have arrived but the connection broke before the computer confirmed it, the Outbox says so and retries on that computer alone. Items from older pages without a known destination can be recovered as drafts; they are never sent on their own.

**Review all uncommitted changes** opens the whole repository diff, not just files touched in the chat. The last review opened on each computer can be read offline if it fit in the phone's storage. Kept notes and unfinished note edits stay on the phone until sent or removed.

## What it costs

On an M-series Mac, release build: the host holds 2.5 MB of memory and uses 0.2 ms of CPU a second with a phone looking on, and none that can be measured without one. A window or terminal is unchanged at 27 MB, and
takes 1.0 to 1.5 ms of CPU a second. The page is 80 kB to load, and 173 kB of fonts once; it opens without a network after that. Mermaid (300 kB) comes with the first diagram, and only from the relay's site: through Tailscale
a diagram is shown as its source.

## Checks

All of them run on stand-ins and cost nothing:

| | |
| --- | --- |
| `cargo test phone::` | the seal, pairing, what a phone may do, notifications, files |
| `node bench/phone_check.mjs` | a window, the host and a phone, end to end |
| `node bench/phone_terminal.mjs` | the same with the terminal and its `/phone` |
| `node bench/relay_check.mjs` | through the real worker, and through Tailscale's stand-in. `SLEEP=1`: also a relay that slept |
| `node bench/relay_units.mjs` | what the relay lets strangers do |
| `node desktop/review/phone.mjs` | the page on an iPhone and an Android phone. `PAGE=1`: the page from the binary |
| `node desktop/review/phone-outbox.mjs` | two paired computers, offline delivery and uploads, review notes, keyboard focus and live permissions; requires the built-in page. `ENGINE=chromium` checks Android |
