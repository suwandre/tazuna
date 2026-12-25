// What the window finds around its conversations: other conversations, automations, models, a month of use. Made up, as a screenshot's
// would be; the conversation it opens with (story.json) is a recorded one.
import type { Row } from "../../src/lib/usage";
export const HOME = "/Users/you", PROJECT = `${HOME}/api-gateway`, FLASH = "deepseek-v4.1-flash", OPUS = "claude-opus-5-6";
export const now = Math.floor(Date.now() / 1000), DAY = 86_400;
type Block = Record<string, unknown>;
export const use = (input: number, cache_read: number, output: number) => ({ input, cache_write: 0, cache_read, output });
const step = (id: string, name: string, input: Block, secs: number, result = "ok", more: Block = {}) => ({ kind: "tool", id, name, input, result, error: false, declined: false, secs, running: false, stopped: false, sub: null, ...more });
const say = (text: string) => ({ kind: "text", text, live: false }), ask = (text: string) => ({ kind: "prompt", text });
/** The end of a reply. `ago`: how long since, in seconds. */
export const done = (secs: number, cost: number, u: ReturnType<typeof use>, ago: number, model = OPUS) => ({ kind: "done", ok: true, secs, turns: 1, cost, usage: u, run_cost: cost, run_usage: u, stopped: false, ended_at: (now - ago) * 1000, model, plan: model.startsWith("claude"), provider: model === FLASH ? "DeepSeek" : null, price_m: model === FLASH ? [0.3, 0.006, 1.2] : null });

const SLOW = `Most of it is spent before the first test starts. Measured on the last 20 runs:

| Step | Median | Share |
|---|---:|---:|
| npm ci | 94 s | 41% |
| Type check | 61 s | 27% |
| Tests | 48 s | 21% |
| Everything else | 25 s | 11% |

1. **Cache the npm store**, keyed on the lock file. It saves about a minute.
2. **Run the type check beside the tests.** They share nothing.
3. **Split the slowest test file**, \`gateway.e2e.test.js\`: 31 s on its own.

Together that is about 230 s down to 120.`;
const FOUND = `The best 2 of 9 messages with these words. Read one in full with its conversation and message.
[k3f9a] “Refunds are off by a cent on some orders, can you find out why?” (4 messages)
  message 1, yesterday 14:02: Refunds are off by a cent on some orders, can you find out why?
    reply: The refund total is rounded per line and the order total once, so three lines of 0.335 differ by a cent.
  message 4, yesterday 14:40: ship it
    did: npm test -- refunds, git commit -m "Refunds: round once, on the sum"
`;
type Talk = { dir: string; title: string; ago: number; model: string; messages: number; blocks: Block[]; context: number; cost: number; use: ReturnType<typeof use>; changes?: Block[]; asking?: Block };
/** The conversations beside the recorded one. */
export const talks: Record<string, Talk> = {
  tls: { dir: PROJECT, title: "Bump the TLS library to the latest minor", ago: 130, model: FLASH, messages: 2, context: 3100, cost: 0.0004, use: use(900, 2100, 120),
    blocks: [ask("Bump the TLS library to the latest minor"), step("u1", "bash", { command: "npm outdated" }, 1.2, "Package  Current  Wanted  Latest\ntls-lib    2.3.6   2.4.1   3.0.2"), step("u2", "bash", { command: "npm install tls-lib@2.4" }, 0, undefined, { running: true, result: null })],
    asking: { id: "q1", tool: "bash", what: "npm install tls-lib@2.4", note: "", once: false, queued: 0 } },
  slow: { dir: PROJECT, title: "Why is the CI build so slow? Give me the top three fixes.", ago: 3 * 3600, model: OPUS, messages: 1, context: 26_000, cost: 0.31, use: use(4000, 22_000, 900),
    blocks: [ask("Why is the CI build so slow? Give me the top three fixes."), step("a1", "read", { path: ".github/workflows/ci.yml" }, 0.1, "name: CI\non: [push]"), step("a2", "bash", { command: "gh run list --limit 20 --json databaseId,conclusion" }, 2.4, "20 runs"), step("a3", "bash", { command: "gh run view --json jobs" }, 3.1, "…"), say(SLOW), done(38, 0.31, use(4000, 22_000, 900), 3 * 3600)] },
  credit: { dir: PROJECT, title: "Do you remember yesterday, when we fixed the refund rounding? Do the same for store credit.", ago: 5 * 3600, model: OPUS, messages: 1, context: 27_800, cost: 0.29, use: use(2400, 24_100, 1300),
    blocks: [ask("Do you remember yesterday, when we fixed the refund rounding? Do the same for store credit."), step("e1", "earlier", { query: "refund rounding" }, 0.3, FOUND), step("e2", "edit", { path: "src/credit.js", old: "  return lines.map(roundCents).reduce(add, 0);\n", new: "  return roundCents(lines.reduce(add, 0));\n" }, 0.1), step("e3", "bash", { command: "npm test -- credit" }, 2.2, "✔ rounds once, on the sum"), say("Yes: refunds went from rounding each line to rounding once, on the sum. Store credit still rounded each line, so it got the same rule. The tests pass."), done(31, 0.29, use(2400, 24_100, 1300), 5 * 3600)],
    changes: [{ turn: 0, at_block: 5, undone: false, can_undo: true, files: [{ path: "src/credit.js", added: 1, removed: 1, status: "M" }] }] },
  refund: { dir: PROJECT, title: "Refunds are off by a cent on some orders, can you find out why?", ago: DAY + 2 * 3600, model: OPUS, messages: 4, context: 31_000, cost: 0.52, use: use(5200, 61_000, 2100),
    blocks: [ask("Refunds are off by a cent on some orders, can you find out why?"), step("r1", "bash", { command: "grep -rn roundCents src" }, 0.1, "src/refunds.js:28:  return lines.map(roundCents).reduce(add, 0);"), say("The refund total is rounded per line and the order total once, so three lines of 0.335 differ by a cent. Rounding once, on the sum, fixes it."), done(24, 0.18, use(1900, 18_000, 700), DAY + 3 * 3600), ask("ship it"), step("r2", "edit", { path: "src/refunds.js", old: "  return lines.map(roundCents).reduce(add, 0);\n", new: "  return roundCents(lines.reduce(add, 0));\n" }, 0.1), step("r3", "bash", { command: "npm test -- refunds" }, 2.6, "✔ three lines of 0.335 refund 1.01"), say("Refunds round once, on the sum. The tests pass and it is committed."), done(19, 0.34, use(3300, 43_000, 1400), DAY + 2 * 3600)] },
  haiku: { dir: HOME, title: "What is a haiku?", ago: 9 * 3600, model: FLASH, messages: 1, context: 900, cost: 0.0002, use: use(300, 600, 90),
    blocks: [ask("What is a haiku?"), say("A Japanese poem of three short lines, five, seven and five sounds long. It usually holds one moment, and something of the season it happened in.\n\n> *An old silent pond.*\n> *A frog jumps into the pond.*\n> *Splash! Silence again.*\n\nThat one is Bashō's, from 1686."), done(3, 0.0002, use(300, 600, 90), 9 * 3600, FLASH)] },
  cat: { dir: HOME, title: "Names for a grey cat", ago: 2 * DAY, model: "qwen3-coder-30b", messages: 1, context: 700, cost: 0, use: use(300, 0, 40), blocks: [ask("Names for a grey cat"), say("Ash, Smoke, Pebble, Fog, Graphite."), done(3, 0, use(300, 0, 40), 2 * DAY, "qwen3-coder-30b")] },
};

