// The jobs of tasks.mjs with a real model, in the window as window.mjs built it:
//   PASS=CLAUDE_CODE_OAUTH_TOKEN MODEL=claude-opus-5-6 EFFORT=low node bench/browser/jobs.mjs [bookmarks order …]
// It costs what the model costs (Opus 5.6 low: about $0.06 a job). PASS: the variables a model's key is in, handed to the app by
// their names. Three at a time; what each did is in OUT (job-….log, jobs.jsonl).
import { spawn } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { TASKS } from "./tasks.mjs";
const exe = process.platform === "win32" ? ".exe" : "", shell = process.env.SHELL_TARGET ?? fileURLToPath(new URL("../../desktop/src-tauri/target", import.meta.url)), out = process.env.OUT ?? realpathSync(mkdtempSync(`${tmpdir()}/tazuna-jobs-`)); mkdirSync(out, { recursive: true });
const left = process.argv.slice(2).length ? process.argv.slice(2) : TASKS.map((t) => t.id); let bad = 0;
const one = (job) => new Promise((done) => { const app = `${shell}/debug/tazuna-job-${job}${exe}`; copyFileSync(`${shell}/debug/tazuna-desktop${exe}`, app); const p = spawn(process.execPath, [fileURLToPath(new URL("window/job.mjs", import.meta.url))], { env: { ...process.env, APP: app, OUT: out, JOB: job } }); let said = ""; for (const s of [p.stdout, p.stderr]) s.on("data", (d) => (said += d)); p.on("exit", () => { const l = said.split("\n").find((x) => /^(ok |BAD)/.test(x)) ?? `BAD ${job}: ${said.slice(-400)}`; if (l.startsWith("BAD")) bad++; console.log(l); done(); }); });
await Promise.all([0, 1, 2].map(async () => { while (left.length) await one(left.shift()); })); console.log(`${bad ? `${bad} not done` : "all done"} (${out})`); process.exit(bad ? 1 : 0);
