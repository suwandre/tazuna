// The window, started with a home of its own and asked over its stdin (src-tauri/src/probe.rs).
import { spawn, spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { delimiter, join } from "node:path";
import { createInterface } from "node:readline";

export const os = process.platform, out = process.env.OUT, home = process.env.AT_HOME ?? mkdtempSync(join(out, "home-")); mkdirSync(`${home}/.config/tazuna`, { recursive: true }); mkdirSync(`${home}/Downloads`, { recursive: true });
// (a claude that is signed out, as on a computer where nobody set it up: no check may reach the user's; jobs.mjs names what a
// real model needs from here, `PASS`)
const bin = `${home}/bin`; mkdirSync(bin, { recursive: true });
if (os !== "win32" && !process.env.PASS) { writeFileSync(`${bin}/claude`, `#!/bin/sh\ncase "$1" in --version|-v) echo "2.1.357 (Claude Code)";; auth) echo '{"loggedIn": false, "authMethod": "none", "apiProvider": "firstParty"}'; exit 1;; *) sleep 1; exit 1;; esac\n`); chmodSync(`${bin}/claude`, 0o755); }
const { PATH = process.env.Path, TMPDIR, USER, DISPLAY, DBUS_SESSION_BUS_ADDRESS, XDG_RUNTIME_DIR, LIBGL_ALWAYS_SOFTWARE, XAUTHORITY, PULSE_SERVER, GST_DEBUG } = process.env;
const env = { ...(os === "win32" ? process.env : { TMPDIR, USER, DISPLAY, DBUS_SESSION_BUS_ADDRESS, XDG_RUNTIME_DIR, LIBGL_ALWAYS_SOFTWARE, XAUTHORITY, PULSE_SERVER, GST_DEBUG, NO_AT_BRIDGE: "1", LANG: os === "linux" ? "C.UTF-8" : "en_US.UTF-8", SHELL: "/bin/sh" }), PATH: bin + delimiter + PATH, HOME: home, USERPROFILE: home, TAZUNA_TAILSCALE: "/bin/false", ...JSON.parse(process.env.MORE_ENV ?? "{}") };
for (const k of (process.env.PASS ?? "").split(",").filter(Boolean)) env[k] = process.env[k];
for (const k of Object.keys(env)) if (env[k] === undefined || (os === "win32" && k === "Path")) delete env[k];

const wait = new Map(); let p, err = "", n = 0, done = false, bad = 0;
export const events = [], later = (ms) => new Promise((r) => setTimeout(r, ms)), stderr = () => err;
const start = () => {
  p = spawn(process.env.APP, [], { env, stdio: ["pipe", "pipe", "pipe"] }); done = false;
  p.stderr.on("data", (d) => (err += d)); p.on("error", (e) => (err += e));
  p.on("exit", (code, signal) => { if (!done) { console.log("BAD the app ended by itself:", code, signal, err.slice(-1500)); process.exit(1); } });
  createInterface({ input: p.stdout }).on("line", (l) => { let m; try { m = JSON.parse(l); } catch { return; } if (m.id) { wait.get(m.id)?.(m); wait.delete(m.id); } else events.push({ ...m, came: Date.now() }); });
};
start(); export const pid = p.pid;
const send = (o, ms = 30000) => new Promise((r) => { const id = ++n; wait.set(id, r); p.stdin.write(JSON.stringify({ id, ...o }) + "\n"); setTimeout(() => { if (wait.delete(id)) r({ err: "(no answer)" }); }, ms); });

/** What the agent does on the page; what the window asks of it; a script in the page; one in the window; who has the keyboard. */
export const act = (what, o = {}) => send({ act: { do: what, ...o } }), win = (what, o = {}) => send({ win: { do: what, ...o } }), raw = (code, tid) => send({ raw: code, tid });
export const js = async (code, ms = 6000) => (await send({ js: `(() => { ${code} })()` }, ms)).ok, keys = async () => (await send({ keys: true })).ok;
export const page = () => events.filter((e) => e.event === "tazuna-browser").at(-1)?.is.page;
/** `f` until it is true, or `ms` are over. */
export const is = async (f, ms = 8000) => { for (const end = Date.now() + ms; Date.now() < end; await later(50)) if (await f()) return true; return false; };

const sh = (c, ...a) => spawnSync(c, a, { encoding: "utf8" }).stdout ?? "";
const corner = async () => { const g = sh("xwininfo", "-name", "tazuna"), at = (w) => +g.match(new RegExp(`Absolute upper-left ${w}:\\s+(-?\\d+)`))[1]; return [at("X"), at("Y")]; };
/** The user's own pointer and keys: a click at a point of the window, keys held together ("ctrl", "k"), a text. */
export const hand = {
  click: async (x, y) => { if (os === "win32") { const r = await send({ hand: { to: [x, y] } }); if (r.err) console.log("   hand:", r.err); } else { const o = await corner(); sh("xdotool", "mousemove", `${Math.round(o[0] + x)}`, `${Math.round(o[1] + y)}`); await later(100); sh("xdotool", "click", "1"); } await later(300); },
  keys: async (...k) => { if (os === "win32") await send({ hand: { keys: k } }); else sh("xdotool", "key", k.map((x) => ({ escape: "Escape", enter: "Return" })[x] ?? x).join("+")); await later(500); },
  type: async (text) => { if (os === "win32") await send({ hand: { text } }); else sh("xdotool", "type", "--delay", "20", text); await later(300); },
};
/** A picture: of the screen, on the Mac of the window (the page lies over it and is not in it). */
export const shot = async (name) => {
  const file = `${out}/${name}.${os === "darwin" ? "tiff" : "png"}`;
  if (os === "darwin") await send({ shot: file }); else if (os === "linux") sh("import", "-window", "root", file);
  else sh("powershell", "-NoProfile", "-Command", `Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object System.Drawing.Bitmap $b.Width,$b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('${file}')`);
  return file;
};

export const ok = (what, yes, got) => { if (!yes) bad++; console.log(`${yes ? "ok " : "BAD"} ${what}${yes ? "" : `: ${JSON.stringify(got)?.slice(0, 500)}`}`); };
// (on the Mac the checks run beside somebody's work: none of them may be heard, before a sound is played and at the end)
const silent = async () => { if (os !== "darwin") return; const r = (await send({ silent: true })).ok; if (!r?.length || r.some((n) => !(n & 1))) ok("nothing of the checks is heard on this Mac", false, r); };
export const end = async () => { await silent(); if (bad) { await shot(`wrong-${process.argv[1].split(/[\\/]/).pop().replace(".mjs", "")}`); console.log(err.slice(-600)); } done = true; p.stdin.end(); await later(300); p.kill("SIGKILL"); process.exit(bad ? 1 : 0); };
process.on("uncaughtException", async (e) => { bad++; console.log("BAD the check stopped:", e.stack?.split("\n").slice(0, 3).join(" ")); await end(); });

// (the first window of a computer that just started: a runner's Windows took more than 30 s once)
const up = async () => { const t = Date.now(), there = await is(() => js(`return document.querySelector("#root")?.childElementCount > 0`, 700), 60_000); if (Date.now() - t > 10_000) console.log(`   the window took ${Math.round((Date.now() - t) / 1000)} s`); if (!there) { ok("the window is there", false, err.slice(-400)); await end(); } await silent(); if (bad) await end(); };
await up();
/** Quit and started again, with the same home. */
export const again = async () => { done = true; const gone = new Promise((r) => p.on("exit", r)); p.stdin.end(); await Promise.race([gone, later(5000)]); events.length = 0; start(); await up(); };

/** `code` in the window until it gives something. */
export const until = async (code, ms = 9000) => { for (const over = Date.now() + ms; Date.now() < over; await later(120)) { const v = await js(code, 1500); if (v) return v; } return null; };
export const text = () => js(`return document.body.innerText`), press = (re, css = "button") => js(`const b = [...document.querySelectorAll(${JSON.stringify(css)})].find((b) => ${re}.test(b.innerText.trim()) || ${re}.test(b.getAttribute("aria-label") ?? "")); b?.click(); return !!b`);
// (`tid`: the project's conversation once it is there; the one before it may still have something to say)
export const inv = (cmd, o) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(o)}); return 1`), menu = (id) => inv("plugin:event|emit", { event: "menu", payload: id }), tid = (views = events.filter((e) => e.event === "view")) => (views.findLast((e) => /[\\/]shop$/.test(e.cwd)) ?? views.at(-1))?.tid;
export const BOX = `document.querySelector("[data-composer] textarea:not([aria-hidden])")`; const write = (into, kind, t) => `const b = ${into}; b.focus(); Object.getOwnPropertyDescriptor(${kind}.prototype, "value").set.call(b, ${JSON.stringify(t)}); b.dispatchEvent(new Event("input", { bubbles: true }));`;
/** A message sent; an address opened. */
// (not while the conversation's model is being set: the button is off until then)
export const say = async (t) => { await js(`${write(BOX, "HTMLTextAreaElement", t)} return 1`); await later(250); if (!(await until(`const b = document.querySelector("[data-composer] button[aria-label=Send]"); if (!b || b.disabled) return false; b.click(); return true`, 15000))) ok(`"${t}" can be sent`, false, await text()); };
export const go = (url) => js(`${write(`document.querySelector("[data-address]")`, "HTMLInputElement", url)} b.form.requestSubmit(); return 1`);
// (these go to a conversation by its row: with the sidebar that always shows them. The others have the slim one, as it comes)
const ROWS = /[\\/](branches|kept|far|afar)\.mjs$/.test(process.argv[1]) && !process.env.SLIM;
/** The window with one project, started anew; the project opened in it. */
export const project = async (dir) => {
  // (on the Mac the window before this one left where its notices were dragged to)
  await js(`localStorage.removeItem("tazuna.toast-offset"); localStorage.setItem("tazuna.setup", "1"); ${ROWS ? `localStorage.setItem("tazuna.sidebar", "full")` : `localStorage.removeItem("tazuna.sidebar")`}; localStorage.setItem("tazuna.projects", ${JSON.stringify(JSON.stringify([dir]))}); window.__old = true; setTimeout(() => location.reload(), 30); return 1`);
  await until(`return !window.__old && document.querySelector("#root")?.childElementCount > 0`, 15000); await later(1500);
  if (!(await is(() => !!tid(), 15000))) { ok("a conversation", false, await text()); await end(); }
};
export const opened = async (dir) => {
  const name = dir.split("/").pop();
  if (!(await until(`if (/What are we working on in ${name}/.test(document.body.innerText)) return true; [...document.querySelectorAll("button")].find((b) => /^${name}\\s*(~|[A-Z]:)/.test(b.innerText.trim()))?.click(); return false`, 15000))) { ok("in the project", false, await text()); await end(); }
  await later(900);
};