const each = (o: Block) => ({ efforts: ["low", "medium", "high", "max"], effort: "high", bench: "", why_not: null, key_env: null, url: null, ...o }), claude = (model: string, label: string) => each({ model, label, place: "Claude · subscription", provider: "Claude", price: "plan" }), none = (o: Block, why = "no key yet: Settings, Providers") => ({ ...o, why_not: why, no_key: true });
export const choices: Block[] = [claude(OPUS, "Opus 5.6"), claude("claude-sonnet-5-6", "Sonnet 5.6"), claude("claude-fable-5-2", "Fable 5.2"), claude("claude-haiku-5-5", "Haiku 5.5"),
  each({ model: FLASH, label: "DeepSeek V4.1 Flash", place: "api.deepseek.com", provider: "DeepSeek", price: "0.3 / 1.2", efforts: ["off", "low", "medium", "high", "max"], effort: "medium" }), each({ model: "mistral-large-3", label: "Mistral Large 3", place: "api.mistral.ai", provider: "Mistral", price: "2 / 6" }), each({ model: "codestral-2508", label: "Codestral", place: "api.mistral.ai", provider: "Mistral", price: "0.3 / 0.9" }),
  each({ model: "qwen3-coder-30b", label: "Qwen3 Coder 30B", place: "LM Studio · this machine", provider: "LM Studio", price: "0 / 0", efforts: [], effort: null }),
  none({ model: "chatgpt-models", label: "ChatGPT's models", provider: "ChatGPT", price: "plan" }, "not signed in"), none({ model: "copilot-models", label: "GitHub Copilot's models", provider: "GitHub Copilot", price: "plan" }, "not signed in"), none({ model: "or/qwen-4-coder", label: "Qwen 4 Coder", provider: "OpenRouter", price: "0.2 / 0.8" }), none({ model: "glm-5.3", label: "GLM 5.3", provider: "Z.ai Coding Plan", price: "plan" }), none({ model: "gpt-oss-120b", label: "gpt-oss 120B", provider: "Cerebras", price: "0.35 / 0.75" })];

/** Thirty days of use: a run's row as the core tells it (src/lib/usage.ts, Row). */
export const rows = (version: string): Row[] => Array.from({ length: 30 }, (_, d) => Array.from({ length: ((d * 7) % 5) + 1 }, (_, k): Row => {
  const plan = (d + k) % 6 !== 0, model = plan ? (k % 3 ? OPUS : "claude-sonnet-5-6") : FLASH, cost = plan ? 0.3 + ((d * k) % 7) * 0.12 : 0.02 + (k % 3) * 0.01;
  return [now - d * DAY - k * 600 - 200, model, version, plan, cost, 2000 + k * 300, 500, 38_000 + ((d * 13) % 9) * 1000, 1200, null, null, null, "auto", plan ? null : "DeepSeek"];
})).flat();

