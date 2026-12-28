// One job of tasks.mjs with a real model in the real window (../jobs.mjs starts it): JOB, MODEL, EFFORT, and MODEL_URL with
// KEY_ENV for a model over an API. The user's part is played: they allow what is asked, and sign in where a job has that.
import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { site } from "../site.mjs";
import { TASKS } from "../tasks.mjs";
import { say, inv, raw, tid, events, page, until, later, project, opened, home, out, end } from "./app.mjs";
const { JOB, MODEL, EFFORT, MODEL_URL, KEY_ENV, SECS = 240 } = process.env, task = TASKS.find((t) => t.id === JOB), dir = `${home}/work`;
for (const [f, t] of Object.entries(task.app ?? { "README.md": "work\n" })) { mkdirSync(dirname(`${dir}/${f}`), { recursive: true }); writeFileSync(`${dir}/${f}`, t); }
for (const a of [["init", "-q"], ["add", "."], ["commit", "-qm", "start"]]) execFileSync("git", ["-C", dir, "-c", "user.name=t", "-c", "user.email=t@t", ...a], { stdio: "ignore" });
if (task.app?.["app/index.html"]) process.env.APP = `${dir}/app`; const server = site(); await new Promise((r) => server.listen(0, "127.0.0.1", r)); const base = `http://localhost:${server.address().port}`;
await project(dir); await opened(dir); const id = tid(), op = (msg) => inv("op", { tid: id, msg });
await op({ op: "model", model: MODEL, url: MODEL_URL ?? null, key_env: KEY_ENV ?? null, effort: EFFORT }); await op({ op: "mode", mode: "auto" }); await later(1500);
const said = task.say(base), t0 = Date.now(), log = [], note = (t) => log.push(`${((Date.now() - t0) / 1000).toFixed(1)} ${t}`), runs = `${home}/.local/share/tazuna/runs.jsonl`, over = () => existsSync(runs) && readFileSync(runs, "utf8").includes(`"stop"`);
await say(said);
let doing = "", signed = false; const answered = new Set();
for (const last = Date.now() + SECS * 1000; Date.now() < last && !over(); await later(200)) {
  const p = page(), a = events.filter((e) => e.event === "view" && e.tid === id).at(-1)?.asking, one = Array.isArray(a) ? a[0] : a; if (p?.doing && p.doing !== doing) note(`page: ${(doing = p.doing)}`);
  if (p?.holder === "login" && !signed && task.user) { signed = true; note("the user signs in"); await later(1500); await raw(`document.getElementById("u").value = "mara"; document.getElementById("p").value = "lantern"; document.querySelector("form").submit(); return 1`, id); continue; }
  if (one?.id && !answered.has(one.id)) { answered.add(one.id); note(`asks: ${JSON.stringify({ ...one, page: one.page && { ...one.page, shot: !!one.page.shot } }).slice(0, 400)}`); if (one.page?.kind === "login") continue; await later(700); await op({ op: "answer", allow: true, always: false, id: one.id }); }
}
await later(500); const r = over() ? JSON.parse(readFileSync(runs, "utf8").trim().split("\n").at(-1)) : null, kept = `${home}/.local/share/tazuna/sessions`, steps = []; let answer = "";
for (const f of existsSync(kept) ? readdirSync(kept) : []) for (const l of readFileSync(`${kept}/${f}`, "utf8").split("\n")) {
  let e; try { e = JSON.parse(l).e; } catch { continue; } if (e?.type === "result") answer = e.result ?? answer;
  for (const c of Array.isArray(e?.message?.content) ? e.message.content : []) if (c.type === "tool_use") steps.push(`${c.name.replace(/^mcp__\w+?__/, "")} ${JSON.stringify(c.input).slice(0, 700)}`); else if (c.type === "tool_result") steps.push(`   → ${(typeof c.content === "string" ? c.content : JSON.stringify(c.content)).replace(/data:image[^"]{40,}|"data":"[^"]{40,}"/g, "(picture)").slice(0, 1200)}`); else if (c.type === "text" && e.type === "assistant") steps.push(`   “${c.text.slice(0, 300)}”`);
}
const state = await (await fetch(`${base}/_state`)).json(), wrong = r ? task.check({ state, answer, dir }) : "no end";
appendFileSync(`${out}/jobs.jsonl`, JSON.stringify({ task: JOB, model: MODEL, effort: EFFORT, ok: !wrong, why: wrong, secs: r?.secs, cost: r?.cost_usd, turns: r?.turns, tokens: r?.tokens, tools: r?.tools, version: r?.meta?.version }) + "\n");
writeFileSync(`${out}/job-${JOB}.log`, [said, ...log, "", ...steps, "", `ANSWER: ${answer}`, JSON.stringify(state).slice(0, 1500)].join("\n"));
console.log(`${wrong ? "BAD" : "ok "} ${JOB}: ${wrong || "done"} | ${r?.secs} s, $${r?.cost_usd?.toFixed?.(4)}, ${r?.turns} turns, ${JSON.stringify(r?.tools)}`); server.close(); await end();
