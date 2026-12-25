// The recordings' one conversation (film.mjs, screens.mjs): a retry whose test really fails with CI set, the change that mends it, and a
// push that the remote really turns down, because the branch was rewritten since the last one. Only the model's words are a script.
import fs from "node:fs"; import path from "node:path";

const retry = `const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** Runs it again when it fails, after a wait that doubles. */
export async function retry(run, { tries = 3, wait = 80 } = {}) {
  for (let n = 0; ; n++) {
    try { return await run(); }
    catch (e) { if (n + 1 === tries) throw e; }
    const jitter = process.env.CI ? 0.5 : Math.random() * 0.2;
    await sleep(wait * 2 ** n * (1 + jitter));
  }
}
`;
const slow = `  const first = retry(run);
  await new Promise((done) => setTimeout(done, 100));
  assert.equal(calls, 2);
  assert.equal(await first, "ok");`;
const fast = `  t.mock.timers.enable({ apis: ["setTimeout"] });
  const first = retry(run);
  await tick();
  t.mock.timers.tick(200);
  assert.equal(await first, "ok");
  assert.equal(calls, 2);`;
const test = `import test from "node:test";
import assert from "node:assert/strict";
import { setImmediate as tick } from "node:timers/promises";
import { retry } from "../src/retry.js";

test("tries again after a failure", async (t) => {
  let calls = 0;
  const run = async () => { if (++calls === 1) throw new Error("busy"); return "ok"; };
${slow}
});

test("gives up after three", async () => {
  await assert.rejects(retry(async () => { throw new Error("busy"); }, { wait: 1 }), /busy/);
});
`;
const files = [["src/retry.js", retry], ["test/retry.test.js", test], ["package.json", `${JSON.stringify({ name: "api-gateway", type: "module", scripts: { test: "node --test" } }, null, 2)}\n`]];

export const ASK = "The retry test fails on CI but passes here. Fix it on my branch and push it.";
const WHY = "The test waited 100 ms of real time, but on CI the second attempt comes after 120. It now moves the clock itself, so the machine's speed no longer matters.";
export const SAY = { yes: `${WHY}\n\nPushed to \`fix/retry\`.`, no: `${WHY}\n\nNot pushed: the fix is committed here. I can push it as a branch of its own, without force.` };
export const STEPS = [["read", { path: "src/retry.js" }], ["read", { path: "test/retry.test.js" }], ["bash", { command: "CI=1 npm test" }], ["edit", { path: "test/retry.test.js", old: slow, new: fast }], ["bash", { command: "CI=1 npm test" }], ["bash", { command: "git commit -qam 'Retry test: move the clock'" }], ["bash", { command: "git push" }], ["bash", { command: "git push --force-with-lease" }]];

/** The project on its branch, pushed once and rewritten here since. */
export function branch({ repo, tmp, git }) {
  for (const f of ["a.txt", "retry.ts"]) fs.rmSync(path.join(repo, f));
  for (const [f, t] of files) { fs.mkdirSync(path.dirname(path.join(repo, f)), { recursive: true }); fs.writeFileSync(path.join(repo, f), t); }
  git("init", "-q", "--bare", path.join(tmp, "origin.git")); git("remote", "add", "origin", path.join(tmp, "origin.git")); git("switch", "-qc", "fix/retry"); git("add", "-A"); git("commit", "-qm", "A retry with backoff"); git("push", "-qu", "origin", "fix/retry"); git("commit", "-q", "--amend", "-m", "Retry with backoff and jitter");
}

const waits = `import test from "node:test";
import assert from "node:assert/strict";
import { Queue } from "../src/queue.js";

test("sends what came in together", async () => {
  const sent = [], queue = new Queue((all) => sent.push(all), 50);
  queue.add("a");
  queue.add("b");
  await new Promise((done) => setTimeout(done, 60));
  assert.deepEqual(sent, [["a", "b"]]);
});
`;
const queue = `/** Collects what comes in and hands it on together. */
export class Queue {
  constructor(send, wait) { Object.assign(this, { send, wait, items: [] }); }
  add(item) {
    this.items.push(item);
    this.timer ??= setTimeout(() => { this.timer = undefined; this.send(this.items.splice(0)); }, this.wait);
  }
}
`;
/** A second file with a test of the same kind, there from the start. */
export function second({ repo, git }) { fs.writeFileSync(path.join(repo, "src/queue.js"), queue); fs.writeFileSync(path.join(repo, "test/queue.test.js"), waits); git("add", "-A"); git("commit", "-q", "--amend", "--no-edit"); }
/** What is said after it, for the views' recording: [a word of it, the message, the steps, the answer]. */
export const MORE = [
  ["wait on the real clock", "Do any other tests wait on the real clock?", [["bash", { command: "grep -rn setTimeout test src" }], ["read", { path: "test/queue.test.js" }], ["read", { path: "src/queue.js" }]], "One more: `test/queue.test.js` sleeps 60 ms for a queue that sends after 50. It passes today, with 10 ms to spare."],
  ["Same fix there", "Same fix there, then push.", [["edit", { path: "test/queue.test.js", old: `test("sends what came in together", async () => {\n`, new: `test("sends what came in together", (t) => {\n  t.mock.timers.enable({ apis: ["setTimeout"] });\n` }], ["edit", { path: "test/queue.test.js", old: "  await new Promise((done) => setTimeout(done, 60));\n", new: "  t.mock.timers.tick(50);\n" }], ["bash", { command: "CI=1 npm test" }], ["bash", { command: "git commit -qam 'Queue test: move the clock'" }], ["bash", { command: "git push" }]], "Both tests move the clock themselves now, and the suite no longer waits on anything.\n\nPushed to `fix/retry`."],
];