const at = (days: number, hour: number, minute = 0) => { const d = new Date(); d.setHours(hour, minute, 0, 0); d.setDate(d.getDate() + days); return Math.floor(d.getTime() / 1000); };
const auto = (o: Block) => ({ dir: PROJECT, talk: null, only_if: null, may: "read", model: OPUS, effort: "low", on: true, ...o });
export const automations: (Block & { id: string; on: boolean; runs: Block[] })[] = [
  auto({ id: "a1", name: "Morning brief", prompt: "What changed in this project since yesterday? Group it by topic, say who did it, and name anything that looks risky or unfinished.", when: { kind: "weekday", time: "09:00" }, only_if: { kind: "commits" }, next: at(1, 9), month: { runs: 14, skipped: 4, cost: 0.61 },
    runs: [{ id: "r1", at: at(0, 9) > now ? at(-1, 9) : at(0, 9), how: "done", line: "11 commits by 3 people. The rate limiter's new default halves the burst size: worth a look before Friday's release.", secs: 38, cost: 0.041, session: "slow", unread: true }, { id: "r2", at: at(-2, 9), how: "done", line: "4 commits, all in the docs. Nothing risky.", secs: 21, cost: 0.024, session: "slow" }, { id: "r3", at: at(-3, 9), how: "skipped", line: "no new commits" }] }),
  auto({ id: "a2", name: "Nightly tests", prompt: "Run the whole test suite. If something fails, find out why and fix the cause, not the test.", when: { kind: "day", time: "02:00" }, only_if: { kind: "commits" }, may: "copy", next: at(1, 2), month: { runs: 9, skipped: 14, cost: 2.37 },
    runs: [{ id: "s1", at: at(0, 2) > now ? at(-1, 2) : at(0, 2), how: "done", line: "1 of 412 failed: the clock in the token test. Fixed on its branch, all pass.", secs: 312, cost: 0.38, session: "slow", unread: true, dir: `${HOME}/.local/share/tazuna/worktrees/api-gateway/nightly-tests`, branch: "tazuna/nightly-tests" }, { id: "s2", at: at(-2, 2), how: "quiet", line: "", secs: 95, cost: 0.06, session: "slow" }] }),
  auto({ id: "a3", name: "Reviews waiting for me", prompt: "Which pull requests wait for my review? One line each, the oldest first.", when: { kind: "weekday", time: "13:30" }, only_if: { kind: "command", command: "gh pr list --search review-requested:@me | grep -q ." }, next: at(1, 13, 30), month: { runs: 6, skipped: 11, cost: 0.19 }, runs: [{ id: "q1", at: at(-1, 13, 30), how: "skipped", line: "your check said no" }] }),
  auto({ id: "a4", name: "Dependencies", prompt: "Which dependencies have updates? Take the ones that need no change of ours, and run the tests.", when: { kind: "week", days: [1], time: "10:00" }, may: "copy", on: false, next: null, month: { runs: 1, skipped: 0, cost: 0.52 }, runs: [{ id: "d1", at: at(-6, 10), how: "done", line: "Took 7 updates. The router's next major needs a change in 3 files.", secs: 540, cost: 0.52, session: "slow" }] }),
] as never;

const reads = "tazuna reads it from the provider's API with your key, at most once a minute.", counts = "tazuna counts its own use against an allowance you enter. Use through other apps is not counted.";
export const sources = [{ provider: "DeepSeek", has_key: true, methods: [{ id: "api", ready: true, why: null, steps: reads, link: "" }, { id: "local", ready: true, why: null, steps: counts, link: "" }], track: { on: true, method: "api" }, allowance: null }, { provider: "Mistral", has_key: true, methods: [{ id: "local", ready: true, why: null, steps: counts, link: "" }], track: { on: true, method: "local" }, allowance: { amount: 20, unit: "usd", period: "month", reset: 1 } }];
export const keys: Block[] = [["DeepSeek", "api.deepseek.com", 1], ["Mistral", "api.mistral.ai", 1], ["LM Studio", "127.0.0.1", 2], ["OpenRouter", "openrouter.ai"], ["OpenAI", "api.openai.com"], ["Google Gemini", "generativelanguage.googleapis.com"], ["xAI", "api.x.ai"], ["Moonshot", "api.moonshot.ai"], ["Z.ai Coding Plan", "api.z.ai"], ["MiniMax", "api.minimax.io"], ["Groq", "api.groq.com"], ["Cerebras", "api.cerebras.ai"], ["Together", "api.together.xyz"], ["Fireworks", "api.fireworks.ai"], ["Hugging Face", "router.huggingface.co"], ["NVIDIA", "integrate.api.nvidia.com"]].map(([name, host, has]) => ({ name, host, example: "sk-...", note: "", warn: false, key: has === 1 ? "logged in" : has ? "running on this machine" : "", saved: has === 1, shares: [], trusted: !!has, page: `https://${host}`, place: `${name}'s console (API keys)` }));
