# tazuna auth.md

For AI agents. Nothing on tazuna.fyi needs a credential, and an agent cannot register here: there is no registration endpoint, no OAuth server and no API key to ask for.

## What you can use as you are

- The website: <https://tazuna.fyi/>
- Its search: `GET https://tazuna.fyi/.well-known/search?q=memory` answers in Markdown. It is described in <https://tazuna.fyi/openapi.json> and listed in <https://tazuna.fyi/.well-known/api-catalog>.

Send no `Authorization` header with either.

## Accounts are for people

tazuna works without an account. Whoever wants one, at <https://app.tazuna.fyi/>, sees there what tazuna used on all their computers together. They make it and open it themselves, with a passkey in their browser; the page says whether new accounts are open.

- Registration methods for agents: none. No identity assertion (ID-JAG), no verified email, no anonymous registration.
- `/api/` on tazuna.fyi and app.tazuna.fyi is for tazuna's own programs. Do not try to register or sign in there.
- The records are sealed on the person's computers, and the server cannot read them. A credential for it would show you nothing.

If somebody asks you to link their computer: they send `/sync` in tazuna, or open Settings > Sync in the desktop app, and sign in with their passkey. Both sides then show a number of six digits. Leave it to them to compare and confirm it.

How it works: <https://github.com/suwandre/tazuna/blob/main/docs/SYNC.md>
