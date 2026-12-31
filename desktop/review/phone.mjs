// The phone's page (desktop/phone, built) on a real host, for nothing (bench/phone_stage.mjs): an iPhone on WebKit in light
// and an Android phone on Chromium in dark, at the same time. Each is paired, sends, answers a question, reads its changes,
// sends a picture, loses the network and gets it back, and is told something. Then how it looks: contrast, what is cut, what
// a finger can hit, and that nothing moves where the phone asks for that. About a minute.
//   npm run phone && (cd .. && cargo build) && PW=playwright node review/phone.mjs [SHOTS]
// PAGE=1: with the page that is in the binary (cargo build --features page), as a phone in the user's Tailscale network has it
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { asked, MODEL, ok as said, pictures, pushService, sleep, stage, until, wrong } from "../../bench/phone_stage.mjs";

const require = createRequire(import.meta.url), pw = require(process.env.PW || "playwright"), audit = require("./audit.cjs");
const here = path.dirname(new URL(import.meta.url).pathname), root = path.resolve(here, "../.."), shots = process.argv[2];
const own = !!process.env.PAGE;
// (a copy: a newer page takes its place at the end)
const web = own ? null : fs.mkdtempSync(path.join(os.tmpdir(), "tazuna-page-"));
if (web) fs.cpSync(path.join(root, "desktop/dist-phone"), web, { recursive: true });
const s = await stage(path.join(root, "target/debug/tazuna"), web, { TAZUNA_PHONE_IDLE: "600" }), push = await pushService(), site = `http://127.0.0.1:${s.PORT}`;
setTimeout(() => { console.log("too long"); process.exit(1); }, 120_000).unref();
if (shots) fs.mkdirSync(shots, { recursive: true });

for (const d of [s.repo, path.join(s.tmp, "home")]) pictures(d);
const w = s.openWindow();
await until("the window is up", () => w.view);
w.say({ op: "model", ...MODEL });
w.say({ op: "mode", mode: "auto" });
w.say({ op: "send", text: "The retry test fails about one time in ten. RETRY" });
await until("the window's conversation", () => w.blocks.some((b) => b.kind === "done"));

// (nothing of it runs before a code was asked for)
w.say({ op: "phone", do: "pair" });
await until("the host is up", () => w.phone?.code);
w.say({ op: "phone", do: "start", pick: MODEL });
/** One code at a time is shown there. */
let turn = Promise.resolve();
const paired = (f) => (turn = turn.then(async () => { w.phone = null; w.say({ op: "phone", do: "pair" }); await f((await until("a code", () => w.phone?.code)).link.split("#")[1]); }));

