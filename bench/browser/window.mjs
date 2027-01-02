// The browser of the desktop app, checked in the real window with the real page of the system (WebKit, WebKitGTK, Edge's):
//   node bench/browser/window.mjs [page panel task sound hear ears made branches kept chats far afar hand keep stay real size speed; weight by hand]
// builds the core and the window (feature `probe`: src-tauri/src/probe.rs), serves a small site and a stand-in model, and runs
// the checks, each with a window and a home of its own. No model is asked, nothing leaves the computer. `BUILT=1`: as built
// before. Linux wants a screen and a session: `xvfb-run -s "-screen 0 1440x900x24" dbus-run-session -- node …`, with a window
// manager on it, and xdotool for `real`. On the Mac the window is not in sight, and `real` (it would take the user's pointer) and
// `size` are left out.
import { spawn, spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { serve } from "./window/servers.mjs";

const here = fileURLToPath(new URL(".", import.meta.url)), root = fileURLToPath(new URL("../..", import.meta.url)), win = process.platform === "win32", exe = win ? ".exe" : "";
// (those with the keyboard are alone on the screen: one window has it)
const ALL = ["page", "panel", "task", "sound", "hear", "ears", "made", "branches", "kept", "chats", "far", "afar", "keep", "stay", "speed"], ALONE = ["hand", ...(process.platform === "darwin" ? [] : ["real", "size"])];
const asked = process.argv.slice(2), names = asked.length ? asked : [...ALL, ...ALONE];
const run = (what, args, o = {}) => { const r = spawnSync(what, args, { cwd: root, stdio: "inherit", ...o }); if (r.status) { console.log(`${what} ${args.join(" ")}: ${r.status ?? r.error}`); process.exit(1); } };

const core = process.env.CORE_TARGET ?? `${root}target`, shell = process.env.SHELL_TARGET ?? `${root}desktop/src-tauri/target`;
if (!process.env.BUILT) {
  run("cargo", ["build"], { env: { ...process.env, CARGO_TARGET_DIR: core } });
  run(win ? "npm.cmd" : "npm", ["run", "build"], { cwd: `${root}desktop`, shell: win });
  const host = spawnSync("rustc", ["-vV"]).stdout.toString().match(/host: (\S+)/)[1]; mkdirSync(`${root}desktop/src-tauri/binaries`, { recursive: true }); copyFileSync(`${core}/debug/tazuna${exe}`, `${root}desktop/src-tauri/binaries/tazuna-${host}${exe}`);
  const conf = { identifier: "dev.tazuna.probe", app: { windows: [{ label: "main", title: "tazuna", width: 1440, height: 900, ...(process.platform === "darwin" ? { visible: false, focus: false } : {}) }] } };
  run("cargo", ["build", "--features", "probe"], { cwd: `${root}desktop/src-tauri`, env: { ...process.env, CARGO_TARGET_DIR: shell, TAURI_CONFIG: JSON.stringify(conf) } });
}
const out = process.env.OUT ?? realpathSync(mkdtempSync(`${tmpdir()}/tazuna-window-`)); mkdirSync(out, { recursive: true });
const servers = await serve(`${out}/model.log`);

copyFileSync(`${core}/debug/tazuna${exe}`, `${shell}/debug/tazuna${exe}`);
// (a name of its own for each: what WebKit keeps on the Mac is kept by the program's name)
const one = (name) => new Promise((done) => {
  const app = `${shell}/debug/tazuna-check-${name}${exe}`; copyFileSync(`${shell}/debug/tazuna-desktop${exe}`, app);
  let said = ""; const from = Date.now(), p = spawn(process.execPath, [`${here}window/${name}.mjs`], { env: { ...process.env, APP: app, OUT: out, ...(name === "weight" ? { KITS: spawnSync("sh", ["-c", "ps -axo pid=,comm= | grep com.apple.WebKit. | awk '{print $1}'"]).stdout.toString().trim().replace(/\s+/g, ",") } : {}) } }), over = setTimeout(() => { said += "BAD not done in four minutes\n"; p.kill(); }, 240_000);
  for (const s of [p.stdout, p.stderr]) s.on("data", (d) => (said += d));
  p.on("exit", (code) => { clearTimeout(over); const lines = said.trimEnd().split("\n"), good = lines.filter((l) => l.startsWith("ok ")).length, bad = lines.filter((l) => l.startsWith("BAD")).length + (code && !/^BAD/m.test(said) ? 1 : 0); console.log(`== ${name}: ${good} right, ${bad} wrong, ${Math.round((Date.now() - from) / 1000)} s`); const show = process.env.ALL || bad ? lines : lines.filter((l) => !l.startsWith("ok ")); if (show.join("")) console.log(show.join("\n").slice(0, 6000)); done(bad); });
});
let bad = 0; const alone = names.filter((n) => ALONE.includes(n)), rest = names.filter((n) => !ALONE.includes(n));
if (process.env.ONE_BY_ONE) for (const n of rest) bad += await one(n); else bad += (await Promise.all(rest.map(one))).reduce((a, b) => a + b, 0);
for (const n of alone) bad += await one(n);
// (a window that is killed takes its core with it: its input ends)
const left = () => (win ? spawnSync("powershell", ["-NoProfile", "-Command", "Get-CimInstance Win32_Process | % { \"$($_.ProcessId) $($_.ExecutablePath) $($_.CommandLine)\" }"]) : spawnSync("ps", ["-axo", "pid=,command="])).stdout.toString().split(/\r?\n/).filter((l) => l.replaceAll("\\", "/").includes(`${shell.replaceAll("\\", "/")}/debug/tazuna`));
let still = []; for (const end = Date.now() + 6000; (still = left()).length && Date.now() < end;) await new Promise((r) => setTimeout(r, 300));
if (still.length) { bad++; console.log(`BAD left running: ${still.join(" | ").slice(0, 900)}`); for (const l of still) try { process.kill(+l.trim().split(" ")[0]); } catch { /* gone */ } }
servers.close(); console.log(bad ? `${bad} wrong` : `all right (${out})`); process.exit(bad ? 1 : 0);
