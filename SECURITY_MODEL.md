# tazuna — security model

What tazuna defends, against whom, and what is out of scope. Written for security scans and reviewers (2026-11-23), from the code and the owner's answers. There is no separate infrastructure repository: the one server is a relay for phones (`relay/worker.js`, on Cloudflare; no tazuna connects to it unless it is told to, and the author's serves the author's computers alone), and the release pipeline is `.github/workflows/`, both in this repo. Edit it as the design changes.

## System overview and trust boundaries
tazuna is a local coding agent. A Rust CLI (`src/`) drives either the official `claude` CLI (`src/live.rs`) or tazuna's own agent loop against OpenAI-compatible providers (`src/engine.rs`). The Tauri desktop app (`desktop/`) runs the same binary as a sidecar (`tazuna app-server`, JSON lines over stdin/stdout, `src/main.rs`).

Trust boundaries:
1. **Model / content → agent actions**: everything the model reads (repo files, tool and web output, MCP results) is untrusted and can steer the commands the agent runs.
2. **Project folder → rest of the machine**: agent commands should stay in the project unless the user approves (permission modes `ask`/`edits`/`auto`/`full`).
3. **Repository config → code execution**: a cloned repo's hooks, skills, commands and MCP servers run only after the user trusts the folder. In a folder tazuna has not worked in, its own checks (type check, tests) wait for a smaller yes, and git is off where the repository's settings start programs (`src/trust.rs`: `enter`, `hold`). `--run` counts as the user's own checkout.
4. **Desktop window ↔ plugins/panels**: panels run in a sandboxed frame (`tzwidget:`), plugins run in the window only when enabled (`tzplugin:`).
5. **Network → updates/installs**: releases from GitHub replace the binary (`tazuna upgrade`, `install.sh`, `install.ps1`, desktop updater).
6. **Phone ↔ computer** (off until a phone is set up): a paired phone can read the conversations and write in them, so it can make the agent act within the permission mode. What is between the two (the relay, any network) is untrusted; the site
   that serves the phone's page is trusted with the page ([docs/PHONE.md](docs/PHONE.md#who-is-trusted-with-what)).