async function phone(name, type, device, dark) {
  const ok = (what, ...r) => said(`${name}: ${what}`, ...r), wait = (what, f, ms) => until(`${name}: ${what}`, f, ms);
  // (Chromium whole: its small headless one has no notifications)
  const b = await type.launch(type.name() === "chromium" ? { channel: "chromium" } : {}), c = await b.newContext({ ...pw.devices[device], colorScheme: dark ? "dark" : "light" }), errors = [];
  // (no browser here gets an address of a real push service)
  await c.addInitScript((to) => {
    if (window !== window.top || !location.protocol.startsWith("http")) return;
    let sub = null;
    const un = (t) => Uint8Array.from(atob(t.replace(/-/g, "+").replace(/_/g, "/")), (x) => x.charCodeAt(0)), made = { unsubscribe: async () => { sub = null; return true; }, toJSON: () => ({ endpoint: to.endpoint, keys: { p256dh: to.p256dh, auth: to.auth } }) };
    const pm = { subscribe: async (o) => { if (o.applicationServerKey.length !== 65 || !o.userVisibleOnly) throw new Error("not so"); void un; return (sub = made); }, getSubscription: async () => sub };
    window.PushManager ??= class {};
    if (window.ServiceWorkerRegistration) Object.defineProperty(ServiceWorkerRegistration.prototype, "pushManager", { configurable: true, get: () => pm });
    window.Notification = class { static permission = localStorage.getItem("may") ?? "default"; static async requestPermission() { localStorage.setItem("may", "granted"); return (window.Notification.permission = "granted"); } };
  }, push.to);
  const p = await c.newPage(), shot = async (n) => { if (shots) await p.screenshot({ path: `${shots}/${name}-${n}.png`, scale: "css" }); };
  p.setDefaultTimeout(6000);
  p.on("pageerror", (e) => errors.push(String(e)));
  p.on("console", (m) => { if (m.type() === "error" && !/WebSocket|ERR_INTERNET|network/i.test(m.text()) && !(own && /404/.test(m.text()))) errors.push(m.text().slice(0, 300)); });
  const looks = async (n) => {
    await sleep(320);
    await p.evaluate(() => Promise.all(document.getAnimations().filter((a) => a.effect.getTiming().iterations !== Infinity).map((a) => a.finished.catch(() => {}))));
    await shot(n);
    // (what iOS asks for before it leaves its blur off the title: style.css `.edge`; it looks 4 px below the top, in the middle,
    // and paints what is under its clock in that color: the page's own, darker behind a sheet as the page is)
    const edge = type.name() === "webkit" && await p.evaluate(() => {
      const all = [...document.querySelectorAll(".edge")], hits = (v) => all.forEach((e) => (e.style.pointerEvents = v)), rgba = (e) => { const [r, g, b, a = 1] = getComputedStyle(e).backgroundColor.match(/[\d.]+/g).map(Number); return [[r, g, b], a]; };
      hits("auto"); const e = document.elementFromPoint(innerWidth / 2, 4), r = e.getBoundingClientRect(); hits("");
      const [page] = rgba(document.body), shade = document.querySelector(".scrim:not([data-gone])"), [over, a] = shade ? rgba(shade) : [page, 0], want = page.map((v, i) => v * (1 - a) + over[i] * a), [is] = rgba(e);
      const right = getComputedStyle(e).position === "fixed" && r.top === 0 && r.width >= innerWidth * 0.9 && r.height > 10 && r.height < innerHeight / 4 && is.every((v, i) => Math.abs(v - want[i]) < 1.5);
      return right ? "" : `${e.tagName} ${e.className} ${r.width}x${r.height} ${is}, not ${want.map(Math.round)}`;
    });
    ok(`${n}: a bar of the screen's color at the top edge`, !edge, edge);
    const a = await p.evaluate(audit), low = Object.entries(a.contrast).filter(([k]) => !/^rgba\(0, 0, 0, 0\)/.test(k));
    // (a line of a change is a line: the one beside it is as good a place for a note)
    // what a finger has to hit is 36 px high at least (44 with what is around it), and 32 wide; a chat's name in a sentence is as
    // high as its line, as a link is, and takes a tap 9 px over and under it
    const small = await p.evaluate(() => [...document.querySelectorAll("#app button, #app input:not([type=file]), #app textarea")].filter((e) => !e.closest("[data-gone],[inert],.dl,.tz-chat-name")).map((e) => [e, e.getBoundingClientRect()]).filter(([, r]) => r.width > 0 && r.bottom > 0 && r.top < innerHeight && (r.height < 32 || r.width < 32)).map(([e, r]) => `${e.getAttribute("aria-label") || e.textContent.slice(0, 30)} ${Math.round(r.width)}x${Math.round(r.height)}`));
    const over = await p.evaluate(() => [...document.querySelectorAll("#app .page:not([data-gone]) *")].filter((e) => { const r = e.getBoundingClientRect(); return r.width && r.right > innerWidth + 1 && !e.closest(".helds, .figs, .tz-draw, .effort, pre, .table-wrap, .cmd") && !e.parentElement.closest(".cut, .cut-left"); }).slice(0, 4).map((e) => `${e.tagName} ${e.className} ${e.textContent.slice(0, 30)} in ${e.parentElement.className}`));
    ok(`${n}: read, hit and whole`, !low.length && !small.length && !over.length && !a.clipped.length && !a.overflowX, { low, small, over, clipped: a.clipped });
  };
  const text = (t) => p.getByText(t, { exact: false }).first(), sheet = p.locator(".sheet:not([data-gone])"), back = () => p.getByLabel("Back").first().click();
  const type_ = async (t) => { await p.locator(".page:not([data-gone]) textarea").first().fill(t); await p.getByLabel("Send", { exact: true }).click(); };
  try {
    // pairing, by the link
    await p.goto(`${site}/?here&check`);
    await looks("to pair");
    await paired(async (hash) => {
      // (the page is there already: it begins again by itself for a link's code)
      await p.goto(`${site}/?here&check#${hash}`);
      const asks = await wait("the computer asks", () => w.phone?.asks);
      await p.locator(".num").waitFor();
      ok("the same number on both", (await p.locator(".num").innerText()) === asks.number);
      await looks("number");
      w.say({ op: "phone", do: "allow", phone: asks.id, yes: true });
      await text("May tazuna tell you").waitFor();
    });
    await looks("paired");
    await p.getByRole("button", { name: "Tell me" }).click();
    const row = p.locator(".row").first();
    await row.waitFor();
    const mine = await wait("the computer knows how to tell it", () => JSON.parse(fs.readFileSync(path.join(s.kept, "phone.json"))).phones.find((x) => x.push && x.want?.asks && x.id === undefined) ?? JSON.parse(fs.readFileSync(path.join(s.kept, "phone.json"))).phones.find((x) => x.push?.endpoint === push.to.endpoint));
    ok("with all three", mine?.want.done && mine.want.low, mine?.want);
    ok("a new one starts on what the window starts on", (await p.locator(".chip").nth(1).innerText()).startsWith("Stand In"), await p.locator(".chip").nth(1).innerText());
    await looks("home");

    // a conversation of the window's
    const t0 = await p.evaluate(() => { document.querySelector(".row").click(); return new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(document.getAnimations().filter((a) => a.effect.target?.classList?.contains("page")).length)))); });
    ok("one screen goes as the next comes", t0 === 2, t0);
    await text("What changed").waitFor();
    await looks("conversation");
    await p.locator(".page:not([data-gone]) .step").first().click();
    await sleep(250);
    ok("its steps open", (await p.locator(".steps button").count()) >= 4);
    await p.locator(".steps button").last().click();
    await sheet.waitFor();
    await looks("a step");
    await p.keyboard.press("Escape");
    await p.locator(".strip").click();
    await p.locator(".diff").first().waitFor();
    await looks("changes");
    await back();
    await sleep(300);
    await p.getByLabel("More", { exact: true }).click();
    await looks("more");
    await p.keyboard.press("Escape");
    await sleep(250);
    await back();
    await sleep(350);

    // the sheets
    for (const [n, open] of [["place", () => p.locator(".chip").first().click()], ["model", () => p.locator(".chip").nth(1).click()], ["usage", () => p.evaluate(() => window.app.set({ sheet: { is: "use" } }))], ["computers", () => p.locator(".pc").click()]]) {
      await open();
      await sheet.waitFor();
      await sleep(n === "model" ? 900 : 250);
      await looks(n);
      if (n === "computers") {
        await sheet.getByText("Notifications").click();
        await sleep(300);
        await looks("notifications");
        const low = sheet.getByRole("switch", { name: /runs out/ });
        await low.click();
        ok("a switch goes at once", (await low.getAttribute("aria-checked")) === "false");
        await wait("and the computer knows", () => JSON.parse(fs.readFileSync(path.join(s.kept, "phone.json"))).phones.find((x) => x.id === mine.id)?.want.low === false);
      }
      await p.keyboard.press("Escape");
      await sleep(260);
    }

    // a new one from here, with a picture
    const picture = Buffer.from(await p.evaluate(async () => { const c = document.createElement("canvas"); c.width = 3000; c.height = 1200; const x = c.getContext("2d"); x.fillStyle = "#c33"; x.fillRect(0, 0, 3000, 1200); x.fillStyle = "#fff"; x.font = "300px sans-serif"; x.fillText("Error 42", 500, 700); const b = await new Promise((r) => c.toBlob(r, "image/png")); return [...new Uint8Array(await b.arrayBuffer())]; }));
    await p.locator("input[type=file]").setInputFiles([{ name: "Screen shot 1.png", mimeType: "image/png", buffer: picture }, { name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("a note") }]);
    await p.locator(".held .pic").waitFor();
    await wait("both are in the box", async () => (await p.locator(".held button").count()) === 2);
    await looks("files in the box");
    await type_(`Say hello to ${name}`);
    await p.locator(".me .pic").waitFor();
    await wait("the model is asked", () => asked.some((m) => JSON.stringify(m).includes(`Say hello to ${name}`)), 20_000);
    await p.locator(".page:not([data-gone]) .said").getByText("Hello from the stand-in.").waitFor();
    const got = asked.findLast((m) => JSON.stringify(m).includes(`Say hello to ${name}`)).findLast((m) => m.role === "user"), img = got.content.find?.((x) => /image/.test(x.type));
    ok("the picture goes to the model as one", !!img && JSON.stringify(got).includes("notes.txt"), JSON.stringify(got).slice(0, 300));
    const url = img?.image_url?.url ?? "", dim = await p.evaluate(async (u) => { const i = new Image(); i.src = u; await i.decode(); return [i.width, i.height]; }, url);
    ok("no larger than a model looks at", dim[0] === 2000 && dim[1] === 800, dim);
    await wait("the message is there once", async () => (await p.locator(".me").count()) === 1);
    ok("and is seen as one here", (await p.locator(".me .pic").count()) === 1 && (await p.locator(".me .att").count()) === 1);
    ok("the files are not in its name", (await p.locator(".ti > span").first().innerText()) === `Say hello to ${name}`, await p.locator(".ti > span").first().innerText());
    await looks("with a picture");

    // its ID, copied, and a new one that names it: a title in the box and in the message, and what went along
    const now = () => p.locator(".page:not([data-gone])"), field = () => now().locator("textarea").first(), title = `Say hello to ${name}`;
    await p.evaluate(() => { Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (t) => { window.copied = t; } } }); });
    await p.getByLabel("More", { exact: true }).click();
    const copy = sheet.getByRole("button", { name: /Copy chat ID/ });
    await wait("its ID can be copied", () => copy.isEnabled());
    await copy.click();
    const said = await wait("it is copied with its word", () => p.evaluate(() => window.copied)), id = said?.split(" ")[1];
    ok("an ID of five", /^chat [a-kmnp-z2-9]{5}$/.test(said ?? ""), said);
    await text(`Copied “${said}”`).waitFor();
    // the note stands over the box, whatever the box holds, and goes once one writes
    const over = () => p.evaluate(() => { const t = document.querySelector(".toast")?.getBoundingClientRect(), b = [...document.querySelectorAll(".page:not([data-gone]) .comp")].at(-1)?.getBoundingClientRect(); return t && b ? Math.round(b.top - t.bottom) : null; });
    await sleep(300);
    ok("the note is over the box, not on it", (await over()) >= 4, await over());
    await sleep(260);
    await back();
    await sleep(350);
    await p.evaluate(() => { window.app.draft("", "One line\nand another\nand a third"); window.app.set({}); }); await p.evaluate(() => window.app.say("A note")); await sleep(400);
    ok("also over one with more in it", (await over()) >= 4, await over());
    await p.evaluate(() => { window.app.draft("", ""); window.app.set({}); }); await p.evaluate(() => window.app.say("A note")); await sleep(300);
    await field().pressSequentially(`Do it as in ${said}`);
    ok("it goes once one writes", await p.evaluate(() => window.app.toast === null));
    ok("the box has its title, the draft its ID", (await field().inputValue()).replaceAll("\u00a0", " ").trim().endsWith(title) && !(await field().inputValue()).includes(id) && (await p.evaluate(() => window.app.drafts[""])) === `Do it as in ${said}`, [await field().inputValue(), await p.evaluate(() => window.app.drafts[""])]);
    await field().pressSequentially(", not as in chat q8w3z");
    await text("No chat q8w3z on your computer").waitFor();
    const lies = await p.evaluate(() => { const e = document.querySelector(".page:not([data-gone]) textarea"), u = document.querySelector(".page:not([data-gone]) .under"), r = e.getBoundingClientRect(), q = u.getBoundingClientRect(), a = getComputedStyle(e), b = getComputedStyle(u);
      return [...["fontFamily", "fontSize", "lineHeight", "letterSpacing", "whiteSpace", "overflowWrap", "paddingTop", "paddingLeft", "paddingRight"].filter((k) => a[k] !== b[k]).map((k) => [k, a[k], b[k]]), ...(Math.abs(r.left - q.left) > 0.5 || Math.abs(r.top - q.top) > 0.5 || e.clientWidth !== u.clientWidth || e.scrollHeight !== u.scrollHeight ? [[r.left, q.left, r.top, q.top, e.clientWidth, u.clientWidth, e.scrollHeight, u.scrollHeight]] : [])]; });
    ok("its mark lies under the words", !lies.length, lies);
    await looks("a chat in the box");
    for (let i = 0; i < ", not as in chat q8w3z".length + 1; i++) await p.keyboard.press("Backspace");
    ok("one key takes the title whole", (await p.evaluate(() => window.app.drafts[""])) === "Do it as in ", await p.evaluate(() => window.app.drafts[""]));
    await field().pressSequentially(said);
    await p.getByLabel("Send", { exact: true }).click();
    const told = await wait("the summary goes to the model", () => asked.findLast((m) => JSON.stringify(m).includes(`names another conversation by its ID, chat ${id}`)), 20_000);
    ok("with what was said there", JSON.stringify(told).includes("Hello from the stand-in."), JSON.stringify(told).slice(-600));
    await now().locator(".said").getByText("Hello from the stand-in.").waitFor();
    ok("the message has its title", (await now().locator(".me .tz-chat-name").innerText()) === title, await now().locator(".me").innerText());
    await text(/With a summary of that chat, about \d+ tokens/).waitFor();
    const head = () => now().locator(".ti > span").first().innerText();
    if (!(await wait("and so has the screen's", async () => (await head()) === `Do it as in “${title}”`, 5000))) console.log(`  it says: ${await head()}`);
    await looks("a chat in a message");
    await now().locator(".me .tz-chat-name").click();
    await wait("a tap opens it", async () => (await now().locator(".ti > span").first().innerText()) === title);
    await wait("whole", async () => (await now().locator(".me .pic").count()) === 1);
    await sleep(350);

    // an answer with pictures, a diagram and a table: what is near comes, a large one when it is asked for, none from the web
    const web = [], end = () => p.evaluate(() => { const e = document.querySelector(".page:not([data-gone]) .scroll"); e.scrollTop = e.scrollHeight; }), last = p.locator(".page:not([data-gone]) .reply").last();
    p.on("request", (r) => { if (!/^(data|blob):/.test(r.url()) && !r.url().startsWith(site)) web.push(r.url()); });
    await type_("SHOWN: how does it look?");
    await last.getByText("That is all.").waitFor({ timeout: 15_000 });
    await end();
    await last.locator(".fig").first().scrollIntoViewIfNeeded();
    await wait("its pictures come", async () => (await last.locator(".fig img").count()) === 3, 10_000);
    ok("what is far does not", (await last.locator(".fig-row").count()) === 2);
    await last.locator(".fig").nth(4).scrollIntoViewIfNeeded();
    await wait("the others are asked for", async () => (await last.locator(".fig-row").count()) === 4);
    const rows = await last.locator(".fig-row").evaluateAll((l) => l.map((e) => e.innerText.replace(/\s+/g, " ")));
    ok("a large one waits, one that is gone says so, one of the web is an address; a sound says where it plays", rows.length === 4 && /^The bell bell\.wav, plays in tazuna on your computer$/.test(rows[3]) && / 1\.5 MB Load$/.test(rows[0]) && /^Gone .*Try again$/.test(rows[1]) && /example\.com.* Open$/.test(rows[2]), rows);
    await looks("an answer with pictures");
    await last.getByRole("button", { name: "Load", exact: true }).click();
    await wait("the large one, asked for", async () => (await last.locator(".fig img").count()) === 4);
    const viewer = p.locator(".viewer"), at = () => viewer.locator(".sub").innerText();
    await last.locator(".fig > button").nth(1).click();
    await viewer.waitFor();
    await looks("a picture, whole");
    const first = await at();
    await viewer.locator(".ones").evaluate((e) => e.scrollTo({ left: e.clientWidth * 2 }));
    await wait("the next one", async () => (await at()) === "3 of 4");
    ok("the one that was tapped is there first", first === "2 of 4", first);
    const img3 = viewer.locator(".one").nth(2).locator("img"), size = async () => (await img3.boundingBox()).width, fit = await size();
    await img3.dblclick();
    await wait("a double tap makes it larger", async () => (await size()) > fit * 2);
    await img3.dblclick();
    await wait("and another one as it was", async () => Math.abs((await size()) - fit) < 2);
    const was = await p.evaluate(() => window.app.at.c);
    await p.evaluate(() => history.back());
    await wait("the way back closes it", async () => (await viewer.count()) === 0);
    ok("and nothing else", (await p.evaluate(() => window.app.at.c)) === was);
    const cells = () => last.locator("tbody tr td:first-child").allInnerTexts();
    await last.locator("th button, th").nth(1).click();
    await wait("a table sorts", async () => (await cells()).join() !== "unit,browser,lint", 2000);
    await last.getByRole("radio", { name: "Chart" }).click();
    await last.locator(".tz-chart").waitFor();
    await last.locator(".tz-chart").scrollIntoViewIfNeeded();
    await looks("a chart");
    if (own) ok("a diagram is its source, and why", /flowchart LR[^]*The part that draws diagrams did not load/.test(await last.locator(".code-block").innerText()), await last.locator(".code-block").innerText());
    else {
      await last.locator(".tz-draw > button").click();
      await viewer.waitFor();
      await looks("a diagram, whole");
      await p.keyboard.press("Escape");
      await wait("Esc closes it", async () => (await viewer.count()) === 0);
    }
    ok("nothing of it came from the web", !web.length, web);

    // a question
    await type_("PUSH it");
    await p.locator(".dock").waitFor({ timeout: 15_000 });
    await sleep(700);
    await looks("a question");
    await p.locator(".dock").getByRole("button", { name: "Decline" }).click();
    await wait("the box is back", async () => (await p.locator(".dock:not([data-gone])").count()) === 0);

    // the network goes: what is here stays, also in a page that is opened anew, and what is written waits
    await sleep(300);
    await wait("the page is kept", () => p.evaluate(async () => !!navigator.serviceWorker.controller || (await navigator.serviceWorker.ready, !!(await caches.keys()).length)));
    if (name === "iphone") await p.evaluate(() => window.app.line.ws.close()); // (WebKit here does not drop what is open)
    await c.setOffline(true);
    await p.evaluate(() => { const l = window.app.line; l.pc.url = l.pc.url.replace(/:\d+/, ":9"); l.ws?.close(); });
    await text(/can't be reached|This phone is offline/).waitFor({ timeout: 15_000 });
    await type_("Say hello when you are back");
    await text("Goes when your computer is back").waitFor();
    await looks("away");
    if (name === "android") {
      await p.reload();
      await p.locator(".row, .ban").first().waitFor();
      ok("opened without a network it shows what was", (await p.locator(".row").count()) > 0);
    }
    await c.setOffline(false);
    if (name === "android") await p.evaluate(() => window.app.again());
    else await p.evaluate((u) => { window.app.line.pc.url = u; window.app.again(); }, `${site.replace("http", "ws")}/ws`);
    await wait("back, it goes", () => asked.some((m) => JSON.stringify(m.at(-1)).includes("Say hello when you are back")), 20_000);

    if (name === "android") {
      // told while nobody looks: what its service worker makes of it
      // (its worker as it is now: the browser ends one that has nothing to do, and one that ended never answers)
      const cdp = await c.newCDPSession(p), soon = (x) => Promise.race([x, sleep(6000).then(() => { throw new Error("the worker does not answer"); })]);
      let worker = c.serviceWorkers().at(-1);
      c.on("serviceworker", (x) => { worker = x; });
      let reg = null;
      cdp.on("ServiceWorker.workerRegistrationUpdated", (e) => { reg = e.registrations.at(-1)?.registrationId ?? reg; });
      await c.grantPermissions(["notifications"], { origin: site });
      await cdp.send("ServiceWorker.enable");
      await wait("its worker", () => reg);
      // (this browser has no place to show one: what it would show is kept)
      await wait("a worker", () => worker);
      await soon(worker.evaluate(() => { self.shown = []; self.registration.showNotification = async (title, o) => { self.shown.push({ title, ...o }); }; }));
      const tell = async (v) => { await cdp.send("ServiceWorker.deliverPushMessage", { origin: site, registrationId: reg, data: typeof v === "string" ? v : JSON.stringify(v) }); await sleep(250); return soon(worker.evaluate(() => self.shown.map((n) => [n.title, n.body]))); };
      const c1 = w.view.session_id, is = async (what, v, want) => { const l = await tell(v); ok(what, l.some((n) => JSON.stringify(n) === JSON.stringify(want)), l); };
      await is("a command", { k: "ask", p: mine.id, tool: "bash", what: "git push origin fix/retry-clock", t: "Fix the flaky retry test", c: "x1", n: 1 }, ["Allow a shell command?", "git push origin fix/retry-clock\nFix the flaky retry test"]);
      await is("a question", { k: "ask", p: mine.id, tool: "AskUserQuestion", q: "Which one?", t: "Limits", c: "x2", n: 2 }, ["Which one?", "Limits"]);
      await is("a reply", { k: "done", p: mine.id, t: "Nightly tests", b: "**1 of 412** failed.", ok: true, c: c1, n: 0 }, ["Nightly tests", "1 of 412 failed."]);
      await is("what runs low", { k: "low", p: mine.id, t: "OpenRouter", left: 1.5 }, ["OpenRouter: $1.50 left", "Requests to it stop when it is used up."]);
      await is("one of a later tazuna", { k: "new", t: "Something", b: "else" }, ["Something", "else"]);
      ok("one that cannot be read shows something too", (await tell("no json")).some((n) => n[0] === "tazuna"));
      await soon(worker.evaluate(() => { const n = self.shown.find((x) => x.title === "Nightly tests"), e = new Event("notificationclick"); self.dispatchEvent(Object.defineProperties(e, { notification: { value: { ...n, close() {} } }, waitUntil: { value: (x) => x.catch(() => {}) } })); }));
      await text("What changed").waitFor();
      ok("a tap leads to its conversation", (await p.evaluate(() => window.app.at.c)) === c1);
      await p.goto(`${site}/?check=2#o=${encodeURIComponent(JSON.stringify({ p: mine.id, use: true }))}`);
      await sheet.waitFor();
      ok("also where the page was closed", (await p.evaluate(() => window.app.sheet?.is)) === "use" && !(await p.evaluate(() => location.hash)));
    }

    // a screen left while it scrolls: the scroll can still be told of then, and the list opens again where it was
    const place = await p.evaluate(async () => {
      const a = window.app, on = () => document.querySelector(".page:not([data-gone]) .scroll"), rest = () => new Promise((r) => setTimeout(r, 120)), home = () => a.go({ page: "home" }, "", false);
      a.set({ sheet: null }); home(); await rest();
      on().style.paddingBottom = "3000px"; on().scrollTop = 200; await rest();
      const first = a.scrolled, { ids: [c], dir } = a.home.list[0];
      on().scrollTop = 300; a.go({ page: "talk", c, dir }, "", false); await rest();
      const then = a.scrolled;
      on().style.paddingBottom = "3000px"; on().scrollTop = 200; home(); await rest();
      a.scrolled = 0;
      return [first, then];
    });
    ok("a screen left while it scrolls: the list keeps its place", place[0] > 100 && place[1] > 100, place);
    ok("and nothing goes wrong", !errors.length, errors);

    // what is at work has the ring in the list, and loses it at its end
    const z = s.openWindow();
    await wait("another window", () => z.view);
    for (const v of [{ op: "model", ...MODEL }, { op: "mode", mode: "auto" }, { op: "send", text: `${name} waits SLOW` }]) z.say(v);
    await p.evaluate(() => { window.app.set({ sheet: null }); window.app.go({ page: "home" }, "", false); });
    const its = p.locator(".page:not([data-gone]) .row", { hasText: `${name} waits` }), ring = its.locator(".ring");
    await wait("what works has a ring that turns", async () => (await ring.count()) === 1 && (await ring.evaluate((e) => e.getAnimations().length)) === 1);
    await looks("at work");
    z.say({ op: "interrupt" });
    await wait("and none once it ended", async () => (await its.count()) === 1 && (await ring.count()) === 0);
    z.say({ op: "quit" });

    // nothing moves where the phone asks for that
    const still = await c.newPage();
    await still.emulateMedia({ reducedMotion: "reduce" });
    await still.goto(`${site}/?here&check`);
    await still.locator(".row").first().waitFor();
    const moved = await still.evaluate(async () => { let n = 0; const look = () => (n = Math.max(n, document.getAnimations().length)); document.querySelector(".row").click(); for (let i = 0; i < 12; i++) { await new Promise((r) => requestAnimationFrame(r)); look(); } window.app.set({ sheet: { is: "pc" } }); for (let i = 0; i < 12; i++) { await new Promise((r) => requestAnimationFrame(r)); look(); } return n; });
    ok("nothing moves with reduced motion", moved === 0, moved);
    // a very small phone
    await still.setViewportSize({ width: 320, height: 568 });
    await still.evaluate(() => window.app.go({ page: "home" }, "", false));
    await sleep(200);
    const wide = await still.evaluate(() => [...document.querySelectorAll(".page:not([data-gone]) .tools > *, .page:not([data-gone]) header > *, .gz")].filter((e) => { const r = e.getBoundingClientRect(); return r.right > innerWidth || r.left < 0; }).map((e) => e.className));
    ok("320 px hold it", !wide.length, wide);
    if (shots) await still.screenshot({ path: `${shots}/${name}-small.png`, scale: "css" });

    const home = await c.newPage();
    await home.goto(`${site}/?here&check`);
    await home.locator(".row").first().waitFor();
    const { width, height } = home.viewportSize(), keys = async (h) => { await home.setViewportSize({ width, height: h }); await sleep(150); return home.evaluate(() => document.documentElement.classList.contains("keys")); };
    ok("a keyboard that shrinks the page is known as one", JSON.stringify([await keys(height - 300), await keys(height)]) === "[true,false]");
    await home.close();
    await still.close();
  } catch (e) { ok("runs through", false, e.stack?.slice(0, 700)); await shot("last").catch(() => {}); }
  return async () => {
    // (the other phone's newer pages came here too: one may be taking over right now)
    const keeps = async (n = 5) => p.evaluate(() => !!navigator.serviceWorker?.controller).catch(async (e) => { if (!n) throw e; await sleep(400); return keeps(n - 1); });
    if (web && !(await keeps())) ok("(this browser keeps no page here: a newer one is not looked at)", true);
    else if (web) try {
      // a newer page is there when the user comes back: it takes over where they were, but not under their finger, nor while a picture is held
      await p.goto(`${site}/?here&check`);
      await p.locator(".row").first().waitFor();
      const c = await p.evaluate(() => { const a = window.app, { ids: [c], dir } = a.home.list[0]; a.go({ page: "talk", c, dir }, "", false); return c; });
      let n = 0;
      const newer = () => { n++; for (const f of ["index.html", "sw.js"]) { const at = path.join(web, f), t = fs.readFileSync(at, "utf8").replace(/\n?(<!--|\/\/)newer .*$/, ""); fs.writeFileSync(at, `${t}\n${f === "sw.js" ? "//newer " + name + n : `<!--newer ${name}${n}-->`}`); } };
      const comes = (touch) => p.evaluate((touch) => { for (const v of ["hidden", "visible"]) { Object.defineProperty(document, "visibilityState", { configurable: true, get: () => v }); document.dispatchEvent(new Event("visibilitychange")); } if (touch) dispatchEvent(new PointerEvent("pointerdown")); }, touch);
      const is = async () => p.evaluate(() => [[...document.childNodes].concat([...document.body.childNodes]).filter((x) => x.nodeType === 8).map((x) => x.data).join(), window.app?.at?.c]).catch(() => []), shown = async (k) => { const [t, at] = await is(); return t === `newer ${name}${k}` && at === c; };
      newer(); await comes(false);
      await wait("a newer page takes over where one was, as one comes back", () => shown(1), 8000);
      newer(); await comes(true); await sleep(2500);
      ok("not under a finger", await shown(1), await is());
      await p.evaluate((c) => { window.app.atts[c] = [{ id: "x", name: "x.png", size: 1, image: false }]; }, c);
      await comes(false); await sleep(600);
      ok("nor while a picture is held", await shown(1), await is());
      await p.evaluate((c) => { window.app.atts[c] = []; }, c);
      await comes(false);
      await wait("and then it does", () => shown(2), 8000);
      // what an iPhone puts on its Home Screen is the page as it stands: the newest, with the code of the link opened last
      const ip = await (await b.newContext({ ...pw.devices["iPhone 15"] })).newPage(), link = (x) => `${site}/#c=${x.repeat(22)}`, at = () => ip.evaluate(() => [[...document.childNodes].concat([...document.body.childNodes]).filter((x) => x.nodeType === 8).map((x) => x.data).join(), location.hash.slice(3, 4), !!window.was]).catch(() => []);
      await ip.goto(link("a"));
      await ip.getByText("Put tazuna on your Home Screen").waitFor();
      await wait("(the browser keeps it)", () => ip.evaluate(() => !!navigator.serviceWorker.controller));
      newer();
      await ip.goto("about:blank"); await ip.goto(link("b"));
      await wait("a page the browser kept makes way before it is put on a Home Screen", async () => { const [t, x] = await at(); return t === `newer ${name}3` && x === "b"; }, 8000);
      await ip.evaluate((h) => { window.was = 1; location.hash = h; }, link("c").split("#")[1]);
      await wait("and so does one with the code from before", async () => { const [, x, was] = await at(); return x === "c" && was === false; }, 8000);
    } catch (e) { ok("a newer page", false, e.stack?.slice(0, 500)); }
    ok("no errors in the page", !errors.length, errors);
    await b.close();
  };
}

const ends = await Promise.all([["iphone", pw.webkit, "iPhone 15", false], ["android", pw.chromium, "Pixel 7", true]].filter(([n]) => !process.env.ONLY || process.env.ONLY === n).map((a) => phone(...a)));
for (const end of ends) await end();
push.stop();
await s.stop();
if (web) fs.rmSync(web, { recursive: true, force: true });
console.log(wrong.length ? `${wrong.length} wrong` : "all right");
process.exit(wrong.length ? 1 : 0);
