# Your computers together

What tazuna used, on every computer you link, added up: in tazuna itself (Usage, and `/sync` in the terminal) and in the web app, app.tazuna.fyi. This page is how it works, what is sent, who is trusted
with what, and how to run a server of your own. New accounts are not open yet.

## Linking a computer

1. Send `/sync` (or Settings > Sync in the desktop app). It shows a code, and opens the web app with it when you say so.
2. The web app asks for your passkey, or makes an account with one. On a computer without your passkey, type the code on one that is signed in already, a phone included.
3. Both show a number of six digits. If it is the same, say so on both: `y` in the terminal, "It is the same" in the desktop app and in the browser.

The computer then sends what its run log holds so far, and from then on what is new: five minutes after a run at the latest while tazuna is open, and when it closes.

## What is sent

One row for each hour, model, provider and way of paying: cost, tokens (new input, written to the cache, read from it, output) and how many replies. The rows of one day (UTC) make one record, about 1 kB; a day that changed is sent
again. Beside that the computer's name, its system and tazuna's version, and where your other computers reach it (its Tailscale name or relay) with a public key, for [their chats](COMPUTERS.md). All of it is sealed before it leaves.

Never sent: what you asked, answers, folders, file names, API keys. Settings, automations and chats are not synced: a chat of another computer is shown from there, once you allowed it, and this server has no part in it.

A computer counts the runs of its own log. Runs that another computer wrote into it (a copied data folder; `meta.machine`) are left out.

Unlink a computer and link it again, and it sends everything once more under a new name. The web app then deletes the old copy: only when all of it is among the new one's numbers, to the last token.

## The parts

```
 tazuna on your Mac ──┐                                       ┌── the web app in your browser
                      ├── server (accounts/worker.js) ────────┤
 tazuna on your PC ───┘   sealed records, passkeys' public keys
```

- **tazuna** (`src/sync.rs`, `src/sync/`): adds the run log up, seals, sends, and keeps what the other computers sent in `sync/` in its private folder. Nothing of it runs while no computer is linked: one look at whether a file is there
  after each run. No tokens are spent on any of it.
- **The server** (`accounts/worker.js`, a Cloudflare Worker): one small database for each account. It has no email address, no name and no key that opens anything.
- **The web app** (`desktop/site/you/`, at `app.tazuna.fyi`): opens the records in your browser. The website for everybody, `tazuna.fyi`, is files alone at an address of its own (`accounts/page.jsonc`): a browser keeps the two apart, so
  a fault there cannot reach the key and the numbers kept here, and the server takes nothing from it.

## The keys

| | made by | who has it |
| --- | --- | --- |
| **K**, 32 random bytes: seals every record | your browser, with the account | your browser, and each linked computer (`sync/sync.json`) |
| your passkey | your device | your device. The server has its public half |
| the recovery key, six words | your browser, when you ask for one | you, on paper |
| a computer's signing key (ECDSA P-256) | the computer | the computer. The server has its public half, and each request is signed with it |

The server keeps K only locked: once for each passkey that can open it, and once for the recovery key.