7. **Linked computers ↔ the accounts' server** (off until a computer is linked with `/sync`): the server and any network are untrusted with the numbers, which are sealed for the account's own computers and browsers; the web app's pages are trusted
   with the page it serves ([docs/SYNC.md](docs/SYNC.md#who-is-trusted-with-what)).

## Components
| Component | Code |
|---|---|
| Agent core | `src/main.rs`, `src/live.rs`, `src/engine.rs`, `src/session.rs`, `src/looprun.rs`, `src/route.rs`, `src/ui/`, other `src/*.rs` not listed below |
| Command guards | `src/risky.rs`, `src/sandbox.rs`, `src/review.rs`, `src/verify.rs`, `src/worktree.rs` |
| Repo trust & extensions | `src/trust.rs`, `src/hooks.rs`, `src/mcpc.rs` (user MCP servers, `mcp-proxy`), skills/commands loading |
| MCP tool server | `src/mcp.rs` (`tazuna mcp`: bash/read/write/edit) |
| Credentials & sign-in | `src/oauth.rs`, `src/models.rs` (keys.json), `src/accounts.rs`, MCP OAuth in `src/mcpc.rs`, `src/platform.rs` private files |
| Desktop | `desktop/src-tauri/` (Tauri commands, URI schemes, CSP, updater), `desktop/src/` (React UI, `lib/plugins.ts`, `lib/widgets.ts`) |
| Phone | `src/phone.rs`, `src/phone/` (host, pairing and sealing, relay client, Tailscale, notifications), `src/ui/phone.rs`, `desktop/phone/` (the page and its service worker), `relay/` (the Cloudflare Worker) |
| Sync | `src/sync.rs`, `src/sync/` (sums, sealing, linking), `src/ui/sync.rs`, `desktop/site/you/` (the signed-in pages), `accounts/` (the Cloudflare Worker) |
| Release & update | `src/versions.rs` (`upgrade_cli`), `install.sh`, `install.ps1`, `release.sh`, `.github/workflows/` |
| Bench tooling | `bench/` (benchmark harness scripts run by the owner with provider keys) |

## Entry points and who can reach them
- Repo content the agent reads (any repository a user opens; anyone who can get a file, issue text or web page in front of the agent).
- Repo config files: `.claude/`, tazuna project settings, `.mcp.json`-style servers, skills/commands — gated by the trust prompt.
- `~/.config/tazuna/mcp.json` remote MCP servers (their responses and OAuth endpoints).
- Provider API responses (own loop) and the `claude` CLI stream.
- Desktop: Tauri commands from the window, `tzplugin:` / `tzwidget:` schemes, plugins in `~/.config/tazuna/desktop/plugins/`, agent-written plugins (creator mode, dry run first).
- `app-server` stdin protocol (local parent process only).
- The phone host, only once a phone is set up: a port on 127.0.0.1 for the running tazunas (any local process can open it; both sides prove they can read a private file first), a port on 127.0.0.1 that `tailscale serve` hands on to the user's devices, and only where a relay is set (`tazuna phone relay`) a connection out to that.
- A relay: with `ROOMS` set it turns every other computer's room away. Without, anybody on the internet can open a phone's connection to a room whose name they know, or ask for the room of a typed code's first four characters.
- The accounts' server: anybody on the internet can ask for a challenge, try a passkey or a recovery key, and open the page's side of a typed code only when signed in.
- GitHub releases / `latest.json` (updates), `install.sh` piped from raw.githubusercontent.com.

## Assets (owner: all equally important)
- Provider API keys and OAuth logins: `~/.config/tazuna/keys.json`, `logins/*.json`, `mcp-auth/*.json` (0600).
- The user's machine outside the project (files, credential stores, other repos).
- Release signing: updater key `TAURI_SIGNING_PRIVATE_KEY`, macOS certificate secrets, GitHub token in CI.
- The phones' and the computer's pairing keys: `phone/phone.json` in the data folder (0600); the phone's in its browser, not exportable.
- The account's key and the computer's signing key: `sync/sync.json` in the data folder (0600); in the browser not exportable, but for one whose passkey cannot give it back. The other computers' numbers: `sync/others.json`.
- The user's project code and git history (no unapproved destructive git ops, no exfiltration).

## Attacker profiles (owner's answers)
- **Users**: today only the owner, but the repo is public and anyone can install it — treat users as the general public (owner, 2026-11-23).
- The owner said all of these matter (2026-11-23):
  - Malicious repository content / prompt injection steering the agent.
  - Malicious or compromised MCP servers and desktop plugins.
  - Supply chain: releases, install scripts, auto-update, CI secrets.
  - Other local users or processes on the same machine.

## Existing controls
- Trust prompt per repo before its hooks/skills/commands/MCP servers run (`src/trust.rs`); hooks live only in the user's config (`src/hooks.rs`). In a new folder nothing of the project's runs by itself, in any mode but `full`; checked with the real binary and traps that are sprung first (`bench/trust_check.mjs`).
- The agent's browser (`src/browse.rs`): each site is asked about once, by the name the page itself will have (other alphabets as `xn--…`). A press, or a key, that sends, buys, deletes or gives access is asked about; one yes is for one press and the site's own question after it. A file is fetched only from a site that is allowed. With `full`, signing in alone is left to the user.
- `fetch` reaches public addresses alone, each redirect checked (`public_only` in `src/mcp.rs`). A page it cannot read goes by its address to Firecrawl (`src/firecrawl.rs`), but not before the user has been told of it and said OK, once, in every mode; a run that nobody watches has no way to ask and sends nothing until then (`told`; checked end to end with the real binary, `bench/notice_check.mjs`). Never one that `fetch` refused, that holds a login or looks like a secret or a private link, or that is on Jira, Confluence, Slack, SharePoint, OneDrive, Google Docs or Drive (`may_send`). It cannot tell that another site is private: the address of a company's own page that is reachable from the internet goes there when that page turns tazuna away or is empty without a browser. It is never asked behind a proxy, whose blocks it would get around. What comes back is marked as data like any page.
- Calls that carry a key follow no redirect to another address (`src/engine.rs`, `src/models.rs`, `src/mcpc.rs`).
- `auto` mode asks before risky commands via a lexical parse (`src/risky.rs`; documented gaps: symlinks, aliases, scripts the agent wrote, PowerShell). It also asks, each time, before a command or an edit changes `~/.ssh`, tazuna's hooks file or a repository's Git hooks (`kept` there; links are followed). Anything else outside the project it writes without a question (owner, 2026-11-24 and 2026-12-28): a shell profile for one, or a file that a program writes without its command naming it.
- An automation's run has nobody to ask, so every tool call but in `all` goes to one judge (`alone_refuses` in `src/live.rs`), whatever a project's own Claude settings allow. `read`, the default: only commands known to change nothing (`src/risky/reads.rs`), no edits, of connected services only what says it reads. `copy` and `folder`: nothing written outside the folder but temporary folders. It is no sandbox: a test or script runs with the user's rights, and in `copy` and `folder` connected services can be written to. When the agent wants to set one up, start or change one, tazuna asks the user first, in `auto` too.
- Review mode on macOS runs commands in a Seatbelt sandbox: no network, writes only to project/temp, no credential stores, no writes to `.git` or run-later files, also not by moving in a folder made ready elsewhere, secret env vars unset (`src/sandbox.rs`).
- Credential files written 0600 via create-new + rename (`src/platform.rs`); OAuth tokens never put in the environment; MCP OAuth uses PKCE and binds tokens to server URL.
- Desktop CSP restricts scripts to `self` + `tzplugin:`; panels sandboxed without same origin; plugin code only served while the exact enabled code matches (SHA-256); dry run before enabling agent-written plugins. An enabled plugin can do whatever the window can ([docs/PLUGINS.md](docs/PLUGINS.md)).
- Phone: everything between phone and computer is sealed end to end (`src/phone/seal.rs`: ECDSA P-256 identities, fresh ECDH for each connection, AES-256-GCM with counters). Pairing takes a secret from the screen, a commitment and a number compared by the user; a code answers six first words and lives ten minutes. The computer checks what a phone may do (`link::may`): no Full access, no trust, no settings, no
  folder tazuna has not worked in. A removed phone is cut off at once. The relay proves a room's owner by its key and limits connections, first words, codes and lookups for each address (IPv6: each /64). Notifications go only to the browsers' four known push services, sealed (RFC 8291). Reviewed by an independent agent on 2026-12-24: eleven findings, ten fixed; the eleventh, that the relay's site serves the page, is closed for Tailscale (the page is in the installed tazuna) and open for the relay (below).
- Releases are signed (minisign, the key in `tauri.conf.json` and `src/versions.rs`) for their file and version, in a CI job that runs nothing of a dependency but the signer (`.github/workflows/sign.yml`). The desktop's updater and, from 0.23.0, `tazuna upgrade` install nothing else. CI actions pinned by commit in places.

## Out of scope / accepted risk (owner)
- Nothing ruled out: everything, including `bench/`, `full` permission mode, Linux/Windows lacking the review sandbox, and the opt-in sign-ins using another app's OAuth identity, is in scope (owner, 2026-11-23).

## Open questions
- Phone through a relay (none is set in tazuna as it comes, since 2026-12-25): whoever runs its site could serve a changed page, which would then have what the phone has. It is said in Settings and in docs/PHONE.md, with Tailscale or a relay of one's own as the way around it. For the owner to accept or not (2026-12-24).
- `install.sh`/`install.ps1`: the first install rests on HTTPS from GitHub alone, there being nothing on the computer yet to check a signature with. (`tazuna upgrade` checks one.)
- Which provider endpoints are reachable over plain HTTP (e.g. local OmniRoute at `localhost:20128`) and whether any other local process can intercept keys sent there.
