// Two real hosts, a local stand-in, and a phone at the first host's built-in page.
// npm run phone && cargo build --features page; PW=playwright node desktop/review/phone-outbox.mjs
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { asked, MODEL, sleep, stage } from "../../bench/phone_stage.mjs";

async function until(what, f) {
  for (const end = Date.now() + 15_000; Date.now() < end; await sleep(30)) { const v = await f(); if (v) return v; }
  throw new Error(`Timed out: ${what}`);
}

const pw = createRequire(import.meta.url)(process.env.PW || "playwright"), exe = process.env.BIN || new URL("../../target/debug/tazuna", import.meta.url).pathname;
const a = await stage(exe, null, { TAZUNA_COMPUTER: "Fixture A", VLLM_API_KEY: "fixture-a" }, "alpha"), b = await stage(exe, null, { TAZUNA_COMPUTER: "Fixture B", VLLM_API_KEY: "fixture-b" }, "bravo");
const wa = a.openWindow(), wb = b.openWindow(), origin = `http://127.0.0.1:${a.PORT}`, site = `${origin}/?here&check`;
const browser = await (process.env.ENGINE === "chromium" ? pw.chromium : pw.webkit).launch();
const p = await browser.newPage({ ...pw.devices[process.env.ENGINE === "chromium" ? "Pixel 7" : "iPhone 15"], serviceWorkers: "block" });
await p.addInitScript((port) => {
  Object.defineProperty(navigator, "standalone", { value: true });
  const Socket = window.WebSocket;
  window.WebSocket = class extends Socket {
    constructor(url, protocols) {
      const to = new URL(url);
      if (to.searchParams.get("r") === "fixture-b") { to.port = port; to.search = ""; }
      if (sessionStorage.getItem(`blocked:${to.port}`)) to.port = "9";
      super(to, protocols);
    }
  };
}, b.PORT);
const errors = [];
p.on("pageerror", (e) => errors.push(String(e)));
p.setDefaultTimeout(7500);
const screen = p.locator(".page:not([data-gone])"), sheet = p.locator(".sheet:not([data-gone])"), message = screen.getByRole("textbox", { name: "Message" });
const send = screen.getByRole("button", { name: "Send", exact: true });
const state = (on) => until(on ? "selected host online" : "selected host offline", () => p.evaluate((on) => window.app.state === (on ? "on" : "off"), on)).catch(async (e) => {
  throw new Error(`${e.message}: ${JSON.stringify(await p.evaluate(() => [window.app.pc?.name, window.app.pc?.url, window.app.state, window.app.why]))}`);
});
const home = () => until("home", () => screen.locator(".pc").isVisible());
const back = () => screen.getByRole("button", { name: "Back", exact: true }).click();
const switchTo = async (label) => { await home(); await screen.locator(".pc").click(); await sheet.getByRole("button", { name: new RegExp(`^${label}`) }).click(); await home(); };
const outbox = () => screen.getByRole("button", { name: /^Outbox/ }).click();
const type = async (text) => { await message.fill(text); await send.click(); };
const attachments = (host) => fs.readdirSync(host.kept).filter((n) => n.startsWith("tazuna-images-"));
const requests = (text, host) => asked.filter((m) => (!host || m.key === `Bearer fixture-${host}`) && m.some((v) => v.role === "user" && JSON.stringify(v).includes(text))).length;
const confirm = async (w, name) => {
  const ask = await until(`pairing ${name}`, () => w.phone?.asks);
  await screen.locator(".num").waitFor();
  w.say({ op: "phone", do: "allow", phone: ask.id, yes: true });
  await screen.getByRole("button", { name: /^(Show me|Not now)$/ }).click();
  await state(true);
  await screen.locator(".pc").getByText(name).waitFor();
  return p.evaluate(() => window.app.pc.id);
};
const cut = (h) => p.evaluate((port) => { sessionStorage.setItem(`blocked:${port}`, "1"); window.app.line.ws?.close(); }, h.PORT);
const restore = async (h) => {
  await p.evaluate((port) => { sessionStorage.removeItem(`blocked:${port}`); window.app.again(); }, h.PORT);
  await state(true);
};