- **By passkey**: the passkey gives a secret of its own besides signing you in (WebAuthn's PRF extension); HKDF makes a key of it that opens K. Apple's, Google's and Windows 11's passkeys do this, some password managers and Windows 10
  do not. There, signing in works and your six words open K, once in each browser.
- **By recovery key**: six words of 2,048 (66 bits), made slow to guess with PBKDF2 (600,000 rounds). It gives three keys: one that finds the account, one that proves you know the words, one that opens K. The words themselves
  are never sent.
- **Lost everything?** Make a new account and link your computers again. They still have their own numbers, and send them again.

Records are AES-256-GCM. Each is bound to its computer and its place, so the server cannot swap two or pass one off as another's. A record's name is an HMAC of computer and day, so the names say nothing; sizes are rounded up to 256 bytes.

## How linking is sealed

The same exchange as with a phone (`src/phone/seal.rs`, `desktop/phone/seal.ts`), the browser in the phone's part. The first four letters of the code find the computer at the server, all eight prove that you saw its screen, and
the number shows that nobody sits in between: the browser commits to its keys before it sees the computer's. Over that K goes to the computer. Only a signed-in browser that just used its passkey can add a computer.

**The number is what counts, on both sides.** The code only brings the two together: it is short, and a server that turned bad could work it out from what the browser says. What it cannot do is make both show one number, and neither side
goes on before somebody said there that it is the same. The browser gives K to nobody before that; the computer takes no K before that, so nobody can hand it a key of their own and read what it sends. A code answers six first words
at most and one whole one, then there is a new one, six in all: whoever sits in between has a few dozen guesses at one in a million.

It also protects you from a link somebody sends you: their code opens the same page, but your tazuna shows no number.

## Who is trusted with what

| | sees | could, if it turned against you |
| --- | --- | --- |
| The server | that an account has so many computers and passkeys, of which make each passkey is and when it was used last, when each computer sends, how much and for how many days, and the addresses they come from | hold numbers back, show older ones, or delete them; put a computer without numbers in your list. It cannot read, change or invent any |
| The web app's files | | **send your browser a changed page, and that page could read what you can read there** |
| A computer you unlinked | nothing new: the server refuses it, and tazuna on it deletes K and the others' numbers | keep what it had, if it was changed not to delete it. K stays the same for the account's life: to be rid of it, delete the account and make a new one |

The server and the web app's pages come from the same place, as with any web app. If you would rather not trust ours, run your own.

## What strangers can do

The server runs on a free plan, so it has to be hard to use up:

- An account takes a passkey and, until it is open to everyone (`OPEN`), an invitation: the word in the secret `INVITE`, brought as `/#invite/WORD`. There are at most `ACCOUNTS` of them, ten new ones a day from one address, and one
  that never linked a computer is deleted after a week.
- An account holds 20,000 records and 32 MB, writes 6,000 records a day, and gets four megabytes in one answer. A record is 32,000 letters at most: a day too large for that is sent with its sums and without its hours.
- Whoever asks is counted by address, a computer by its name too, and what is too long is not read to its end.

What is left is somebody with many addresses. When the plan's day is used up, only the accounts pause until midnight UTC: the pages themselves do not count, and tazuna sends what waited the next day. Cloudflare can stop such a flood
before it reaches the server: in the dashboard under Security, a rate limiting rule for `/api/*`.

The computer does not trust the server either: an answer over 8 MB or of more than 10,000 parts is not read, no more than 40 computers are taken from one, and its texts are shown without control characters.

## A server of your own

It runs on Cloudflare's free plan (100,000 requests a day; a computer in use all day makes about a hundred).

```sh
cd accounts && npm install
npx wrangler login
npm run deploy      # builds the app's pages too
```

`wrangler.jsonc` says at which address (`routes`, `RP`, `ORIGINS`; the three routes at `tazuna.fyi` are ours alone), and how many accounts there may be (`ACCOUNTS`). Choose a long random word and give it as `npx wrangler secret put INVITE`, then make your account at
`https://your.address/#invite/WORD`. After that start tazuna once with `TAZUNA_SYNC=https://your.address` and link: it stays with the server it was linked at.

**Another address later.** Passkeys belong to `RP` and to every address under it: made for `tazuna.fyi`, they work at `app.tazuna.fyi`. Anywhere else the old one can vouch for the new one (`ORIGINS`, given out at `/.well-known/webauthn`), which Chrome and Safari follow; `RP` stays the old one. The recovery key
opens the account at any address.

## Between them

`POST /api/…`, JSON both ways. The page's requests carry its session (a cookie no script can read, 30 days) and are only taken from `ORIGINS`.

| | |
| --- | --- |
| `ask` | a challenge, good once and for five minutes; with `new` (and `invite`), the account's future name too |
| `make`, `open`, `words` | an account made with a passkey; signed in with one; signed in with the recovery key |
| `all` | the records since a number, the computers, the passkeys |
| `sure` | the passkey once more. The next five minutes these are allowed: `computer`, `passkey`, `unpasskey`, `recovery`, `erase` |
| `unlink`, `forget`, `leave` | a computer sends no more; an unlinked one's records are deleted; signed out |
| `sync` | a computer's: puts records, gets the others'. Signed: `X-Tazuna: ACCOUNT.COMPUTER.MILLISECONDS.SIGNATURE` over the address, those and the body's hash. Each time is taken once |
| `GET link?p=ABCD` | a WebSocket to the other side of a code, `as=computer` or `as=page`. A computer hears `{"t":"closed"}` first where new accounts are not open |

## Checks

All of them run here and cost nothing:

| | |
| --- | --- |
| `cargo test sync::` | the sums against the usage page's, the seal, what a refused or unlinked computer does |
| `node bench/sync_units.mjs` | what the server lets strangers do and how much, on a stand-in runtime; when the page deletes an old copy |
| `node desktop/review/sync.mjs` | two computers (one as the desktop app runs tazuna, one in a terminal), the real worker, and browsers with passkeys of their own, end to end; then how the pages look, in Chromium and WebKit |
| `ONLY=sync,synced node desktop/review/settings.cjs URL` | Settings > Sync and the usage page in the desktop app |