try {
  for (const w of [wa, wb]) {
    await until("desktop started", () => w.view);
    w.say({ op: "model", ...MODEL });
    w.say({ op: "mode", mode: "auto" });
    w.say({ op: "phone", do: "pair" });
    await until("pairing code", () => w.phone?.code);
    w.say({ op: "phone", do: "start", pick: MODEL });
  }
  wa.say({ op: "send", text: "Fix retry RETRY" });
  await until("agent edit", () => wa.blocks.some((x) => x.kind === "done"));
  fs.writeFileSync(path.join(a.repo, "unrelated.txt"), "An unrelated edit\n");
  await p.goto(site + "#" + wa.phone.code.link.split("#")[1]);
  const aid = await confirm(wa, "Fixture A");

  await screen.getByRole("button", { name: /Fix retry/ }).click();
  const strip = screen.getByRole("button", { name: /Review all uncommitted changes/ }), line = () => screen.locator(".diff button.dl").first().click();
  const note = screen.getByRole("textbox", { name: "Your note" });
  await strip.waitFor();
  assert.match(await strip.innerText(), /In this chat: 1 file/);
  await strip.click();
  await screen.getByText("unrelated.txt", { exact: true }).waitFor();
  assert.match(await screen.locator(".ti").innerText(), /All uncommitted changes\s+2 files/);
  await line();
  await note.fill("Unfinished after Back");
  await back(); await strip.click(); await line();
  assert.equal(await note.inputValue(), "Unfinished after Back");
  await screen.getByRole("button", { name: "Keep", exact: true }).click();
  await line(); await note.fill("Edited but not kept");
  // Restore the exact view the service worker saves before updating, and show its last diff without a connection.
  await p.evaluate(() => sessionStorage.setItem("at", JSON.stringify({ ...window.app.at, pc: window.app.pc.id })));
  await cut(a); await p.reload(); await state(false);
  await screen.getByText("Showing the last copy.", { exact: false }).waitFor();
  await line(); assert.equal(await note.inputValue(), "Edited but not kept");
  await screen.getByRole("button", { name: "Cancel", exact: true }).click();
  await line(); assert.equal(await note.inputValue(), "Unfinished after Back");
  await restore(a);
  await screen.getByRole("button", { name: "Read again" }).click();
  await screen.getByRole("button", { name: "Send 1 note" }).click();
  await until("note went to the original chat", () => requests("Unfinished after Back"));
  assert.equal(requests("Edited but not kept"), 0);
  assert.equal(await p.evaluate(() => window.app.at.page), "talk");
  console.log("ok review scope, note drafts and kept notes across Back, offline reload and refresh");

  const more = screen.getByRole("button", { name: "More", exact: true });
  const focused = () => p.evaluate(() => document.activeElement?.getAttribute("aria-label"));
  const inSheet = () => p.evaluate(() => !!document.activeElement?.closest(".sheet:not([data-gone])"));
  await more.click();
  await sheet.waitFor();
  assert.equal(await screen.getAttribute("inert"), "");
  for (const key of ["Tab", "Shift+Tab"]) for (let i = 0; i < 9; i++) { await p.keyboard.press(key); assert.equal(await inSheet(), true); }
  await sheet.getByRole("button", { name: /What it may do/ }).click();
  assert.equal(await inSheet(), true);
  await p.keyboard.press("Escape"); await sheet.waitFor({ state: "hidden" });
  assert.equal(await focused(), "More");
  await more.click(); await sheet.getByRole("button", { name: "Close" }).click();
  assert.equal(await focused(), "More");
  await more.click(); await p.evaluate(() => history.back()); await sheet.waitFor({ state: "hidden" });
  assert.equal(await focused(), "More");
  await more.click();
  await sheet.waitFor();
  await sheet.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
  const grip = await sheet.locator(".grip").boundingBox();
  await p.mouse.move(grip.x + grip.width / 2, grip.y + 12); await p.mouse.down();
  await p.mouse.move(grip.x + grip.width / 2, grip.y + 235, { steps: 4 }); await p.mouse.up();
  await sheet.waitFor({ state: "hidden" }); assert.equal(await focused(), "More");
  await back(); await home();
  console.log("ok modal contains focus and restores it after nested view, Escape, Close, Back and drag");

  // Use the ordinary pairing screen on the same origin. The local fixture's typed code resolves to B instead of A.
  await p.route((url) => url.origin === origin && url.pathname === "/code", (r) => r.fulfill({ json: { r: "fixture-b" } }));
  await screen.locator(".pc").click(); await sheet.getByRole("button", { name: "Add a computer" }).click();
  wb.phone = null; wb.say({ op: "phone", do: "pair" });
  const cb = await until("a new code for B", () => wb.phone?.code);
  await screen.getByRole("textbox", { name: "The code your computer shows" }).fill(cb.code);
  const bid = await confirm(wb, "Fixture B").catch(async (e) => { throw new Error(`${e.message}: ${await screen.innerText()}`); });
  assert.notEqual(aid, bid);

  await switchTo("Fixture A"); await state(true); await cut(a); await state(false);
  const intended = "Fixture text for A only";
  const photo = screen.getByRole("img", { name: "icon-512.png" }), bubble = screen.locator(".me").filter({ hasText: intended });
  const pictureInBubble = async () => {
    const pic = bubble.getByRole("img", { name: "icon-512.png" });
    await pic.waitFor();
    assert.equal(await pic.evaluate((el) => {
      const image = el.getBoundingClientRect(), message = el.closest(".me").getBoundingClientRect();
      return image.width > 0 && image.height > 0 && image.top >= message.top && image.bottom <= message.bottom
        && image.left >= message.left && image.right <= message.right;
    }), true, "the picture stays in its message, not over the offline banner");
  };
  await screen.locator('input[type="file"]').setInputFiles(fileURLToPath(new URL("../phone/public/icon-512.png", import.meta.url)));
  await photo.waitFor();
  await type(intended);
  await screen.getByText("Queued for Fixture A", { exact: false }).waitFor();
  await pictureInBubble();
  await type("Second message for A only"); await back(); await home();
  await message.fill("Draft for A only");
  await switchTo("Fixture B"); await state(true); assert.equal(await message.inputValue(), "");
  await p.reload(); await state(true); await home();
  assert.equal(await p.evaluate(() => window.app.queue.length), 2);
  assert.equal(requests(intended), 0); assert.deepEqual(attachments(b), []);
  await switchTo("Fixture A"); await state(false);
  assert.equal(await message.inputValue(), "Draft for A only");
  await outbox(); await sheet.getByRole("button", { name: new RegExp(intended) }).click();
  await restore(a);
  await screen.getByText("Hello from the stand-in.").first().waitFor();
  await until("both messages reached A", () => requests(intended, "a") && requests("Second message for A only", "a"));
  assert.equal(requests(intended, "b"), 0);
  assert.equal(requests("Second message for A only", "b"), 0);
  assert.equal(await bubble.count(), 1);
  await pictureInBubble();
  assert.deepEqual(attachments(b), []); assert.equal(attachments(a).length, 1);
  await back(); await home();
  console.log("ok offline A → B → reload → A delivers the prompt, attachment and follow-up only to A");

  // Pause only after A has accepted a real first chunk. Switch while the next file part is being prepared.
  const upload = "An interrupted upload only for A";
  await p.evaluate(() => {
    const l = window.app.line, ask = l.ask.bind(l);
    l.ask = async (v, ...args) => {
      const r = await ask(v, ...args);
      if (v.op === "file" && v.at === 0 && !r.path) await new Promise((done) => { window.finishPart = () => done(); });
      return r;
    };
  });
  await screen.locator('input[type="file"]').setInputFiles({ name: "large-a.txt", mimeType: "text/plain", buffer: Buffer.alloc(430_000, 65) });
  await screen.locator(".held .cut").getByText("large-a.txt").waitFor();
  await type(upload);
  await until("first chunk reached A", () => p.evaluate(() => !!window.finishPart));
  await back(); await switchTo("Fixture B"); await state(true);
  await p.evaluate(() => window.finishPart());
  await type("Independent B delivery");
  await until("B can make progress", () => requests("Independent B delivery", "b")).catch(async (e) => { throw new Error(`${e.message}: ${await screen.innerText()}`); });
  assert.equal(requests("Independent B delivery", "a"), 0);
  assert.equal(requests(upload), 0); assert.deepEqual(attachments(b), []);
  await back(); await switchTo("Fixture A"); await state(true);
  await until("resumed A upload", () => requests(upload, "a"));
  assert.equal(requests(upload, "b"), 0);
  assert.equal(attachments(a).length, 2);
  console.log("ok switch during a real multipart upload never sends a part or prompt to the wrong host");

  // With the host still online, downgrade and upgrade only this pairing. Keyboard send must not bypass the UI.
  wa.say({ op: "phone", do: "may", phone: aid, may: "read" });
  await screen.getByText("Read only on Fixture A.", { exact: false }).waitFor();
  assert.equal(await send.isDisabled(), true);
  await message.fill("Local draft while read only");
  await message.press("Control+Enter");
  assert.equal(await message.inputValue(), "Local draft while read only");
  assert.equal(requests("Local draft while read only"), 0);
  wa.say({ op: "phone", do: "may", phone: aid, may: "write" });
  await until("send is back", () => send.isEnabled());
  // The host refuses an unknown folder; the rejected prompt must stay on the original host's composer.
  await p.evaluate(() => window.app.placed("/nonexistent-qa-folder"));
  await type("Rejected original draft"); await home();
  await p.getByText("tazuna has not worked in that folder yet.", { exact: false }).waitFor();
  assert.equal(await message.inputValue(), "Rejected original draft");
  assert.equal(requests("Rejected original draft"), 0);
  await p.evaluate(() => window.app.placed(null));
  console.log("ok live permission changes and rejected sends preserve the original draft");

  // A legacy queue without hosts is never dispatched, even when both paired computers are known.
  await p.evaluate(() => new Promise((resolve, reject) => {
    const open = indexedDB.open("tazuna", 1);
    open.onsuccess = () => { const db = open.result, tx = db.transaction("kept", "readwrite");
      tx.objectStore("kept").put([{ id: "legacy-message", c: "here-legacy", dir: null, text: "Ambiguous legacy prompt", fresh: true }], "queue");
      tx.oncomplete = () => { db.close(); resolve(); }; tx.onerror = reject;
    };
  }));
  await p.reload(); await state(true); await home(); await outbox();
  await sheet.getByText("These older items have no computer assigned", { exact: false }).waitFor();
  assert.equal(requests("Ambiguous legacy prompt"), 0);
  await sheet.getByRole("button", { name: /Ambiguous legacy prompt.*Recover as a draft for Fixture A/ }).click();
  assert.match(await message.inputValue(), /Ambiguous legacy prompt/);
  assert.equal(requests("Ambiguous legacy prompt"), 0);
  await cut(a); await state(false);
  await type("Queued work to preserve on A"); await back(); await home();
  await switchTo("Fixture B"); await state(true);
  await cut(b); await state(false);
  await type("Take this B draft back"); await screen.getByRole("button", { name: "Take back" }).click(); await home();
  assert.equal(await message.inputValue(), "Take this B draft back");
  await type("Pending work to remove with B"); await back(); await home();
  await screen.locator(".pc").click(); await sheet.getByRole("button", { name: "Disconnect Fixture B", exact: true }).click();
  await sheet.getByRole("button", { name: "Disconnect", exact: true }).click();
  await home();
  assert.deepEqual(await p.evaluate(() => window.app.queue.map((w) => w.text)), ["Queued work to preserve on A"]);
  await restore(a); await until("A's queue still delivers", () => requests("Queued work to preserve on A", "a") > 0);
  assert.equal(requests("Queued work to preserve on A", "b"), 0);
  assert.equal(requests("Pending work to remove with B"), 0);
  assert.equal(requests("Take this B draft back"), 0);
  assert.deepEqual(errors, []);
  console.log("ok recovery without auto-send, Take back, and removal preserve the other computer's queue");
} finally { await browser.close(); await b.stop(); await a.stop(); }
