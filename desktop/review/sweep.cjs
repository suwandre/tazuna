// The design sweep: the desktop app on test data (review/mock.js), every screen, menu and state worth a look, in dark and
// light and at three window sizes, as PNGs to go through before a release. Design review 4 (2026-11-19) found a menu cut
// off and a raw error that the main screens alone had not shown.
//
//   npm run dev                                   # the app on localhost:1420
//   node review/sweep.cjs [http://localhost:1420] [out dir]   # needs playwright: npx playwright install chromium
//   ENGINE=webkit node review/sweep.cjs …         # in WebKit (the Mac app's engine); ONLY=rows: the window's rows alone,
//                                                 # ONLY=steps: a step's insides (diffs, code, gutters) alone
//
// BASE may be a built copy too (vite build --base ./, with review/mock.js loaded before the app).
const chromium = require(process.env.PW || "playwright")[process.env.ENGINE || "chromium"];
const fs = require("fs"), path = require("path");
const BASE = process.argv[2] || "http://localhost:1420", OUT = process.argv[3] || "/tmp/tazuna-sweep";
const MOCK = fs.readFileSync(path.join(__dirname, "mock.js"), "utf8");
// Tauri's drag script (tauri 2.12.5, src/window/scripts/drag.js) as far as the page sees it: a press on a drag region stops at
// the document
const DRAG = `document.addEventListener("mousedown", (e) => { for (const el of e.composedPath()) { if (!(el instanceof HTMLElement)) continue; const a = el.getAttribute("data-tauri-drag-region");
  const click = /^(A|BUTTON|INPUT|SELECT|TEXTAREA|LABEL|SUMMARY)$/.test(el.tagName) || (el.hasAttribute("tabindex") && el.getAttribute("tabindex") !== "-1");
  if (click && a === null) return; if (a === null) continue; if (a === "false") return; if (a === "deep" || el === e.composedPath()[0]) { e.preventDefault(); e.stopImmediatePropagation(); } return; } });`;
// the traffic lights, drawn where tauri.conf.json's trafficLightPosition ({x: 20, y: 30}) puts them in the real window, as
// measured there on macOS 26 (design review 12): 13 px, 23 px apart, x 20..80, centred on y 28
const LIGHTS = `;addEventListener("DOMContentLoaded", () => { const d = document.createElement("div"); d.style.cssText = "position:fixed;left:20.5px;top:21.5px;z-index:99;display:flex;gap:10px;pointer-events:none";
  d.innerHTML = ["#ff5f57", "#febc2e", "#28c840"].map((c) => \`<i style="width:13px;height:13px;border-radius:50%;background:\${c};box-shadow:inset 0 0 0 .5px #0003"></i>\`).join(""); document.body.append(d); });`;
fs.mkdirSync(OUT, { recursive: true });
const log = [];
const SHEET = process.env.GROUND === "sheet";
(async () => {
  const browser = require("./tiles.cjs")(await chromium.launch(), (name, _, what) => log.push(`FAIL ${name}: ${what}`));
  const ctxOf = async ({ theme = "dark", w = 1280, h = 800, setup = true, extra = "", mac = false, win = false, scale = 1, motion = "no-preference", sheet = SHEET } = {}) => {
    // a Linux agent: on a Mac one the app leaves its shortcuts to the native menus, which a browser does not have. `mac`:
    // a Mac's agent all the same, for the title bar's row (the overlay's traffic lights drawn where the real window has them).
    // `scale` 2: a Retina screen's device pixels; `motion` "reduce": reduced motion
    const ctx = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: theme, userAgent: "Mozilla/5.0 (X11; Linux x86_64) Chrome/140", deviceScaleFactor: scale, reducedMotion: motion });
    // `win`: a Windows agent (the terminal's Windows ways)
    await ctx.addInitScript(mac ? MOCK.replace("X11; Linux x86_64) Chrome/140", "Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15") + (process.env.LIGHTS === "0" ? "" : LIGHTS)
      : win ? MOCK.replace("X11; Linux x86_64", "Windows NT 10.0; Win64; x64") : MOCK);
    // the terminal as a tab of the work panel (its place under the conversation: around.cjs)
    await ctx.addInitScript('if (window === window.top) localStorage.getItem("tazuna.terminal-at") ?? localStorage.setItem("tazuna.terminal-at", "side")');
    // (the rows by name, in the sidebar that always shows them; the slim one and what floats at the right have checks of their own)
    await ctx.addInitScript('if (window === window.top) localStorage.getItem("tazuna.sidebar") ?? localStorage.setItem("tazuna.sidebar", "full")');
    // GROUND=sheet: the look until 0.40, which stays as a choice (`sheet`: for checks that read the strip at the message box beside
    // an open work panel: on one ground the panel has the figures then)
    if (sheet) await ctx.addInitScript('if (window === window.top) localStorage.getItem("tazuna.ground") ?? localStorage.setItem("tazuna.ground", "sheet")');
    if (extra) await ctx.addInitScript(extra);
    // (what a step looks for and is not there costs it seconds, not half a minute)
    const p = await ctx.newPage(); p.errs = []; p.setDefaultTimeout(6000);
    p.on("pageerror", (e) => p.errs.push(String(e)));
    // (in the blank page's place, not after it: the app has no page behind it either, and WebKit's Backspace goes back one)
    await Promise.all([p.waitForURL((u) => String(u).startsWith(BASE)), p.evaluate((u) => { setTimeout(() => location.replace(u)); }, BASE)]);
    await p.evaluate(([t, s]) => { if (s) localStorage.setItem("tazuna.setup", "1"); else { localStorage.removeItem("tazuna.setup"); sessionStorage.setItem("tz.firstRun", "1"); } localStorage.setItem("tazuna.theme", t); }, [theme, setup]);
    await p.reload(); await p.waitForTimeout(1100);
    return [ctx, p];
  };
  // a box without a scrollbar that slid: the browser moves those by its own hand (what is in them takes the keyboard, or is
  // brought into view), and nothing brings them back
  const slid = (p) => p.evaluate(() => [...document.querySelectorAll("*")].filter((e) => (e.scrollTop > 0 && getComputedStyle(e).overflowY === "hidden") || (e.scrollLeft > 0 && getComputedStyle(e).overflowX === "hidden"))
    .map((e) => `${e.tagName.toLowerCase()} "${String(e.className).slice(0, 60)}" by ${e.scrollTop || e.scrollLeft} px`));
  const step = async (p, name, fn) => {
    try { await fn(); await p.waitForTimeout(350); await p.screenshot({ path: `${OUT}/${name}.png` }); const off = await slid(p); if (off.length) throw new Error(`slid: ${off.join(", ")}`); log.push(`ok ${name}`); }
    // (a click that never came says what stood over its place)
    catch (e) { log.push(`FAIL ${name}: ${String(e).split("\n")[0]}${/Timeout/.test(String(e)) ? ` ${(/<.{0,160}intercepts pointer events/.exec(String(e)) ?? /waiting for .{0,160}/.exec(String(e)) ?? [""])[0]}` : ""}`); }
  };
  const side = (p) => p.locator("aside[aria-label=Conversations]");
  const open = async (p, title) => { await side(p).locator(`a[title^="${title}"]`).first().click({ timeout: 4000 }); await p.waitForTimeout(800); };
  const esc = async (p) => { await p.keyboard.press("Escape"); await p.waitForTimeout(250); };
  // the work panel open, whether it was (it stays open from one conversation to another, and over a reload)
  const panelUp = async (p) => { const b = p.getByTitle(/^Open the work panel/); if (await b.count()) await b.click(); };
  // the side chat ended by its × (the header's button only puts it aside): with something said in it, it asks first
  const sideShut = async (p) => { await p.getByRole("button", { name: "Close the side chat" }).click(); await p.waitForTimeout(200);
    const yes = p.locator("aside[aria-label='Side chat']").getByRole("button", { name: "Close", exact: true }); if (await yes.count()) await yes.click(); await p.waitForTimeout(500); };
  // the conversation's numbers in the status bar (Settings › Appearance; they are the composer's strip by default): its
  // "this chat" opens the conversation's receipt
  const toBar = (p) => p.evaluate(() => { localStorage.setItem("tazuna.numbers", "bar"); window.dispatchEvent(new Event("tz-looks")); });
  // design review 12 (A2 and B3 of mockups/v9.html): the window's one top row, and the work panel open beside the reading
  // column (it keeps its left edge) or, where that leaves under 580 px of text, over the conversation; at the window's sizes
  // (960 is its least; 760 for the browser), on a Mac's agent, and on Linux's where there are no traffic lights
  const at = (p) => p.evaluate(() => {
    const r = (e) => e && e.getBoundingClientRect(), main = r(document.querySelector("main")), msg = r(document.querySelector("[data-msg]")), box = r(document.querySelector("[data-composer]"));
    const head = r(document.querySelector("main > header")), brand = r(document.querySelector("aside[aria-label=Conversations] > div")), pop = r(document.querySelector("div[data-panel]"));
    const rail = r(document.querySelector("aside[aria-label='The work']"));
    return `header ${head ? `${Math.round(head.top)}..${Math.round(head.bottom)} (row ${(head.top + head.height / 2 - 0.5).toFixed(1)})` : "none"}, brand row ${brand ? (brand.top + 8 + (brand.height - 8) / 2).toFixed(1) : "none"}`
      + `, column ${msg ? `${Math.round(msg.left - main.left)} in, ${Math.round(msg.width - 56)} text` : "none"}, box ${box ? `${Math.round(box.left - main.left)} in, ${Math.round(box.width)}` : "none"}`
      + `, panel ${pop ? "over" : rail && rail.width > 0 && main.right < innerWidth - 100 ? "beside" : "shut"}`;
  });
  // a model or effort picked shows at once, while the core takes its time (1.5 s here; 0.6-1.8 s on a Windows PC, the user
  // 2026-12-22), and stays; a pick the core never confirms (refused) goes back after 6 s. ONLY=pick: these alone
  if (!process.env.ONLY || process.env.ONLY === "pick") {
    const must = (ok, what) => { if (!ok) throw new Error(what); };
    const SLOW = `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T), emit = T.emit.bind(T), last = {};
      T.emit = (e, p) => { if (p?.msg?.type === "view") last[p.tid] = p.msg; return emit(e, p); };
      window.__now = { model: "claude-opus-5-5", effort: "high" };
      const row = (model, label) => ({ model, label, place: "Claude · subscription", provider: "Claude", url: null, key_env: null, efforts: ["low", "medium", "high", "max"],
        effort: "medium", price: "plan", bench: "", why_not: null, current: window.__now.model === model });
      const later = (tid, f) => { if (!window.__refuse) setTimeout(() => { f(); T.view(tid, { ...last[tid], from: 0, model: window.__now.model, effort: window.__now.effort }); }, 1500); };
      T.invoke = async (c, a) => {
        const op = c === "op" && a?.msg?.op;
        if (op === "models") { setTimeout(() => T.emit("tazuna-view", { tid: a.tid, msg: { type: "models", rebuild: null, choices: [row("claude-opus-5-5", "Opus 5.5"), row("claude-sonnet-5-6", "Sonnet 5.6")] } }), window.__refuse ? 10 : 1500); return null; }
        if (op === "model") { later(a.tid, () => { window.__now = { model: a.msg.model, effort: a.msg.effort ?? "medium" }; }); return null; }
        if (op === "effort") { later(a.tid, () => { window.__now = { ...window.__now, effort: a.msg.effort }; }); return null; }
        return inv(c, a);
      }; })();`;
    const [ctx, p] = await ctxOf({ extra: SLOW });
    // one pill for model and effort ("Sonnet 5.6, medium" on the start page), the levels at the picker's top (since desktop 0.1.70)
    const modelPill = p.locator('[data-composer] button[title="Model and effort"]').first();
    const shown = async () => (await modelPill.innerText()).replace(/[\s,]+/g, " ").trim();
    // the list in first, as the window has it after a launch
    await p.evaluate(() => window.__TAURI_INTERNALS__.invoke("op", { tid: "", msg: { op: "models" } })); await p.waitForTimeout(1800);
    await step(p, "pick-model-at-once", async () => {
      await modelPill.click(); await p.getByLabel("Search models and providers").fill("sonnet 5.6"); await p.keyboard.press("Enter");
      await p.waitForTimeout(100); const now = await shown();
      must(/^Sonnet 5\.6 medium$/.test(now), `100 ms after the pick: ${now}`);
      await p.waitForTimeout(2500); must(/^Sonnet 5\.6 medium$/.test(await shown()), `once the core switched: ${await shown()}`);
      log.push(`pick: ${now} at once`);
    });
    await step(p, "pick-effort-at-once", async () => {
      await modelPill.click(); await p.getByRole("radio", { name: "Low" }).click();
      await p.waitForTimeout(100); must(/^Sonnet 5\.6 low$/.test(await shown()), `100 ms after the effort: ${await shown()}`);
      await p.keyboard.press("Escape");
      await p.waitForTimeout(2000); must(/^Sonnet 5\.6 low$/.test(await shown()), `once the core switched: ${await shown()}`);
    });
    await step(p, "pick-refused-goes-back", async () => {
      await p.evaluate(() => { window.__refuse = true; });
      await modelPill.click(); await p.getByLabel("Search models and providers").fill("opus 5.5"); await p.keyboard.press("Enter");
      await p.waitForTimeout(100); must(/^Opus 5\.5 /.test(await shown()), `100 ms after the pick: ${await shown()}`);
      await p.waitForTimeout(6500); must(/^Sonnet 5\.6 low$/.test(await shown()), `6.6 s after a pick the core never took: ${await shown()}`);
    });
    await ctx.close();
    if (process.env.ONLY === "pick") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  // the receipt's numbers and the work panel's Stats (the user, 2026-11-25, mockups/v11.html): a plan run's receipt with its
  // time to first token, speed, the cache's share and a totals row (wide, then narrow: speed goes first, then TTFT, the
  // share stays), the plan footers (a plan's provider, Claude's, one with no reference price), the Stats over this turn and
  // the conversation in both themes, beside and over the conversation, a sparkline's tip by pointer and by keyboard, the data
  // marks in `live` under every accent, the numbers tweening while a reply runs (jumping under reduced motion), and the usage
  // page's plans by provider. ONLY=stats: these alone
  if (!process.env.ONLY || process.env.ONLY === "stats") {
    const must = (ok, what) => { if (!ok) throw new Error(what); };
    const VIBE = "Make the request logger";
    const slip = (p) => p.evaluate(() => { const s = [...document.querySelectorAll(".tz-slip")].pop(), shown = (e) => getComputedStyle(e).display !== "none", t = s.querySelector("table");
      return { cols: [...s.querySelectorAll("th")].filter(shown).map((e) => e.textContent).join(","), total: [...s.querySelectorAll("tr")].pop().innerText.replace(/\s+/g, " ").trim(),
        text: s.innerText, over: t ? t.scrollWidth - s.clientWidth + 32 : 0, width: Math.round(s.getBoundingClientRect().width) }; });
    const stats = (p) => p.evaluate(() => { const s = document.querySelector("section[aria-label=Stats]"); if (!s) return null;
      const tile = (l) => [...s.querySelectorAll("div")].find((d) => d.textContent === l && d.className.includes("text-faint"))?.nextElementSibling?.textContent;
      const probe = document.createElement("i"); probe.style.color = "var(--live)"; s.append(probe); const live = getComputedStyle(probe).color; probe.remove();
      const cut = [...s.querySelectorAll(".truncate")].filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.textContent);
      const sub = [...s.querySelectorAll("div")].find((d) => d.textContent === "Cost" && d.className.includes("text-faint"))?.nextElementSibling?.nextElementSibling?.textContent ?? null;
      return { under: [...(s.closest("aside")?.querySelectorAll("section, [role=region]") ?? [])].indexOf(s), in: tile("In"), out: tile("Out"), cost: tile("Cost"), costSub: sub, calls: tile("Calls"), text: s.innerText.replace(/\s+/g, " "),
        strokes: (() => { const dots = [...s.querySelectorAll("path.fill-live")]; return dots.length ? dots.map((e) => getComputedStyle(e).fill) : [...s.querySelectorAll("path")].map((e) => getComputedStyle(e).stroke); })(), live, wide: s.scrollWidth - s.clientWidth, cut,
        tip: s.querySelector(".tz-float")?.textContent ?? null }; });
    for (const theme of ["dark", "light"]) {
      const [ctx, p] = await ctxOf({ theme, w: 1440, h: 900 }), T = `${theme[0]}-stats`;
      await open(p, VIBE);
      await step(p, `${T}-receipt-wide`, async () => { await p.getByTitle(/^The receipt:/).first().click(); await p.waitForTimeout(500);
        const r = await slip(p); log.push(`${T} receipt: ${r.width} px, ${r.cols} | ${r.total}`);
        must(r.cols === "Call,In,Cached,Out,TTFT,Speed,Time,Price" && r.over <= 0, `wide receipt: ${JSON.stringify(r)}`);
        must(/^Total 1\.2M 1\.1M ?87\.1% 8\.7k 0\.9 s ?med 225 t\/s 49 s \$0\.064$/.test(r.total), `totals row: ${r.total}`);
        must(r.text.includes("Total at Mistral Vibe's API prices") && /On your Mistral Vibe plan\s+not billed/.test(r.text) && !r.text.includes("Paid"), `the plan's footer: ${r.text}`); });
      // the receipt's close (the user's recording, 2026-11-26): the fold shrinks and fades to nothing, never flashing back
      // at full height for a frame before it goes (the finished animation had let go of the body before React took it out)
      await step(p, `${T}-receipt-close`, async () => {
        const frames = await p.evaluate(async () => {
          const out = [];
          const t0 = performance.now();
          document.querySelector("button[title^='The receipt:']").click();
          const sample = () => {
            const e = document.querySelector(".scroll-mb-10");
            out.push(e ? { h: e.getBoundingClientRect().height, op: Number(getComputedStyle(e).opacity) } : null);
            if (performance.now() - t0 < 400) requestAnimationFrame(sample);
          };
          requestAnimationFrame(sample);
          await new Promise((r) => setTimeout(r, 450));
          return out;
        });
        const gone = frames.findIndex((f) => f === null), before = frames.slice(0, gone).filter(Boolean);
        log.push(`${T} close: ${before.map((f) => `${Math.round(f.h)}@${f.op.toFixed(2)}`).join(" ")} then gone`);
        must(gone > 3, `the fold never went: ${JSON.stringify(frames)}`);
        // once small and faint it stays small and faint: no frame back at full height or opacity on the way out
        const small = before.findIndex((f) => f.h < 40);
        must(small >= 0 && before.slice(small).every((f) => f.h < 40 && f.op < 0.2), `the close flashed back: ${JSON.stringify(before)}`);
        await p.getByTitle(/^The receipt:/).first().click(); await p.waitForTimeout(400); // open again for what follows
      });
      // the Stats beside the conversation (1440): this turn, then the conversation
      await step(p, `${T}-turn`, async () => { await panelUp(p); await p.waitForTimeout(700);
        const s = await stats(p); log.push(`${T} turn: ${JSON.stringify(s)}`);
        must(s && s.calls === "3" && s.in === "469.9k" && s.out === "910" && s.text.includes("at API prices, not billed") && s.text.includes("t/s") && !/tok\/s|\d \/s/.test(s.text), `this turn: ${JSON.stringify(s)}`);
        must(s.wide <= 0 && !s.cut.length && s.strokes.length === (SHEET ? 3 : 7) && s.strokes.every((c) => c === s.live), `fit and colour: ${JSON.stringify(s)}`); });
      await step(p, `${T}-conversation`, async () => { await p.getByRole("radio", { name: "Conversation" }).click(); await p.waitForTimeout(300);
        const s = await stats(p); must(s.calls === "11" && s.in === "1.7M", `the conversation: ${JSON.stringify(s)}`);
        // two shares of the cache that differ: of all the tokens (In), and call by call; each says which it is
        must(/% (from cache|cached) overall/.test(s.text) && /Cached per call [\d.]+% median [\d.]+%/.test(s.text) && s.wide <= 0 && !s.cut.length, `the cache's two shares: ${s.text}`); });
      // the pointer over the speed line: a crosshair and "call N: 219 t/s"; the keyboard on the first line: the arrows
      await step(p, `${T}-hover`, async () => { const g = p.locator("[role=group][aria-label^='Writing speed']"), b = await g.boundingBox();
        await p.mouse.move(b.x + b.width * 0.42, b.y + b.height / 2); await p.waitForTimeout(150);
        const s = await stats(p); log.push(`${T} tip: ${s.tip}`); must(/^call \d+: \d+ t\/s$/.test(s.tip ?? ""), `the speed's tip: ${s.tip}`); });
      await step(p, `${T}-keys`, async () => { await p.mouse.move(700, 450); await p.locator("[role=group][aria-label^='Time to first token']").focus(); await p.keyboard.press("ArrowLeft");
        const label = await p.evaluate(() => document.activeElement.getAttribute("aria-label")), s = await stats(p);
        must(label.replace("10, ", "10: ") === "Time to first token: call 10: 0.8 s" && s.tip === "call 10: 0.8 s", `keys: ${label} | ${s.tip}`); });
      await p.keyboard.press("Tab");
      // every accent: the lines stay live, never the accent
      for (const accent of ["indigo", "jade", "amber", "rose", "graphite"]) await step(p, `${T}-accent-${accent}`, async () => {
        await p.evaluate((a) => { document.documentElement.dataset.accent = a; }, accent); await p.waitForTimeout(100);
        const s = await stats(p); must(s.strokes.every((c) => c === s.live), `${accent}: ${JSON.stringify([s.strokes, s.live])}`); });
      await p.evaluate(() => { delete document.documentElement.dataset.accent; });
      // live: a reply plays call by call; the numbers move over ~450 ms (sampled), the newest point grows in
      for (const motion of ["no-preference", "reduce"]) {
        const [c2, q] = motion === "reduce" ? await ctxOf({ theme, w: 1440, h: 900, motion }) : [null, p], M = motion === "reduce" ? `${T}-still` : `${T}-live`;
        if (c2) { await open(q, VIBE); await q.getByTitle(/^Open the work panel/).click(); await q.waitForTimeout(700); }
        else { await q.getByRole("radio", { name: "This turn" }).click(); }
        await q.evaluate(() => { window.__PLAY__.start(); }); await q.waitForTimeout(300);
        await q.evaluate(() => { window.__PLAY__.next(); }); await q.waitForTimeout(800);
        await step(q, M, async () => {
          const seen = await q.evaluate(async () => { const out = (() => { const s = document.querySelector("section[aria-label=Stats]"); return [...s.querySelectorAll("div")].find((d) => d.textContent === "Out" && d.className.includes("text-faint")).nextElementSibling; })();
            window.__PLAY__.next(); const vals = []; const t0 = performance.now();
            while (performance.now() - t0 < 700) { vals.push(out.textContent); await new Promise((r) => setTimeout(r, 30)); }
            return vals; });
          await q.screenshot({ path: `${OUT}/${M}-before-end.png` });
          const distinct = [...new Set(seen)];
          log.push(`${M}: Out ${distinct.join(" → ")}`);
          must(seen[seen.length - 1] === "2.2k", `${M}: ended at ${seen[seen.length - 1]}`);
          must(motion === "reduce" ? distinct.length <= 2 && seen[3] === "2.2k" : distinct.length >= 4, `${M}: ${distinct.join(" → ")}`);
        });
        // a frame mid-way through the next call's tween
        await q.evaluate(() => { window.__PLAY__.next(); }); await q.waitForTimeout(120); await q.screenshot({ path: `${OUT}/${M}-mid.png` });
        await q.waitForTimeout(600); await q.evaluate(() => { window.__PLAY__.end(); }); await q.waitForTimeout(400);
        await step(q, `${M}-ended`, async () => { const s = await stats(q); must(s.calls === "3" && !s.text.includes("live") && s.cost.startsWith("$"), `after the reply: ${JSON.stringify(s)}`); });
        if (c2) await c2.close();
      }
      // the review of 2026-11-25: a reply running after plan turns is "so far" in the conversation, never "not billed"; a
      // switch of scope during a reply jumps; running calls without their model, or on a plan with no reference price, have
      // no cost ("–", never $0)
      const running = (calls) => p.evaluate((cs) => window.__MOCK__.emit("p6", (v) => ({ ...v, activity: "Tool", blocks: [...v.blocks, { kind: "prompt", text: "And the README" }],
        calls: [...v.calls, ...cs.map((c) => ({ block: v.blocks.length + 1, fresh: 900, cached: 157000, out: 120, first_ms: 800, tps: 210, total_ms: 1500, role: null, ...c }))] })), calls);
      await step(p, `${T}-paid-after-plan`, async () => { await running([{ cost: 0.01, model: "deepseek-v4.1-flash", provider: "SubRouter" }]); await p.waitForTimeout(300);
        await p.getByRole("radio", { name: "Conversation" }).click(); await p.waitForTimeout(600);
        const s = await stats(p); log.push(`${T} a paid reply after plan turns: ${s.cost} · ${s.costSub}`); must(s.costSub === "so far" && s.cost === "$0.079", `paid after plan: ${JSON.stringify(s)}`); });
      await step(p, `${T}-scope-jump`, async () => {
        const seen = await p.evaluate(async () => { const s = document.querySelector("section[aria-label=Stats]"), out = () => [...s.querySelectorAll("div")].find((d) => d.textContent === "Out" && d.className.includes("text-faint")).nextElementSibling.textContent;
          [...s.querySelectorAll("[role=radio]")].find((b) => b.textContent === "This turn").click(); const vals = [];
          for (let i = 0; i < 12; i++) { await new Promise((r) => setTimeout(r, 30)); vals.push(out()); } return vals; });
        log.push(`${T} scope switched during a reply: Out ${[...new Set(seen)].join(" → ")}`); must(new Set(seen).size === 1 && seen[0] === "120", `the switch slid: ${seen.join(" → ")}`); });
      await step(p, `${T}-running-no-model`, async () => { await running([{ cost: 0.3, estimate: true }]); await p.waitForTimeout(500);
        const s = await stats(p); must(s.cost === "–" && !s.costSub && !/\$0(?!\.)/.test(s.text), `a call without its model: ${JSON.stringify(s)}`); });
      await p.evaluate(() => window.__MOCK__.emit("p6", (v) => v)); await p.waitForTimeout(300);
      // a plan whose catalog lists no price: no amount, never $0 (receipt line and footer); Claude's plan by name
      await step(p, `${T}-receipt-refless`, async () => { await open(p, "Rename the config loader"); await p.getByTitle(/^The receipt:/).first().click(); await p.waitForTimeout(500);
        const r = await slip(p), line = await p.getByTitle(/^The receipt:/).first().innerText();
        must(/On your Z\.ai Coding Plan\s+not billed/.test(r.text) && !r.text.includes("API prices") && !/\$0(?!\.)/.test(r.text) && line.startsWith("not billed"), `no reference: ${line} | ${r.text}`); });
      await step(p, `${T}-chat-receipt-no-ref`, async () => { await toBar(p); await p.getByTitle(/^This conversation's receipt/).click(); await p.waitForTimeout(400);
        const t = await p.getByRole("dialog", { name: "This conversation's receipt" }).innerText();
        must(/On your Z\.ai Coding Plan\s+not billed/.test(t) && /Rename the config loader[^\n]*\s+2\s+9 s\s+not billed/.test(t) && !/\$0(?!\.)/.test(t), `the conversation's slip, no reference: ${t}`); });
      await esc(p);
      await step(p, `${T}-running-no-ref`, async () => { await panelUp(p); await p.waitForTimeout(600);
        await p.evaluate(() => window.__MOCK__.emit("p7", (v) => ({ ...v, model: "glm-5.3", activity: "Tool", blocks: [...v.blocks, { kind: "prompt", text: "Rename it back" }],
          calls: [...v.calls, { block: v.blocks.length + 1, fresh: 900, cached: 12000, out: 60, cost: 0, first_ms: 900, tps: 90, total_ms: 1700, model: "glm-5.3", role: null, provider: "Z.ai Coding Plan" }] })));
        await p.waitForTimeout(500); const s = await stats(p);
        must(s.cost === "–" && !s.costSub && !/\$0(?!\.)/.test(s.text), `a running turn on a plan with no reference: ${JSON.stringify(s)}`); });
      await p.getByTitle(/^Close the work panel/).click().catch(() => {});
      await step(p, `${T}-receipt-claude`, async () => { await open(p, "Why is the CI build"); await p.getByTitle(/^The receipt:/).first().click(); await p.waitForTimeout(500);
        const r = await slip(p); must(r.text.includes("Total at Claude's API prices") && /On your Claude plan\s+not billed/.test(r.text), `Claude's plan: ${r.text}`); });
      // the usage page: each plan by its provider
      await step(p, `${T}-usage-plans`, async () => { await p.keyboard.press("Control+Shift+U"); await p.waitForTimeout(900);
        await p.getByText("What your runs cost, from tazuna's own log on this computer.").scrollIntoViewIfNeeded();
        const text = await p.getByRole("dialog", { name: "Usage" }).innerText();
        must(text.includes("Mistral Vibe plan") && /Plans\s/.test(text) && text.includes("Plans, at API prices") && !text.includes("Claude on your plan"), "the usage page's plans"); });
      await esc(p);
      log.push(`${T} page errors: ${JSON.stringify(p.errs.slice(0, 5))}`);
      await ctx.close();
      // over the conversation (1280; on one ground it stands beside it down to 1210), and the receipt narrow: speed goes first, then the time to first token
      const [c3, r] = await ctxOf({ theme, w: SHEET ? 1280 : 1200, h: 800 });
      await open(r, VIBE);
      await step(r, `${T}-over`, async () => { await r.getByTitle(/^Open the work panel/).click(); await r.waitForTimeout(700);
        const s = await stats(r); must(await r.locator("div[data-panel] section[aria-label=Stats]").count() === 1 && s.wide <= 0 && !s.cut.length, `over: ${JSON.stringify(s)}`); });
      await c3.close();
      for (const [w, cols] of [[600, "Call,In,Cached,Out,TTFT,Time,Price"], [520, "Call,In,Cached,Out,Time,Price"]]) {
        const [c4, q] = await ctxOf({ theme, w, h: 800 });
        await step(q, `${T}-receipt-${w}`, async () => { await q.getByRole("button", { name: "Conversations", exact: true }).click(); await open(q, VIBE);
          await q.getByTitle(/^The receipt:/).first().click(); await q.waitForTimeout(500);
          const s = await slip(q); log.push(`${T} receipt at ${w}: ${s.width} px, ${s.cols} | ${s.total}`);
          must(s.cols === cols && s.over <= 0 && /87\.1%/.test(s.total), `narrow ${w}: ${JSON.stringify(s)}`); });
        await c4.close();
      }
    }
    { const [c5, q] = await ctxOf({ extra: "window.__NO_TODAY__ = true; window.__REFLESS_ONLY__ = true;" });
      await step(q, "stats-usage-no-ref", async () => { await q.keyboard.press("Control+Shift+U"); await q.waitForTimeout(900);
        await q.getByText("What your runs cost, from tazuna's own log on this computer.").scrollIntoViewIfNeeded();
        const text = await q.getByRole("dialog", { name: "Usage" }).innerText();
        must(text.includes("Z.ai Coding Plan") && /Z\.ai Coding Plan\s+not billed/.test(text) && !text.includes("No plan runs") && !/\$0(?!\.)/.test(text), `only plans with no price: ${text}`); });
      await c5.close(); }
    if (process.env.ONLY === "stats") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n")); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  // the work panel's width (desktop/DESIGN.md, Layout; ONLY=resize: these alone): its edge dragged to 420 and to the most at
  // 1440 and 1600, the reading column centred in what is left at each width (its text's two gaps and the box's within 1 px)
  // and following the pointer during the drag (no transition), the keyboard (arrows, Shift, Home, End, Enter), a double
  // click back to 300, the width kept over a reload, a smaller window holding it, the panel over the conversation at 1280
  // as wide, the approval and the way back down at 420, and at 260 nothing in the panel past its edge (long checks, branch
  // and paths put in); both themes
  if (!process.env.ONLY || process.env.ONLY === "resize") {
    const must = (c, what) => { if (!c) throw new Error(what); };
    // the most at 1440 and at 1600, and the text left beside it then. On one ground the panel floats and the conversation gives
    // way by what its text is missing (lib/types.ts `dockState`): in the column it stands 24 px clear of it, centred or not
    const [MOST, LEAST] = SHEET ? [{ 1440: 548, 1600: 708 }, 580] : [{ 1440: 550, 1600: 710 }, 560];
    const SEP = "[role=separator][aria-label='Width of the work panel']", RAIL = "aside[aria-label='The work']";
    const AGAIN = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { if (p?.msg?.type === "view") window.__lastView = p; return emit(e, p); };
      window.__again = (f) => { const { tid, msg } = window.__lastView; T.view(tid, f({ ...msg, from: 0 })); };
      window.__pr = (m) => T.emit("tazuna-view", { tid: window.__lastView.tid, msg: { type: "pr", ...m } }); })();`;
    // what the panel measures: its width, the separator's values, the text's gaps on the sheet and the box's
    const geo = (p) => p.evaluate(([SEP, RAIL]) => { const m = document.querySelector("main").getBoundingClientRect(), t = document.querySelector("[data-msg]")?.getBoundingClientRect(), c = document.querySelector("[data-composer]")?.getBoundingClientRect();
      const a = document.querySelector(RAIL), sep = document.querySelector(SEP), over = !!document.querySelector("div[data-panel] " + RAIL);
      return { panel: a ? Math.round((over ? a.closest("div[data-panel]") : a).getBoundingClientRect().width) : 0, over, now: sep && +sep.getAttribute("aria-valuenow"), max: sep && +sep.getAttribute("aria-valuemax"), min: sep && +sep.getAttribute("aria-valuemin"),
        left: t && Math.round(t.left + 28 - m.left), right: t && Math.round(m.right - (t.right - 28)), text: t && Math.round(t.width - 56), boxLeft: c && Math.round(c.left - m.left), boxRight: c && Math.round(m.right - c.right),
        kept: localStorage.getItem("tazuna.panel-width") }; }, [SEP, RAIL]);
    const even = (g) => SHEET || g.over ? Math.abs(g.left - g.right) <= 1 && Math.abs(g.boxLeft - g.boxRight) <= 1 : Math.abs(g.left - g.boxLeft) <= 1 && Math.abs(g.right - g.boxRight) <= 1 && g.left >= 28 && g.right >= g.panel + 22;
    // the pointer on the edge, pressed, moved by dx in steps, let go
    const drag = async (p, dx, hold) => { const h = await p.locator(SEP).boundingBox(), x = h.x + h.width / 2, y = h.y + h.height / 2;
      await p.mouse.move(x, y); await p.mouse.down(); for (let i = 1; i <= 8; i++) await p.mouse.move(x + (dx * i) / 8, y);
      if (hold) return [x, y]; await p.mouse.up(); await p.waitForTimeout(300); return [x, y]; };
    // anything in the panel past its own edges, and what is cut with no tooltip saying it whole
    const spill = (p) => p.evaluate((RAIL) => { const a = document.querySelector(RAIL), r = a.getBoundingClientRect(), name = (e) => `${e.tagName.toLowerCase()}.${String(e.className).split(" ").slice(0, 3).join(".")} "${(e.textContent ?? "").trim().slice(0, 30)}"`;
      const els = [...a.querySelectorAll("*")].filter((e) => e.getBoundingClientRect().width > 0);
      // what shows of an element: its box inside every ancestor that clips (a truncated row's spans run on under its cut)
      const shown = (e) => { let b = e.getBoundingClientRect(), l = b.left, rt = b.right; for (let q = e.parentElement; q && q !== a; q = q.parentElement) if (getComputedStyle(q).overflowX !== "visible") { const c = q.getBoundingClientRect(); l = Math.max(l, c.left); rt = Math.min(rt, c.right); } return [l, rt]; };
      return { wide: window.__wide(a), past: els.filter((e) => { const [l, rt] = shown(e); return rt > l && (rt > r.right + 0.5 || l < r.left - 0.5); }).map(name),
        cut: els.filter((e) => window.__wide(e) > 1 && getComputedStyle(e).overflowX !== "visible" && e !== a && !e.closest("[title]") && !e.closest("[role=group]")).map(name) }; }, RAIL);
    // long lines put in: a check's command, the branch, deep paths in Changes
    const long = (p) => p.evaluate(() => { window.__again((v) => ({ ...v,
      blocks: v.blocks.map((b) => (b.kind === "verify" ? { ...b, cmd: "cargo test --workspace --all-features -- --test-threads=1 --nocapture integration::retry::backoff_respects_the_jitter_window" } : b)),
      changes: [{ turn: 0, at_block: 8, undone: false, can_undo: true, files: [{ path: "packages/gateway/src/middleware/request-logging/latency-histogram-buckets.test.ts", added: 120, removed: 48, status: "M" },
        { path: "tests/retry.test.ts", added: 9, removed: 3, status: "M" }, { path: "docs/an-unusually-long-file-name-with-no-folder-at-all-for-the-panel.md", added: 2, removed: 0, status: "A" }] }] }));
      window.__pr({ none: true, branch: "feature/T-123-make-the-retry-backoff-respect-the-jitter-window-on-slow-runners" }); });
    // the conversation's row is named by its first message once it has been opened
    const openFix = async (p) => { await side(p).locator('a[title^="Fix the flaky retry test"], a[title^="The retry test fails"]').first().click({ timeout: 4000 }); await p.waitForTimeout(800); };
    // back to 300 by the keyboard, the focus given back
    const reset = async (p) => { await p.locator(SEP).focus(); await p.keyboard.press("Enter"); await p.locator(SEP).blur(); await p.waitForTimeout(300); };
    const openPanel = async (p) => { if (!(await p.locator(RAIL).count())) { await p.evaluate(() => document.querySelector("main > header button[data-panel=true]").click()); await p.waitForTimeout(450); } };
    for (const theme of ["dark", "light"]) {
      const T = `resize-${theme[0]}`, [ctx, p] = await ctxOf({ theme, w: 1440, h: 900, extra: AGAIN });
      await p.evaluate(() => localStorage.removeItem("tazuna.panel-width"));
      for (const w of [1440, 1600]) {
        await step(p, `${T}-${w}-300`, async () => { await p.setViewportSize({ width: w, height: 900 }); await p.waitForTimeout(250); await openFix(p); await long(p); await p.waitForTimeout(300); await openPanel(p);
          // one width for the window: 1440's last one stands at 1600 until Enter puts it back
          if (w === 1600) { log.push(`${T} 1600 with 1440's width kept: ${JSON.stringify(await geo(p))}`); await p.locator(SEP).focus(); await p.keyboard.press("Enter"); await p.locator(SEP).blur(); await p.waitForTimeout(300); }
          const g = await geo(p); log.push(`${T} ${w} at 300: ${JSON.stringify(g)}`); must(g.panel === 300 && g.now === 300 && even(g) && g.text === 700, `at 300: ${JSON.stringify(g)}`); });
        // the hairline on hover (line-strong), then the drag: during it the column is where the width says at once
        await step(p, `${T}-${w}-hover`, async () => { const h = await p.locator(SEP).boundingBox(); await p.mouse.move(h.x + h.width / 2, 450); await p.waitForTimeout(200);
          const c = await p.locator(SEP).evaluate((e) => [getComputedStyle(e, "::before").backgroundColor, getComputedStyle(e).cursor]), want = await p.evaluate(() => { const d = document.createElement("i"); d.style.color = "var(--line-strong)"; document.body.append(d); const c = getComputedStyle(d).color; d.remove(); return c; });
          log.push(`${T} ${w} hover: ${c} (${want})`); must(c[0] === want && c[1] === "col-resize", `hover: ${c}, wanted ${want}`);
          await p.screenshot({ path: `${OUT}/${T}-${w}-hover-edge.png`, clip: { x: h.x - 60, y: 0, width: 160, height: 220 } }); });
        await step(p, `${T}-${w}-dragging`, async () => { await drag(p, -60, true); await p.waitForTimeout(60);
          const mid = await geo(p), on = await p.evaluate(() => [document.documentElement.classList.contains("tz-sizing"), getComputedStyle(document.querySelector("[data-tauri-drag-region].grid")).transitionDuration]);
          await p.mouse.up(); await p.waitForTimeout(300);
          log.push(`${T} ${w} mid-drag: ${JSON.stringify(mid)} ${on}`); must(mid.panel === 360 && even(mid) && on[0] && on[1] === "0s", `mid-drag: ${JSON.stringify(mid)} ${on}`); });
        await step(p, `${T}-${w}-420`, async () => { await drag(p, -60); const g = await geo(p); log.push(`${T} ${w} at 420: ${JSON.stringify(g)}`);
          must(g.panel === 420 && g.now === 420 && g.kept === "420" && even(g), `at 420: ${JSON.stringify(g)}`); });
        await step(p, `${T}-${w}-most`, async () => { await drag(p, -600); const g = await geo(p), want = MOST[w]; log.push(`${T} ${w} at the most: ${JSON.stringify(g)}`);
          must(g.panel === want && g.max === want && even(g) && g.text === LEAST, `at the most (${want}): ${JSON.stringify(g)}`); });
      }
      // the keyboard: the separator focused (the page's own focus(): WebKit takes Tab to links and buttons only by its setting)
      await step(p, `${T}-keys`, async () => { await p.locator(SEP).focus(); const got = [];
        for (const k of ["Enter", "ArrowLeft", "Shift+ArrowLeft", "ArrowRight", "Shift+ArrowRight", "Home", "End", "Enter"]) { await p.keyboard.press(k); await p.waitForTimeout(260); const g = await geo(p); got.push(`${k} ${g.now}/${g.panel}`); }
        log.push(`${T} keys at 1600: ${got.join(", ")}`);
        must(got.join(",") === `Enter 300/300,ArrowLeft 316/316,Shift+ArrowLeft 380/380,ArrowRight 364/364,Shift+ArrowRight 300/300,Home 260/260,End ${MOST[1600]}/${MOST[1600]},Enter 300/300`, `keys: ${got}`);
        await p.keyboard.press("Shift+ArrowLeft"); await p.waitForTimeout(260);
        await p.screenshot({ path: `${OUT}/${T}-keys-focus.png` }); });
      await step(p, `${T}-dblclick`, async () => { await drag(p, -200); const before = (await geo(p)).panel; await p.locator(SEP).dblclick(); await p.waitForTimeout(350); const g = await geo(p);
        log.push(`${T} double click: ${before} -> ${JSON.stringify(g)}`); must(before === 564 && g.panel === 300 && g.kept === "300" && even(g), `double click: ${before} ${JSON.stringify(g)}`); });
      // 260: nothing past the panel's edge, the long lines wrapped or cut with a tooltip
      await step(p, `${T}-260`, async () => { await p.setViewportSize({ width: 1440, height: 900 }); await p.waitForTimeout(250); await p.locator(SEP).focus(); await p.keyboard.press("Home"); await p.waitForTimeout(300);
        const g = await geo(p), s = await spill(p); log.push(`${T} 260: ${JSON.stringify(g)}; spill ${JSON.stringify(s)}`);
        must(g.panel === 260 && even(g) && s.wide <= 0 && !s.past.length && !s.cut.length, `260: ${JSON.stringify([g, s])}`);
        await p.locator(RAIL).screenshot({ path: `${OUT}/${T}-260-panel.png` }); });
      await step(p, `${T}-420-panel`, async () => { await p.keyboard.press("End"); await p.waitForTimeout(300); await p.locator(RAIL).screenshot({ path: `${OUT}/${T}-548-panel.png` });
        await drag(p, MOST[1440] - 420); const g = await geo(p), s = await spill(p); log.push(`${T} 420 panel: ${JSON.stringify(g)}; spill ${JSON.stringify(s)}`); must(g.panel === 420 && !s.past.length, `420: ${JSON.stringify([g, s])}`); });
      // kept over a reload (one width for the window: another conversation has it too)
      await step(p, `${T}-reload`, async () => { await p.reload(); await p.waitForTimeout(1100); await open(p, "Why is the CI build"); await openPanel(p); const g = await geo(p);
        log.push(`${T} after a reload: ${JSON.stringify(g)}`); must(g.panel === 420 && g.kept === "420" && even(g), `after a reload: ${JSON.stringify(g)}`); });
      // the approval card and the way back down follow the column
      await step(p, `${T}-approval-420`, async () => { await open(p, "Bump the TLS library"); await openPanel(p); await p.getByText("Allow a shell command?").waitFor({ timeout: 4000 });
        const a = await p.evaluate(() => { const m = document.querySelector("main").getBoundingClientRect(), c = document.querySelector("[data-composer]").getBoundingClientRect(), card = [...document.querySelectorAll("main *")].find((e) => e.textContent?.startsWith("Allow a shell command?") && e.getBoundingClientRect().width > 300 && e.getBoundingClientRect().width <= c.width + 1)?.getBoundingClientRect();
          return { card: card && [Math.round(card.left - m.left), Math.round(m.right - card.right)], box: [Math.round(c.left - m.left), Math.round(m.right - c.right)] }; });
        log.push(`${T} approval at 420: ${JSON.stringify(a)}`); must(a.card && (SHEET ? Math.abs(a.card[0] - a.card[1]) <= 1 && Math.abs(a.box[0] - a.box[1]) <= 1 : Math.abs(a.card[0] - a.box[0]) <= 1 && Math.abs(a.card[1] - a.box[1]) <= 1), `approval: ${JSON.stringify(a)}`); });
      await step(p, `${T}-down-420`, async () => { await p.setViewportSize({ width: 1440, height: 560 }); await open(p, "Why is the CI build"); await openPanel(p); await p.locator(".tz-scroller").first().evaluate((e) => { e.scrollTop = 0; e.dispatchEvent(new Event("scroll")); }); await p.waitForTimeout(400);
        const d = await p.evaluate(() => { const m = document.querySelector("main").getBoundingClientRect(), b = document.querySelector("button[aria-label='Jump to the latest']")?.getBoundingClientRect(), t = document.querySelector("[data-msg]").getBoundingClientRect();
          return b ? { button: Math.round(b.left + b.width / 2 - m.left), text: Math.round(t.left + t.width / 2 - m.left) } : null; });
        log.push(`${T} way back down at 420: ${JSON.stringify(d)}`); await p.screenshot({ path: `${OUT}/${T}-down-420-shot.png` }); await p.setViewportSize({ width: 1440, height: 900 });
        must(d && Math.abs(d.button - d.text) <= 1, `way back down: ${JSON.stringify(d)}`); });
      // shut mid-drag (Ctrl+\): the drag ends where it was, no resize cursor or frozen transitions left behind; a press that
      // does not move keeps the kept width
      await step(p, `${T}-shut-mid-drag`, async () => { await drag(p, -40, true); await p.waitForTimeout(60); await p.keyboard.press("Control+Backslash"); await p.waitForTimeout(100); await p.mouse.up(); await p.waitForTimeout(400);
        const left = await p.evaluate(() => [document.documentElement.classList.contains("tz-sizing"), localStorage.getItem("tazuna.panel-width"), !!document.querySelector("aside[aria-label='The work']")]);
        await openPanel(p); const h = await p.locator(SEP).boundingBox(); await p.mouse.click(h.x + h.width / 2, 450); await p.waitForTimeout(200); const g = await geo(p);
        log.push(`${T} shut mid-drag: ${JSON.stringify(left)}, open again ${JSON.stringify(g)}`); must(!left[0] && left[1] === "460" && !left[2] && g.panel === 460 && g.kept === "460", `shut mid-drag: ${JSON.stringify([left, g])}`); });
      // a drag leaves the focus where it was: typing goes on in the box, and Enter or the arrows do not resize
      await step(p, `${T}-focus-stays`, async () => { await reset(p); const box = p.getByRole("textbox", { name: "Message" }); await box.click(); await p.keyboard.type("hello");
        const w0 = (await geo(p)).panel; await drag(p, -40); await p.keyboard.type(" world"); await p.keyboard.press("ArrowLeft");
        const got = { value: await box.inputValue(), focus: await p.evaluate(() => document.activeElement?.getAttribute("aria-label")), panel: (await geo(p)).panel };
        log.push(`${T} focus after a drag: ${JSON.stringify(got)} (from ${w0})`); await box.fill("");
        must(got.value === "hello world" && got.focus === "Message" && got.panel === w0 + 40, `focus after a drag: ${JSON.stringify(got)}`); });
      // the window left mid-drag (blur) or a move with the button up: the drag ends where it was, the mouse no longer resizes
      await step(p, `${T}-lost-release`, async () => { await reset(p); const w0 = (await geo(p)).panel; let [x, y] = await drag(p, -40, true); await p.waitForTimeout(60);
        await p.evaluate(() => window.dispatchEvent(new Event("blur"))); await p.mouse.move(x - 120, y); await p.waitForTimeout(100);
        const a = [(await geo(p)).panel, await p.evaluate(() => document.documentElement.classList.contains("tz-sizing"))]; await p.mouse.up(); await p.waitForTimeout(250);
        [x, y] = await drag(p, -24, true); await p.waitForTimeout(60);
        await p.locator(SEP).evaluate((e, x) => e.dispatchEvent(new PointerEvent("pointermove", { bubbles: true, buttons: 0, pointerId: 1, clientX: x, clientY: 400 })), x - 200); await p.mouse.move(x - 150, y); await p.waitForTimeout(100);
        const b = [(await geo(p)).panel, await p.evaluate(() => document.documentElement.classList.contains("tz-sizing"))]; await p.mouse.up(); await p.waitForTimeout(250);
        log.push(`${T} lost release from ${w0}: blur ${a}, buttons up ${b}`); must(a[0] === w0 + 40 && !a[1] && b[0] === w0 + 64 && !b[1], `lost release from ${w0}: ${a} ${b}`); });
      // a second pointer while one drags starts nothing: the drag goes on from where it began
      await step(p, `${T}-second-pointer`, async () => { await reset(p); const w0 = (await geo(p)).panel, [x, y] = await drag(p, -20, true); await p.waitForTimeout(60);
        await p.locator(SEP).evaluate((e, x) => e.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, cancelable: true, button: 0, buttons: 1, pointerId: 7, clientX: x, clientY: 400 })), x + 300);
        await p.mouse.move(x - 40, y); await p.mouse.up(); await p.waitForTimeout(250); const g = await geo(p);
        log.push(`${T} second pointer from ${w0}: ${g.panel}`); must(g.panel === w0 - (-40), `second pointer from ${w0}: ${JSON.stringify(g)}`); });
      // at 260 the Stats switch stands where it stood idle once a reply runs (the live dot keeps its room)
      await step(p, `${T}-260-stats-live`, async () => { await open(p, "Make the request logger"); await openPanel(p); await p.locator(SEP).focus(); await p.keyboard.press("Home"); await p.locator(SEP).blur(); await p.waitForTimeout(300);
        const at = () => p.evaluate(() => { const s = document.querySelector("section[aria-label=Stats]"), h = s.firstElementChild, dot = h.querySelector(".text-live-ink");
          return [Math.round(s.querySelector("[role=radio]").getBoundingClientRect().top), Math.round(h.getBoundingClientRect().height), dot ? getComputedStyle(dot).visibility : "none"]; });
        const idle = await at(); await p.locator(RAIL).screenshot({ path: `${OUT}/${T}-260-stats-rail-idle.png` });
        await p.evaluate(() => window.__MOCK__.emit("p6", (v) => ({ ...v, activity: "Thinking", blocks: [...v.blocks, { kind: "prompt", text: "And the README" }] }))); await p.waitForTimeout(500);
        const live = await at(); await p.locator(RAIL).screenshot({ path: `${OUT}/${T}-260-stats-rail-live.png` });
        await p.evaluate(() => window.__MOCK__.emit("p6", (v) => v)); await p.waitForTimeout(300);
        log.push(`${T} 260 Stats switch idle ${idle}, live ${live}`); must(idle[0] === live[0] && idle[1] === live[1] && idle[2] === "hidden" && live[2] === "visible", `260 Stats: idle ${idle}, live ${live}`); });
      // a smaller window holds the width (the kept one stays, a wider window gives it back)
      await step(p, `${T}-1372-held`, async () => { await drag(p, -600); await p.setViewportSize({ width: 1372, height: 900 }); await p.waitForTimeout(400); const g = await geo(p);
        log.push(`${T} 1372 with ${g.kept} kept: ${JSON.stringify(g)}`); must(g.panel === (SHEET ? 480 : 482) && g.max === g.panel && g.kept === String(MOST[1440]) && even(g), `1372: ${JSON.stringify(g)}`); });
      // over the conversation at 1280 (on one ground at 1200: it stands beside it at 1280): as wide as kept, to 45% of the window; its
      // own edge resizes it
      await step(p, `${T}-1280-over`, async () => { await p.setViewportSize({ width: SHEET ? 1280 : 1200, height: 860 }); await p.waitForTimeout(400); await openFix(p); await long(p); await p.waitForTimeout(300); await openPanel(p);
        const g = await geo(p); log.push(`${T} 1280 over: ${JSON.stringify(g)}`); must(g.over && g.panel === (SHEET ? 548 : 529) && g.max === (SHEET ? 576 : 529), `1280 over: ${JSON.stringify(g)}`); });
      await step(p, `${T}-1280-over-drag`, async () => { await drag(p, 200); const g = await geo(p), s = await spill(p); log.push(`${T} 1280 over, dragged: ${JSON.stringify(g)}; spill ${JSON.stringify(s)}`);
        must(g.over && g.panel === (SHEET ? 348 : 329) && g.kept === String(g.panel) && !s.past.length, `1280 over, dragged: ${JSON.stringify([g, s])}`); });
      await step(p, `${T}-1280-over-260`, async () => { await p.locator(SEP).focus(); await p.keyboard.press("Home"); await p.waitForTimeout(300); const g = await geo(p), s = await spill(p);
        log.push(`${T} 1280 over at 260: ${JSON.stringify(g)}; spill ${JSON.stringify(s)}`); must(g.over && g.panel === 260 && s.wide <= 0 && !s.past.length && !s.cut.length, `1280 over 260: ${JSON.stringify([g, s])}`); });
      log.push(`${T} page errors: ${JSON.stringify(p.errs.slice(0, 5))}`);
      await ctx.close();
    }
    // where scrollbars always show (15 px, as on Windows; set before the app measures, on the root as it comes: WebKit runs
    // init scripts before there is one): the widest docked panel still leaves the box 580 px
    { const [ctx, p] = await ctxOf({ theme: "dark", w: 1440, h: 900, extra: AGAIN + ';new MutationObserver((_, o) => { if (document.documentElement) { document.documentElement.style.setProperty("--tz-sbw", "15px"); o.disconnect(); } }).observe(document, { childList: true });' });
      await step(p, "resize-scrollbars", async () => { await openFix(p); await openPanel(p); await p.locator(SEP).focus(); await p.keyboard.press("End"); await p.waitForTimeout(300);
        const g = await geo(p), box = await p.evaluate(() => Math.round(document.querySelector("[data-composer]").getBoundingClientRect().width));
        log.push(`resize scrollbars of 15 px at the most: ${JSON.stringify(g)}, box ${box}`); must(g.panel === g.max && (SHEET ? g.max === 533 && box === 580 : box >= 556 && g.right >= g.panel + 22), `scrollbars: ${JSON.stringify(g)} box ${box}`); });
      await ctx.close(); }
    if (process.env.ONLY === "resize") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n")); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  // Live stats (desktop/DESIGN.md, Motion; ONLY=live: these alone): a call streaming in the mock (the core's `live` estimate
  // every 50 ms: 0.8 s to the first token, then 200 t/s), the composer's strip and the Stats (tiles, rows) caught waiting for
  // the first token, mid-stream, as the call ends and once settled, then the last reply's speed after the reply; both themes,
  // Live stats on and off. On: the Out count moves between views and never goes back, the strip's parts after a moving number
  // stand still, the estimates are `muted` and exact ones `ink`; off: nothing moves until the call ends.
  if (!process.env.ONLY || process.env.ONLY === "live") {
    const must = (ok, what) => { if (!ok) throw new Error(what); };
    const VIBE = "Make the request logger";
    const read = (p) => p.evaluate(() => { const g = document.querySelector("[aria-label=\"This conversation's numbers\"]"), s = document.querySelector("section[aria-label=Stats]");
      const tile = [...s.querySelectorAll("div")].find((d) => d.textContent === "Out" && d.className.includes("text-faint"))?.nextElementSibling;
      const out = tile ?? [...s.querySelectorAll("span")].find((d) => d.textContent === "Out")?.parentElement.lastElementChild;
      const colour = (v) => { const i = document.createElement("i"); i.style.color = `var(${v})`; s.append(i); const c = getComputedStyle(i).color; i.remove(); return c; };
      const parts = [...g.children], speed = parts[parts.length - 1];
      return { strip: g.innerText.replace(/\s+/g, " "), lefts: parts.map((e) => e.getBoundingClientRect().left), cut: g.scrollWidth - g.clientWidth, out: out.textContent,
        outColour: getComputedStyle(out).color, muted: colour("--muted"), ink: colour("--ink"), speed: speed.innerText.replace(/\s+/g, " "), speedTitle: speed.querySelector("[title]")?.getAttribute("title") ?? "",
        stats: s.innerText.replace(/\s+/g, " ") }; });
    const ctxOfStrip = (r) => num(r.strip.match(/^([\d.]+k)/)?.[1] ?? "0");
    const num = (t) => parseFloat(t) * (/k$/.test(t) ? 1000 : 1);
    // the setting: Settings › Appearance › Live stats, On by default, kept
    for (const theme of ["dark", "light"]) { const [ctx, p] = await ctxOf({ theme, w: 1280, h: 800 });
      await step(p, `${theme[0]}-live-setting`, async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(300); await p.getByRole("button", { name: "Appearance", exact: true }).click();
        const g = p.getByRole("radiogroup", { name: "Live stats" });
        must(await g.getByRole("radio", { name: "On" }).getAttribute("aria-checked") === "true", "Live stats is not on by default");
        await g.getByRole("radio", { name: "Off" }).click(); await p.waitForTimeout(150); const off = await p.evaluate(() => localStorage.getItem("tazuna.live-stats"));
        await g.getByRole("radio", { name: "On" }).click(); await p.waitForTimeout(150); const on = await p.evaluate(() => localStorage.getItem("tazuna.live-stats"));
        must(off === "off" && on === "on", `not kept: ${off} ${on}`); await g.scrollIntoViewIfNeeded(); });
      await ctx.close(); }
    for (const theme of ["dark", "light"]) for (const layout of ["tiles", "rows"]) for (const mode of ["on", "off"]) {
      const T = `${theme[0]}-live-${layout}-${mode}`;
      const [ctx, p] = await ctxOf({ theme, w: 1440, h: 900, sheet: true, extra: `localStorage.setItem("tazuna.live-stats", "${mode}"); localStorage.setItem("tazuna.stats", "${layout}");` });
      await open(p, VIBE); await panelUp(p); await p.waitForTimeout(700); await p.mouse.move(700, 450);
      await p.evaluate(() => { window.__PLAY__.start(); window.__PLAY__.next(); }); await p.waitForTimeout(800);
      // the call starts: the context moves by its input eased (158.3k, the last call's input and output, to 158.9k), never a jump
      await p.evaluate(() => { window.__PLAY__.stream(200); });
      const start = []; for (let i = 0; i < 12; i++) { start.push(ctxOfStrip(await read(p))); await p.waitForTimeout(30); }
      await step(p, `${T}-wait`, async () => { const r = await read(p); log.push(`${T} waiting: ${r.strip}; the context at the start ${[...new Set(start)].join(" → ")}`);
        if (mode === "on") must(new Set(start).size >= 3 && start.every((x, i) => !i || x >= start[i - 1]), `the start jumped: ${start.join(" ")}`);
        // (the reply's Working row counts the wait, the strip has no second clock: review 16)
        must(mode === "on" ? /cached$/.test(r.speed) && !/ s$/.test(r.strip) : /t\/s$/.test(r.speed), `the first token's wait: ${r.strip}`); });
      await p.waitForTimeout(700);
      await step(p, `${T}-mid`, async () => {
        const seen = []; for (let i = 0; i < 50; i++) { seen.push(await read(p)); await p.waitForTimeout(25); }
        const outs = seen.map((r) => r.out), still = seen.map((r) => r.lefts.slice(1).join()), r = seen[seen.length - 1];
        log.push(`${T} mid: Out ${[...new Set(outs)].slice(0, 6).join(" → ")}… (${new Set(outs).size} values), strip ${r.strip}`);
        must(seen.every((x) => x.cut <= 0), `the strip spills: ${r.cut}`);
        // on the plan (each call says so): at API prices, not billed, while it runs too; a sparkline's tile does not come for the call in flight
        must(r.strip.includes("at API prices, not billed") && !r.strip.includes("so far"), `the plan's words: ${r.strip}`);
        must(layout !== "tiles" || !r.stats.includes("Writing speed"), `a speed tile for the call in flight: ${r.stats}`);
        if (mode === "on") {
          must(outs.every((o, i) => !i || num(o) >= num(outs[i - 1])) && new Set(outs).size >= 12, `the count: ${outs.join(" ")}`);
          must(new Set(still).size === 1, `the strip moved: ${[...new Set(still)].join(" | ")}`);
          must(r.outColour === r.muted && /t\/s$/.test(r.speed), `the estimate: ${r.outColour} (muted ${r.muted}), ${r.speed}`);
        } else must(new Set(outs).size === 1 && r.outColour === r.ink, `off moved: ${[...new Set(outs)].join(" ")}`); });
      // the call ends: its exact numbers (260 + 1,900 out this turn), eased there
      await p.evaluate(() => { window.__PLAY__.next(); }); await p.waitForTimeout(120); await p.screenshot({ path: `${OUT}/${T}-settling.png` });
      await p.waitForTimeout(600);
      await step(p, `${T}-settled`, async () => { const r = await read(p); log.push(`${T} settled: Out ${r.out}, ${r.strip}`);
        // the context is the call's input and output (158.9k + 1.9k), as it was while it ran: no drop at the end
        must(r.out === "2.2k" && r.outColour === r.ink && /^160\.8k of 256k/.test(r.strip), `settled: ${JSON.stringify(r)}`); });
      await p.evaluate(() => { window.__PLAY__.end(); }); await p.waitForTimeout(500);
      await step(p, `${T}-final`, async () => { const r = await read(p); log.push(`${T} after the reply: ${r.speed} (${r.speedTitle})`);
        must(/^\d+ t\/s$/.test(r.speed) && r.speedTitle.startsWith("Average writing speed of the last reply"), `the last reply's speed: ${r.speed} | ${r.speedTitle}`); });
      // an estimate over the exact count (270 for 260) settles without counting back down
      if (mode === "on" && layout === "tiles") await step(p, `${T}-overshoot`, async () => {
        await p.evaluate(() => { window.__PLAY__.start(); window.__PLAY__.stream(2000); }); await p.waitForTimeout(1400);
        const before = (await read(p)).out; await p.evaluate(() => { window.__PLAY__.next(); });
        const after = []; for (let i = 0; i < 20; i++) { after.push((await read(p)).out); await p.waitForTimeout(25); }
        log.push(`${T} over the exact count: ${before} → ${[...new Set(after)].join(" → ")}`);
        must(before === "270" && after[after.length - 1] === "260" && after.every((o) => o === "270" || o === "260"), `counted down: ${before} ${after.join(" ")}`); });
      await ctx.close();
    }
    if (process.env.ONLY === "live") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n")); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  // the usage page's ranges (ONLY=usage: these alone): the menu by the keyboard, every preset and All with its bars and
  // words, a range picked by hand over midnight, one with nothing in it, the last 15 minutes with nothing (today's runs
  // left out), the range kept on reopening; both themes, 1000 px wide. Nothing wider than the page, the axis' three labels apart
  if (!process.env.ONLY || process.env.ONLY === "usage") {
    const must = (ok, what) => { if (!ok) throw new Error(what); };
    const local = (d) => new Date(d - d.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
    for (const theme of ["dark", "light"]) {
      const T = `range-${theme[0]}`, [ctx, p] = await ctxOf({ theme, w: 1000, h: 900 });
      const dlg = p.getByRole("dialog", { name: "Usage" }), btn = dlg.locator("button[aria-haspopup=menu]");
      const fits = () => dlg.evaluate((d) => { const body = d.querySelector(".overflow-auto"), axis = [...d.querySelectorAll(".mt-1\\.5.justify-between > span")].map((s) => s.getBoundingClientRect());
        return { wide: window.__wide(body), apart: axis.every((r, i) => !i || r.left >= axis[i - 1].right + 4), bars: d.querySelectorAll("[role=group] > span").length }; });
      const pick = async (name) => { await btn.click(); await p.getByRole("menuitem", { name }).click(); await p.waitForTimeout(300); };
      // what the page asks the core (the start page's own asks have no `since`)
      await p.evaluate(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T); window.__asks = [];
        T.invoke = (cmd, args, o) => { if (cmd === "op" && args?.msg?.op === "usage" && args.msg.since != null) window.__asks.push({ ...args.msg, tid: args.tid }); return inv(cmd, args, o); }; });
      const asks = () => p.evaluate(() => window.__asks);
      await p.keyboard.press("Control+Shift+U"); await p.waitForTimeout(900);
      await step(p, `${T}-menu`, async () => { await btn.focus(); await p.keyboard.press("Enter"); await p.waitForTimeout(150); await p.keyboard.press("ArrowDown");
        must(await p.getByRole("menuitem", { name: "Last hour" }).evaluate((e) => e === document.activeElement), "the menu's arrows"); });
      await step(p, `${T}-menu-esc`, async () => { await p.keyboard.press("Escape"); await p.waitForTimeout(250);
        must(await dlg.isVisible() && await btn.evaluate((e) => e === document.activeElement), "Esc shuts the menu alone, the focus back on its button"); });
      // (the button says the range: the line under the heading says what it is, and for all time since when)
      const own = /What your runs cost, from tazuna's own log on this computer\./;
      const want = { "Last 15 minutes": [own, /max \$\S+ a minute/, [15, 16]], "Last hour": [own, /per 5 minutes/, [12, 13]], "Last 3 hours": [own, /per 15 minutes/, [12, 13]],
        "Last 24 hours": [own, /an hour/, [24, 25]], "Last 7 days": [own, /a day/, [7]], "Last 30 days": [own, /a day/, [30]], "Last 90 days": [own, /a day/, [90]],
        "All time": [/What your runs cost, from tazuna's own log on this computer, since your first run on \w+ \d+\./, /a day/, [30, 31]] };
      for (const [name, [note, max, bars]] of Object.entries(want)) await step(p, `${T}-${name.toLowerCase().replace(/\s+/g, "-")}`, async () => {
        await pick(name); const text = await dlg.innerText(), f = await fits();
        must(note.test(text) && max.test(text) && bars.includes(f.bars) && f.wide <= 0 && f.apart && (await btn.innerText()).trim() === name, `${name}: ${JSON.stringify(f)} ${text.slice(text.indexOf("Spending"), text.indexOf("Spending") + 260)}`);
        await dlg.locator("[role=group]").hover(); });
      // the lower half under the last hour: the table, and nothing for tuning tazuna (bench/realuse.py has that; no recording
      // is read for this page)
      await step(p, `${T}-last-hour-below`, async () => { await pick("Last hour"); const all = await asks(), text = await dlg.innerText();
        must(all.length && all.every((a) => !("signals" in a)) && !/clear misses|pushback/i.test(text), `asked: ${JSON.stringify(all)}`);
        await dlg.locator("table").last().scrollIntoViewIfNeeded(); must((await fits()).wide <= 0, "the lower half wider than the page"); });
      // the start page's refresh after a turn (90 days from later): the page asks its own range again, the last 90 days for
      // any that short, and keeps its rows meanwhile
      await step(p, `${T}-refresh`, async () => { const before = await asks(), a = before.at(-1), first = before[0].since;
        await p.evaluate((a) => window.__TAURI_INTERNALS__.emit("tazuna-view", { tid: a.tid, msg: { type: "usage", rows: [], since: Date.now() / 1000 - 3600 } }), a); await p.waitForTimeout(300);
        const after = await asks(), f = await fits(); must(after.length === before.length + 1 && Math.abs(after.at(-1).since - first) < 90 && [12, 13].includes(f.bars), `the refresh: ${JSON.stringify([before, after.at(-1), f])}`); });
      // yesterday 9am to 2pm today: hours over midnight
      const now = new Date(), y9 = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1, 9), t14 = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 14);
      await step(p, `${T}-custom`, async () => { await pick("Custom range…");
        must(await dlg.getByLabel("From", { exact: true }).evaluate((e) => e === document.activeElement), "the range's start takes the focus");
        await dlg.getByLabel("From", { exact: true }).fill(local(y9)); await dlg.getByLabel("To", { exact: true }).fill(local(t14)); await p.waitForTimeout(300);
        const text = await dlg.innerText(), f = await fits(), label = (await btn.innerText()).trim();
        must(/^\w+ \d+, 9am – \w+ \d+, 2pm$/.test(label) && own.test(text) && /an hour/.test(text) && f.bars === 30 && f.wide <= 0 && f.apart, `custom: ${label} ${JSON.stringify(f)}`); });
      // an end before the start: said, neither end moves by itself and the figures stay (it took the start along; review 36)
      await step(p, `${T}-custom-swap`, async () => { const label = (await btn.innerText()).trim(), to = dlg.getByLabel("To", { exact: true }); await to.fill(local(new Date(y9.getTime() - 3600e3))); await p.waitForTimeout(250);
        must(await dlg.getByLabel("From", { exact: true }).inputValue() === local(y9) && await to.getAttribute("aria-invalid") === "true" && /The start is after the end/.test(await dlg.innerText()) && (await btn.innerText()).trim() === label, "start after end"); });
      // six hours with nothing in them: the test data runs at this time of each day and just before it (8pm to 2am was not
      // empty in the evening)
      const none = new Date(now.getTime() - 17 * 3600e3); none.setMinutes(0, 0, 0);
      await step(p, `${T}-custom-empty`, async () => { await dlg.getByLabel("From", { exact: true }).fill(local(none)); await dlg.getByLabel("To", { exact: true }).fill(local(new Date(none.getTime() + 6 * 3600e3))); await p.waitForTimeout(300);
        const text = await dlg.innerText(); must(/Nothing ran from \w+ \d+, \d+[ap]m to (\w+ \d+, )?\d+[ap]m\./.test(text) && !(await fits()).bars, `custom empty: ${text.slice(text.indexOf("Spending"), text.indexOf("Spending") + 200)}`); });
      // a year before 1970 (years 1 to 99 read as 1901 to 1999) is no start: the range stays, the page never waits on it
      await step(p, `${T}-custom-1970`, async () => { const label = (await btn.innerText()).trim();
        for (const v of ["1950-01-01T00:00", "0050-01-01T00:00"]) { await dlg.getByLabel("From").fill(v); await p.waitForTimeout(200); }
        const text = await dlg.innerText(); must((await btn.innerText()).trim() === label && !text.includes("Reading the run log") && !(await asks()).some((a) => a.since < 0), `before 1970: ${label} ${text.slice(text.indexOf("Spending"), text.indexOf("Spending") + 120)}`); });
      // the range picked by hand comes back as it was, from another range or picked again
      await step(p, `${T}-custom-kept`, async () => { const label = (await btn.innerText()).trim(); await pick("Last hour"); await pick("Custom range…"); const back = (await btn.innerText()).trim();
        await pick("Custom range…"); must(back === label && (await btn.innerText()).trim() === label, `the custom range kept: ${label} | ${back}`); });
      await pick("Last 15 minutes"); await esc(p);
      // today's runs gone: the last 15 minutes empty, the range kept on reopening
      await p.evaluate(() => { window.__NO_TODAY__ = true; });
      await step(p, `${T}-empty`, async () => { await p.keyboard.press("Control+Shift+U"); await p.waitForTimeout(900); const text = await dlg.innerText();
        must(text.includes("Nothing ran in the last 15 minutes.") && !(await fits()).bars && (await btn.innerText()).trim() === "Last 15 minutes", `empty: ${text.slice(text.indexOf("Spending"), text.indexOf("Spending") + 200)}`); });
      log.push(`${T} page errors: ${JSON.stringify(p.errs.slice(0, 5))}`);
      await ctx.close();
    }
    // a rolling range moves on while the page is open: two minutes on, the last 15 minutes end two minutes later
    { const [ctx, p] = await ctxOf({ w: 1000, h: 900, extra: `localStorage.setItem("tazuna.usage-range", '{"key":"15m"}')` });
      await p.clock.install(); await p.keyboard.press("Control+Shift+U"); await p.waitForTimeout(900);
      const dlg = p.getByRole("dialog", { name: "Usage" }), right = () => dlg.locator(".justify-between > span").last().innerText();
      await step(p, "range-tick", async () => { const was = await right(); await p.clock.runFor(120_000); await p.waitForTimeout(200); const is = await right();
        must(was !== is && /\d(am|pm)$/.test(is), `the last 15 minutes after two minutes: ${was} → ${is}`); });
      await ctx.close(); }
    if (process.env.ONLY === "usage") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  // design review 14's picks from mockups/v12.html (ONLY=v12: these alone, with v13's below; ONLY=v13: v13's alone): the composer's pills with no fill (a hairline on
  // hover), sentence-case modes and the short placeholder, in a 520 px box too; the Stats as rows (Settings › Appearance ›
  // Stats, kept) and the tiles' empty states; Ai, the default accent, in both themes with the in-page contrast audit
  // (review/audit.cjs), and the window under every accent; the reading column centred beside the work panel, gliding there
  // and back (snapping under reduced motion); the copy pass's strings; the window at 1000 and 1440 px
  if (!process.env.ONLY || process.env.ONLY === "v12" || process.env.ONLY === "v13") {
    const ok = (c, what) => { if (!c) throw new Error(what); };
    const VIBE = "Make the request logger", AUDIT = require("./audit.cjs");
    // the last view the window got, sent again changed (as LAST, further down)
    const AGAIN = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { if (p?.msg?.type === "view") window.__lastView = p; return emit(e, p); };
      window.__again = (f) => { const { tid, msg } = window.__lastView; T.view(tid, f({ ...msg, from: 0 })); }; })();`;
    const rowsOf = (p) => p.evaluate(() => { const s = document.querySelector("section[aria-label=Stats]"); if (!s) return null;
      const rs = [...s.querySelectorAll(".grid.min-h-\\[29px\\]")];
      return { rows: rs.map((r) => r.innerText.replace(/\s+/g, " ").trim()), lines: s.querySelectorAll(".grid svg path").length, tiles: s.querySelectorAll(".rounded-\\[10px\\], [data-figure]").length,
        dot: /live/.test(s.querySelector("div").innerText), wide: s.scrollWidth - s.clientWidth, quiet: rs.filter((r) => r.lastElementChild.className.includes("text-faint")).map((r) => r.firstElementChild.textContent) }; });
    const gaps = (p) => p.evaluate(() => { const m = document.querySelector("main").getBoundingClientRect(), t = document.querySelector("[data-msg]").getBoundingClientRect(), c = document.querySelector("[data-composer]").getBoundingClientRect();
      return { left: Math.round(t.left + 28 - m.left), right: Math.round(m.right - (t.right - 28)), text: Math.round(t.width - 56), boxLeft: Math.round(c.left - m.left), boxRight: Math.round(m.right - c.right) }; });
    if (process.env.ONLY !== "v13") for (const theme of ["dark", "light"]) {
      const T = `v12-${theme[0]}`, [ctx, p] = await ctxOf({ theme, w: 1440, h: 900, extra: AGAIN });
      await step(p, `${T}-pills`, async () => {
        await open(p, "Why is the CI build");
        const box = p.locator("[data-composer]"), mode = box.locator("button[aria-haspopup=menu]").first();
        const look = () => mode.evaluate((b) => { const cs = getComputedStyle(b); return { bg: cs.backgroundColor, border: cs.borderTopColor, text: b.innerText.trim(), icon: !!b.querySelector("svg") }; });
        const lineStrong = await p.evaluate(() => { const d = document.createElement("i"); d.style.color = "var(--line-strong)"; document.body.append(d); const c = getComputedStyle(d).color; d.remove(); return c; });
        const rest = await look(); await mode.hover(); await p.waitForTimeout(200); const hover = await look();
        log.push(`${T} mode pill: rest ${JSON.stringify(rest)}, hover ${JSON.stringify(hover)}`);
        ok(/rgba\(0, 0, 0, 0\)|transparent/.test(rest.bg) && /rgba\(0, 0, 0, 0\)|transparent/.test(rest.border) && rest.icon && /^[A-Z]/.test(rest.text), `the pill at rest: ${JSON.stringify(rest)}`);
        ok(hover.border === lineStrong && /rgba\(0, 0, 0, 0\)|transparent/.test(hover.bg), `the pill on hover: ${JSON.stringify(hover)} (${lineStrong} wanted)`);
        const ph = await p.getByRole("textbox", { name: "Message" }).getAttribute("placeholder");
        ok(ph === "/ for commands, @ for files and earlier conversations", `the placeholder: ${ph}`);
        await box.screenshot({ path: `${OUT}/${T}-pills-hover-box.png` });
        await mode.focus(); await p.keyboard.press("Tab"); await p.keyboard.press("Shift+Tab"); await p.waitForTimeout(150);
        await box.screenshot({ path: `${OUT}/${T}-pills-focus-box.png` });
        // the menu: sentence case, six words at most a line
        await mode.click(); await p.waitForTimeout(200);
        const items = await p.getByRole("menuitemradio").allInnerTexts();
        log.push(`${T} mode menu: ${JSON.stringify(items)}`);
        ok(items.length === 6 && items.every((t) => /^[A-Z]/.test(t) && t.split("\n").pop().split(/\s+/).length <= 6), `the mode menu: ${JSON.stringify(items)}`);
        await p.screenshot({ path: `${OUT}/${T}-mode-menu.png` });
        await esc(p);
      });
      // a 520 px box, full mode and the longest model label: one row, nothing past the box
      await step(p, `${T}-pills-520`, async () => {
        await p.evaluate(() => window.__again((v) => ({ ...v, mode: "full" }))); await p.waitForTimeout(200);
        await p.evaluate(() => { document.querySelector("[data-composer]").style.width = "520px"; }); await p.waitForTimeout(200);
        const fit = await p.evaluate(() => { const b = document.querySelector("[data-composer]").getBoundingClientRect(), row = document.querySelector(".tz-pills"), kids = [...row.querySelectorAll("button")].map((e) => e.getBoundingClientRect());
          return { tops: [...new Set(kids.map((k) => Math.round(k.top + k.height / 2)))].length, past: kids.filter((k) => k.right > b.right + 0.5).length, over: row.scrollWidth - row.clientWidth, text: row.innerText.replace(/\s+/g, " ") }; });
        log.push(`${T} 520 px box: ${JSON.stringify(fit)}`);
        await p.locator("[data-composer]").screenshot({ path: `${OUT}/${T}-pills-520-box.png` });
        await p.evaluate(() => { document.querySelector("[data-composer]").style.width = ""; });
        ok(fit.tops === 1 && !fit.past && fit.over <= 0, `the pills in 520 px: ${JSON.stringify(fit)}`);
      });
      // Ai by default: nothing kept is Ai; the selected row's fill; the window's text against WCAG AA (review/audit.cjs)
      await step(p, `${T}-ai-default`, async () => {
        const got = await p.evaluate(() => { const r = getComputedStyle(document.documentElement), row = document.querySelector("aside[aria-label=Conversations] .bg-selected");
          return { kept: localStorage.getItem("tazuna.accent"), attr: document.documentElement.dataset.accent ?? "-", accent: r.getPropertyValue("--accent").trim(), live: r.getPropertyValue("--live").trim(), selected: r.getPropertyValue("--selected").trim(), row: row ? getComputedStyle(row).backgroundColor : null }; });
        log.push(`${T} Ai: ${JSON.stringify(got)}`);
        ok(got.kept === null && got.attr === "-" && got.accent === (theme === "dark" ? "#86b9db" : "#1d5f86") && got.live === got.accent && got.selected === (theme === "dark" ? "#222b30" : "#e0e7e9"), `Ai: ${JSON.stringify(got)}`);
        const a = await p.evaluate(AUDIT); log.push(`${T} Ai audit, conversation: ${JSON.stringify({ contrast: a.contrast, clipped: a.clipped, overflowX: a.overflowX })}`);
      });
      // the Stats: tiles by default; rows from Settings, kept over a reload, no live dot, lines from 8 calls
      await step(p, `${T}-stats-tiles`, async () => { await open(p, VIBE); await panelUp(p); await p.waitForTimeout(700);
        const r = await rowsOf(p); ok(r.tiles >= 4 && !r.rows.length, `tiles by default: ${JSON.stringify(r)}`); });
      await step(p, `${T}-settings-stats`, async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(300);
        await p.getByRole("button", { name: "Appearance", exact: true }).click(); await p.waitForTimeout(200);
        const text = await p.getByRole("dialog", { name: "Settings" }).innerText();
        ok(!/System follows|Buttons, focus|larger or smaller|The type an answer/.test(text) && /Stats\s*(Tiles|Charts)\s*Rows/.test(text), `Appearance: ${text}`);
        await p.getByRole("radiogroup", { name: "Stats" }).getByRole("radio", { name: "Rows" }).click(); await p.waitForTimeout(200);
        ok(await p.evaluate(() => localStorage.getItem("tazuna.stats")) === "rows", "Rows was not kept"); });
      await esc(p);
      await step(p, `${T}-stats-rows-turn`, async () => { const r = await rowsOf(p); log.push(`${T} rows, this turn: ${JSON.stringify(r)}`);
        ok(r.rows.length >= 7 && !r.tiles && !r.lines && r.wide <= 0 && r.rows[0].startsWith("In") && r.rows.some((x) => /^Calls 3$/.test(x)) && r.rows.some((x) => /^Time to first token median \d/.test(x)), `rows, this turn: ${JSON.stringify(r)}`); });
      await step(p, `${T}-stats-rows-conversation`, async () => { await p.getByRole("radio", { name: "Conversation" }).click(); await p.waitForTimeout(300);
        const r = await rowsOf(p); log.push(`${T} rows, the conversation: ${JSON.stringify(r)}`); ok(r.lines === 3 && r.rows.some((x) => /^Calls 11$/.test(x)) && r.wide <= 0, `rows, 11 calls: ${JSON.stringify(r)}`); });
      // a reply just started: no call yet, zeros quiet, no line, no live dot
      await step(p, `${T}-stats-rows-running`, async () => { await p.getByRole("radio", { name: "This turn" }).click();
        await p.evaluate(() => window.__MOCK__.emit("p6", (v) => ({ ...v, activity: "Thinking", blocks: [...v.blocks, { kind: "prompt", text: "And the README" }] }))); await p.waitForTimeout(500);
        const r = await rowsOf(p); log.push(`${T} rows, running with no call: ${JSON.stringify(r)}`); ok(!r.dot && r.quiet.includes("Calls") && !r.rows.some((x) => /–/.test(x)), `rows while running: ${JSON.stringify(r)}`); });
      await step(p, `${T}-stats-rows-kept`, async () => { await p.reload(); await p.waitForTimeout(1100); await open(p, VIBE); await panelUp(p); await p.waitForTimeout(700);
        const r = await rowsOf(p); ok(r.rows.length >= 7, `rows after a reload: ${JSON.stringify(r)}`); });
      // the tiles' empty states: back to tiles, a reply with one call so far: no sparkline box, quiet zeros, never an empty "–" box
      await step(p, `${T}-stats-tiles-empty`, async () => { await p.evaluate(() => { localStorage.setItem("tazuna.stats", "tiles"); window.dispatchEvent(new Event("tz-looks")); });
        await p.evaluate(() => window.__MOCK__.emit("p6", (v) => ({ ...v, activity: "Thinking", blocks: [...v.blocks, { kind: "prompt", text: "And the README" }] }))); await p.waitForTimeout(500);
        const t = await p.evaluate(() => { const s = document.querySelector("section[aria-label=Stats]"); return { text: s.innerText.replace(/\s+/g, " "), sparks: s.querySelectorAll("[role=group]").length, quiet: [...s.querySelectorAll(".text-faint.leading-\\[25px\\], [data-figure] > .text-faint.tabular-nums")].map((e) => e.textContent) }; });
        log.push(`${T} tiles, no call yet: ${JSON.stringify(t)}`);
        await p.screenshot({ path: `${OUT}/${T}-stats-tiles-no-call.png` });
        ok(!t.sparks && !/Time to first token|Writing speed|Cache hit rate/.test(t.text) && t.quiet.includes("0"), `the tiles' empty state: ${JSON.stringify(t)}`);
        await p.evaluate(() => window.__MOCK__.emit("p6", (v) => v)); await p.waitForTimeout(300); });
      // the reading column beside the panel: centred (equal sheet each side within 1 px), at 1440 and 1600; the glide sampled
      // the header's panel button, pressed in the page (the pointer resting on it takes its title for the tooltip)
      const panelKey = () => p.evaluate(() => document.querySelector("main > header button[data-panel=true]").click());
      for (const w of [1440, 1600]) await step(p, `${T}-centred-${w}`, async () => {
        await p.setViewportSize({ width: w, height: 900 }); await p.waitForTimeout(300); await open(p, "Why is the CI build");
        if (await p.locator("aside[aria-label='The work']").evaluate((a) => a.getBoundingClientRect().width > 0).catch(() => false)) { await panelKey(); await p.waitForTimeout(400); }
        const shut = await gaps(p);
        const frames = await p.evaluate(async () => { const el = document.querySelector("[data-msg]"), out = []; const t0 = performance.now();
          document.querySelector("main > header button[data-panel=true]").click();
          while (performance.now() - t0 < 320) { await new Promise((r) => requestAnimationFrame(r)); out.push([Math.round(performance.now() - t0), Math.round(el.getBoundingClientRect().left * 10) / 10]); } return out; });
        const open_ = await gaps(p);
        const steps = frames.slice(1).map((f, i) => f[1] - frames[i][1]), most = Math.max(...steps.map(Math.abs)), travel = Math.abs(frames.at(-1)[1] - frames[0][1]);
        log.push(`${T} ${w}: shut ${JSON.stringify(shut)}; open ${JSON.stringify(open_)}; glide ${frames.map((f) => `${f[0]}ms:${f[1]}`).join(" ")} (largest step ${most} px of ${travel})`);
        await p.screenshot({ path: `${OUT}/${T}-centred-${w}-open.png` });
        ok(Math.abs(shut.left - shut.right) <= 1 && open_.text === 700 && (SHEET ? Math.abs(open_.left - open_.right) <= 1 && Math.abs(open_.boxLeft - open_.boxRight) <= 1 : Math.abs(open_.left - open_.boxLeft) <= 1 && Math.abs(open_.right - open_.boxRight) <= 1 && open_.right >= 322), `not centred at ${w}: ${JSON.stringify([shut, open_])}`);
        // a glide: frames between the two ends, one way only, never the whole way in one frame (a headless sample at ~30 fps
        // of the ease-out: a slow frame took 113 of 148 px, a jump would take it all)
        ok((frames.filter((f) => f[1] !== frames[0][1] && f[1] !== frames.at(-1)[1]).length >= 2 || (!SHEET && travel < 20)) && (steps.every((d) => d <= 0) || steps.every((d) => d >= 0)) && (most < travel * 0.9 || (!SHEET && travel < 20)), `no glide at ${w}: largest step ${most} of ${travel}`);
        await panelKey(); await p.waitForTimeout(400);
        const back = await gaps(p); ok(JSON.stringify(back) === JSON.stringify(shut), `closing did not come back: ${JSON.stringify([shut, back])}`);
      });
      await p.setViewportSize({ width: 1440, height: 900 });
      // mid-glide frames, to look at
      await step(p, `${T}-glide-frames`, async () => { await open(p, "Why is the CI build");
        await panelKey();
        for (const ms of [40, 90]) { await p.waitForTimeout(ms === 40 ? 40 : 50); await p.screenshot({ path: `${OUT}/${T}-glide-${ms}ms.png` }); }
        await p.waitForTimeout(400); await panelKey(); await p.waitForTimeout(400); });
      // the window under every accent (rows and the panel open, a selected row, the composer)
      await p.evaluate(() => { localStorage.setItem("tazuna.stats", "rows"); window.dispatchEvent(new Event("tz-looks")); });
      await open(p, VIBE); await panelUp(p); await p.waitForTimeout(600);
      for (const accent of ["ai", "indigo", "jade", "amber", "rose", "graphite"]) await step(p, `${T}-window-${accent}`, async () => {
        await p.evaluate((a) => { if (a === "ai") delete document.documentElement.dataset.accent; else document.documentElement.dataset.accent = a; }, accent); await p.waitForTimeout(150);
        const a = await p.evaluate(AUDIT); log.push(`${T} ${accent} audit: ${JSON.stringify({ contrast: a.contrast, clipped: a.clipped })}`); });
      await p.evaluate(() => { delete document.documentElement.dataset.accent; localStorage.removeItem("tazuna.stats"); });
      log.push(`${T} page errors: ${JSON.stringify(p.errs.slice(0, 5))}`);
      await ctx.close();
      // reduced motion: the column snaps (its first frame is already the last)
      const [c3, q] = await ctxOf({ theme, w: 1440, h: 900, motion: "reduce" });
      await step(q, `${T}-centred-snap`, async () => { await open(q, "Why is the CI build");
        const frames = await q.evaluate(async () => { const el = document.querySelector("[data-msg]"), out = []; document.querySelector("main > header button[data-panel=true]").click();
          for (let i = 0; i < 8; i++) { await new Promise((r) => requestAnimationFrame(r)); out.push(Math.round(el.getBoundingClientRect().left)); } return out; });
        log.push(`${T} reduced motion: ${frames.join(" ")}`); ok(new Set(frames).size === 1, `it glided under reduced motion: ${frames}`); });
      await c3.close();
      // 1000 px (the panel over the conversation) and the copy pass's places: the start page, the setup dialog, Settings
      const [c4, r] = await ctxOf({ theme, w: 1000, h: 760 });
      await step(r, `${T}-1000-conversation`, async () => { await open(r, "Why is the CI build"); });
      await step(r, `${T}-1000-panel`, async () => { await r.getByTitle(/^Open the work panel/).click(); await r.waitForTimeout(500); });
      await esc(r);
      await step(r, `${T}-1000-start`, async () => { await r.keyboard.press("Control+n"); await r.waitForTimeout(500);
        const t = await r.locator("main").innerText(); ok(!t.includes("any project on this machine"), "the start page's subline is back"); });
      await step(r, `${T}-1000-providers`, async () => { await r.keyboard.press("Control+,"); await r.waitForTimeout(300); await r.getByRole("button", { name: "Providers" }).click(); await r.waitForTimeout(300);
        const t = await r.getByRole("dialog", { name: "Settings" }).innerText(); ok(t.includes("Claude runs on your subscription; other providers take a key or a sign-in."), "the providers' line"); });
      await step(r, `${T}-1000-mcp`, async () => { await r.getByRole("button", { name: "Tools & plugins" }).click(); await r.waitForTimeout(300);
        const t = await r.getByRole("dialog", { name: "Settings" }).innerText(); ok(!/terminal's|\/mcp\b(?!\.)/.test(t.replace(/https?:\S+/g, "")), `a terminal command in Settings: ${t}`); });
      await step(r, `${T}-1000-appearance`, async () => { await r.getByRole("button", { name: "Appearance", exact: true }).click(); await r.waitForTimeout(200); });
      await esc(r);
      await step(r, `${T}-1000-setup`, async () => { await r.keyboard.press("Control+k"); await r.keyboard.type("Set up tazuna"); await r.keyboard.press("Enter"); await r.waitForTimeout(500);
        const t = await r.getByRole("dialog").first().innerText(); ok(t.includes("Everything here can wait. Ctrl+K › Set up tazuna brings this back."), `the setup's first line: ${t.slice(0, 200)}`); });
      await esc(r);
      await step(r, `${T}-1000-approval`, async () => { await open(r, "Bump the TLS library"); await r.getByText("Allow a shell command?").waitFor({ timeout: 4000 }); });
      log.push(`${T} 1000 page errors: ${JSON.stringify(r.errs.slice(0, 5))}`);
      await c4.close();
    }
    // P7, the conversation numbers (mockups/v13.html, M-A): the composer's strip under the box by default, above it, in the
    // status bar, off; each number once; a click (or Enter) opens Stats over the conversation; plan, free and running; 1000
    // px; the start page has none; the route line hidden
    const FREE = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { const m = p?.msg;
      if (window.__free && m?.type === "models") m.choices = [...m.choices.map((c) => ({ ...c, current: false })), { model: "qwen3-coder:30b", label: "Qwen3 Coder 30B", provider: "Ollama", place: "this machine", price: "free", url: "http://localhost:11434/v1", key_env: null, why_not: null, efforts: [], effort: null, current: true }];
      return emit(e, p); }; })();`;
    const strip = (p) => p.evaluate(() => { const c = document.querySelector("[data-composer]"), s = c?.querySelector(".tz-nums"), bar = document.querySelector("footer[aria-label=Status]").innerText;
      return s ? { at: s === c.firstElementChild || s.previousElementSibling === c.querySelector("textarea[aria-hidden]") ? "top" : s === c.lastElementChild ? "under" : "middle", text: s.innerText.replace(/\s+/g, " ").trim(), drop: s.dataset.drop,
        h: Math.round(s.getBoundingClientRect().height), over: s.scrollWidth - s.clientWidth, first: Math.round(s.querySelector("button svg").getBoundingClientRect().left - c.querySelector("textarea:not([aria-hidden])").getBoundingClientRect().left), titles: [...s.querySelectorAll("button")].map((b) => b.title || b.getAttribute("aria-description")), bar }
        : { at: "none", bar }; });
    const setNumbers = (p, v) => p.evaluate((x) => { localStorage.setItem("tazuna.numbers", x); window.dispatchEvent(new Event("tz-looks")); }, v);
    for (const theme of ["dark", "light"]) {
      const T = `v13-${theme[0]}`, [ctx, p] = await ctxOf({ theme, w: 1440, h: 900, extra: AGAIN + FREE });
      const box = (name) => p.locator("[data-composer]").screenshot({ path: `${OUT}/${T}-${name}-box.png` });
      await step(p, `${T}-start-none`, async () => { const s = await strip(p); ok(s.at === "none", `a strip on the start page: ${JSON.stringify(s)}`); });
      await step(p, `${T}-under`, async () => { await open(p, "Why is the CI build"); await p.mouse.move(5, 400); await p.waitForTimeout(200); const s = await strip(p); log.push(`${T} under: ${JSON.stringify(s)}`);
        ok(s.at === "under" && s.h === 32 && Math.abs(s.first) <= 1 && !/context|cache \d|this chat \$/.test(s.bar), `the strip under the box, the status bar without the numbers: ${JSON.stringify(s)}`); await box("under"); });
      await step(p, `${T}-opens-stats`, async () => { await p.locator(".tz-nums button").first().click(); await p.waitForTimeout(700);
        const sc = await p.getByRole("radio", { name: "Conversation" }).getAttribute("aria-checked"); ok(sc === "true", `Stats not over the conversation: ${sc}`); });
      await p.evaluate(() => document.querySelector("main > header button[data-panel=true]")?.click()); await p.waitForTimeout(400);
      await step(p, `${T}-keys`, async () => { await p.getByRole("textbox", { name: "Message" }).focus(); await p.keyboard.press("ArrowLeft"); await p.locator(".tz-nums button").first().focus(); await box("focus");
        await p.keyboard.press("Enter"); await p.waitForTimeout(600); ok(await p.locator("section[aria-label=Stats]").count() === 1, "Enter on a number did not open Stats"); });
      await p.evaluate(() => document.querySelector("main > header button[data-panel=true]")?.click()); await p.waitForTimeout(400);
      // a plan at API prices (the Mistral Vibe plan), then one with no reference price (Z.ai Coding Plan)
      await step(p, `${T}-plan`, async () => { await open(p, VIBE); await p.mouse.move(5, 400); const s = await strip(p); log.push(`${T} plan: ${JSON.stringify(s)}`);
        ok(/\$[\d.]+ at API prices, not billed/.test(s.text) && s.titles.some((t) => /On your Mistral Vibe plan/.test(t)), `the plan's cost: ${JSON.stringify(s)}`); await box("plan"); });
      await step(p, `${T}-plan-no-ref`, async () => { await open(p, "Rename the config loader"); await p.mouse.move(5, 400);
        // every turn on the plan with no reference price (the mock's last one was paid)
        await p.evaluate(() => window.__again((v) => ({ ...v, blocks: v.blocks.map((b) => (b.kind === "done" ? { ...b, plan: true, provider: "Z.ai Coding Plan", price_m: undefined, model: b.model ?? "glm-5.3", cost: 0, run_cost: 0 } : b)) }))); await p.waitForTimeout(300);
        const s = await strip(p); log.push(`${T} no reference: ${JSON.stringify(s)}`);
        ok(/not billed \(Z\.ai Coding Plan\)/.test(s.text) && !/\$0(?!\.)/.test(s.text), `a plan with no reference price: ${JSON.stringify(s)}`); await box("plan-no-ref"); });
      // running: t/s comes last, nothing before it moves
      await step(p, `${T}-running`, async () => { await open(p, VIBE); const before = await strip(p);
        await p.evaluate(() => window.__MOCK__.emit("p6", (v) => ({ ...v, activity: "Tool", blocks: [...v.blocks, { kind: "prompt", text: "And the README" }],
          calls: [...v.calls, { block: v.blocks.length + 1, fresh: 900, cached: 157000, out: 120, first_ms: 800, tps: 210, total_ms: 1500, role: null, model: "mistral-medium-3.5", provider: "Mistral Vibe", cost: 0.004 }] }))); await p.waitForTimeout(500);
        const s = await strip(p); log.push(`${T} running: ${JSON.stringify(s)}`);
        ok(/\d+ t\/s$/.test(s.text) && s.first === before.first && s.over <= 0, `running: ${JSON.stringify([before, s])}`); await box("running"); await p.screenshot({ path: `${OUT}/${T}-running-window.png` }); });
      await p.evaluate(() => window.__MOCK__.emit("p6", (v) => v)); await p.waitForTimeout(300);
      // a local model: "free on this machine", no cache part
      await step(p, `${T}-free`, async () => { await open(p, "Why is the CI build");
        await p.evaluate(() => { window.__free = true; window.__TAURI_INTERNALS__.invoke("op", { tid: window.__lastView.tid, msg: { op: "models" } }); }); await p.waitForTimeout(300);
        await p.evaluate(() => window.__again((v) => ({ ...v, model: "qwen3-coder:30b", cost: 0, context_window: null, usage: { ...v.usage, cache_read: 0, cache_write: 0 },
          calls: (v.calls ?? []).map((c) => ({ ...c, fresh: c.fresh + c.cached, cached: 0, cost: 0 })), blocks: v.blocks.map((b) => (b.kind === "done" ? { ...b, cost: 0, run_cost: 0, plan: false, provider: undefined, estimate: false } : b)) }))); await p.waitForTimeout(400);
        const s = await strip(p); log.push(`${T} free: ${JSON.stringify(s)}`); ok(/free on this machine/.test(s.text) && !/cached|%/.test(s.text), `a local model: ${JSON.stringify(s)}`); await box("free");
        // its Cost tile: "$0" quiet, not a big number
        await p.locator(".tz-nums button").first().click(); await p.waitForTimeout(500);
        const q = await p.evaluate(() => [...document.querySelectorAll("section[aria-label=Stats] .leading-\\[25px\\], section[aria-label=Stats] [data-figure] > .tabular-nums")].map((e) => e.textContent));
        await p.evaluate(() => document.querySelector("main > header button[data-panel=true]")?.click()); await p.waitForTimeout(300);
        ok(q.includes("$0"), `the free model's Cost tile: ${JSON.stringify(q)}`); });
      await p.evaluate(() => { window.__free = false; window.__TAURI_INTERNALS__.invoke("op", { tid: window.__lastView.tid, msg: { op: "models" } }); }); await p.waitForTimeout(300);
      // the route line: a paid model says nothing under the box now
      await step(p, `${T}-route-line-hidden`, async () => { await open(p, "Why is the CI build");
        await p.evaluate(() => window.__TAURI_INTERNALS__.invoke("op", { tid: window.__lastView.tid, msg: { op: "model", model: "deepseek-v4.1-flash", url: null, key_env: null } })); await p.waitForTimeout(500);
        const under = await p.evaluate(() => document.querySelector("[data-composer]").parentElement.innerText); ok(!/→ .* paid/.test(under), `the route line shows: ${under}`); });
      // the setting: above, the status bar, off, and back
      await step(p, `${T}-above`, async () => { await setNumbers(p, "above"); await p.waitForTimeout(200); const s = await strip(p); ok(s.at === "top" && !/this chat \$/.test(s.bar), `above: ${JSON.stringify(s)}`); await box("above"); });
      await step(p, `${T}-in-bar`, async () => { await setNumbers(p, "bar"); await p.waitForTimeout(200); const s = await strip(p); log.push(`${T} in the status bar: ${s.bar}`); ok(s.at === "none" && /context|this chat/.test(s.bar), `the status bar: ${JSON.stringify(s)}`);
        await p.screenshot({ path: `${OUT}/${T}-in-bar-window.png` }); });
      await step(p, `${T}-off`, async () => { await setNumbers(p, "off"); await p.waitForTimeout(200); const s = await strip(p); ok(s.at === "none" && !/context|this chat/.test(s.bar), `off: ${JSON.stringify(s)}`); });
      await step(p, `${T}-settings-numbers`, async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(300); await p.getByRole("button", { name: "Appearance", exact: true }).click();
        await p.getByRole("radiogroup", { name: "Conversation numbers" }).getByRole("radio", { name: "Under the box" }).click(); await p.waitForTimeout(200);
        ok(await p.evaluate(() => localStorage.getItem("tazuna.numbers")) === "under", "Under the box was not kept"); });
      await esc(p);
      // the review's fixes: the cost opens the conversation's slip with the strip on; Tab reaches the numbers, Shift+Tab
      // from the box with them above; the speed opens Stats at this turn; a running reply keeps its cost ("so far")
      await step(p, `${T}-cost-slip`, async () => { await setNumbers(p, "under"); await open(p, VIBE); await p.mouse.move(5, 400);
        await p.locator(".tz-nums button").nth(1).click(); await p.waitForTimeout(400);
        const t = await p.getByRole("dialog", { name: "This conversation's receipt" }).innerText(); ok(/Total|Mistral Vibe/.test(t), `the slip from the strip: ${t.slice(0, 120)}`);
        await p.screenshot({ path: `${OUT}/${T}-cost-slip.png` }); await esc(p); });
      await step(p, `${T}-tab-reach`, async () => { await p.getByRole("textbox", { name: "Message" }).focus(); let at = 0;
        // the mode, the model, attach, then the numbers
        for (let i = 1; i < 6 && !at; i++) { await p.keyboard.press("Tab"); if (await p.evaluate(() => !!document.activeElement?.closest(".tz-nums"))) at = i; }
        ok(at === 4, `Tab from the box reaches the numbers after ${at} steps`); });
      await step(p, `${T}-shift-tab-above`, async () => { await setNumbers(p, "above"); await p.waitForTimeout(200); const mode0 = await p.locator("[data-composer] button[aria-haspopup=menu]").first().innerText();
        await p.getByRole("textbox", { name: "Message" }).focus(); await p.keyboard.press("Shift+Tab"); await p.waitForTimeout(150);
        const at = await p.evaluate(() => !!document.activeElement?.closest(".tz-nums")), mode1 = await p.locator("[data-composer] button[aria-haspopup=menu]").first().innerText();
        ok(at && mode0 === mode1, `Shift+Tab with the numbers above: in the strip ${at}, mode ${mode0} → ${mode1}`); await box("shift-tab-above"); await setNumbers(p, "under"); });
      await step(p, `${T}-running-keeps-cost`, async () => {
        const read = () => p.evaluate(() => { const s = document.querySelector(".tz-nums"), b = [...s.querySelectorAll("button")], t = (e) => e.getAttribute("title") ?? e.getAttribute("aria-description") ?? e.getAttribute("aria-label") ?? "";
          return { text: s.innerText.replace(/\s+/g, " "), ctx: Math.round(b[0].getBoundingClientRect().left), n: b.length, titles: b.map(t) }; });
        await open(p, VIBE); const before = await read();
        // Claude's own models bring no model on a call: no running sum; the finished turns' stays, "so far"
        await p.evaluate(() => window.__MOCK__.emit("p6", (v) => ({ ...v, activity: "Tool", blocks: [...v.blocks, { kind: "prompt", text: "And the README" }],
          calls: [...v.calls, { block: v.blocks.length + 1, fresh: 900, cached: 157000, out: 120, first_ms: 800, tps: 210, total_ms: 1500, role: null }] }))); await p.waitForTimeout(400);
        const during = await read(); log.push(`${T} a reply with no price yet: ${JSON.stringify([before, during])}`);
        // the speed was there before too (the last reply's average, desktop 0.1.131): the reply's own now, nothing comes or goes
        ok(/\$0\.069 so far/.test(during.text) && during.n === before.n && during.ctx === before.ctx, `the cost during a reply: ${JSON.stringify([before, during])}`);
        ok(during.titles.some((x) => x.startsWith("This conversation's cost so far")) && during.titles.at(-1).startsWith("The reply's writing speed"), `the titles during a reply: ${JSON.stringify(during.titles)}`);
        await p.locator(".tz-nums button").last().click(); await p.waitForTimeout(600);
        ok(await p.getByRole("radio", { name: "This turn" }).getAttribute("aria-checked") === "true", "the speed did not open Stats at this turn");
        await p.evaluate(() => document.querySelector("main > header button[data-panel=true]")?.click()); await p.evaluate(() => window.__MOCK__.emit("p6", (v) => v)); await p.waitForTimeout(400); });
      // a side chat at the right: a number puts it aside and opens Stats over the conversation; the side chat comes back from
      // its button, and Stats shut and opened by hand afterwards are at this turn
      await step(p, `${T}-side-chat-owns`, async () => { const press = async (t) => { await p.evaluate((t) => document.querySelector(`main > header button${t}`).click(), t); await p.waitForTimeout(600); }, chat = () => p.locator("aside[aria-label='Side chat']").count(), scope = () => p.getByRole("radio", { name: "This turn" }).getAttribute("aria-checked");
        await open(p, VIBE); await press("[aria-label^='Side chat']"); await p.getByRole("textbox", { name: "Side message" }).fill("And this?"); await p.locator(".tz-nums button").first().click(); await p.waitForTimeout(600);
        const first = [await chat(), await p.locator("section[aria-label=Stats]").count(), await scope()];
        await press("[aria-label^='Side chat']"); const back = [await chat(), await p.locator("section[aria-label=Stats]").count()];
        await sideShut(p); await press("[data-panel=true]"); await press("[data-panel=true]"); const again = await scope();
        ok(first.join() === "0,1,false" && back.join() === "1,0" && again === "true", `a number with a side chat: ${JSON.stringify([first, back, again])}`);
        await press("[data-panel=true]"); });
      // the palette's efforts and the picker's effort keys in sentence case; the providers' line on one line
      await step(p, `${T}-providers-one-line`, async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(300); await p.getByRole("button", { name: "Providers" }).click(); await p.waitForTimeout(300);
        const h = await p.getByText("Claude runs on your subscription; other providers take a key or a sign-in.").evaluate((e) => Math.round(e.getBoundingClientRect().height)); ok(h <= 22, `the providers' line is ${h} px high`); });
      await esc(p);
      log.push(`${T} page errors: ${JSON.stringify(p.errs.slice(0, 5))}`);
      await ctx.close();
      // 1000 px: running, with the plan's long words; one row, what does not fit dropped in order. Larger text is the
      // webview's zoom: a 1000 px window at 1.25 is 800 CSS px wide on a 1.25 scale
      for (const [w, zoom] of [[1000, 1], [1000, 1.25]]) {
        const [c5, r] = await ctxOf({ theme, w: w / zoom, h: 760 / zoom, scale: zoom, extra: AGAIN }), N = `${T}-${w}${zoom > 1 ? "-zoom" : ""}`;
        await step(r, `${N}-running`, async () => { if (w / zoom < 1000) { await r.getByRole("button", { name: "Conversations", exact: true }).click(); await r.waitForTimeout(250); } await open(r, VIBE);
          await r.evaluate(() => window.__MOCK__.emit("p6", (v) => ({ ...v, activity: "Tool", blocks: [...v.blocks, { kind: "prompt", text: "And the README" }],
            calls: [...v.calls, { block: v.blocks.length + 1, fresh: 900, cached: 157000, out: 120, first_ms: 800, tps: 210, total_ms: 1500, role: null, model: "mistral-medium-3.5", provider: "Mistral Vibe", cost: 0.004 }] }))); await r.waitForTimeout(500);
          const s = await strip(r); log.push(`${N} running: ${JSON.stringify(s)}`); ok(s.at === "under" && s.h === 32 && s.over <= 0, `${N}: ${JSON.stringify(s)}`);
          await r.locator("[data-composer]").screenshot({ path: `${OUT}/${N}-running-box.png` });
          // a box narrower than any window gives it (a side chat's): parts drop in order, one row, nothing past it
          await r.evaluate(() => { document.querySelector("[data-composer]").style.width = "400px"; }); await r.waitForTimeout(300);
          const n = await strip(r); log.push(`${N} in 400 px: ${JSON.stringify(n)}`);
          await r.locator("[data-composer]").screenshot({ path: `${OUT}/${N}-400-box.png` });
          await r.evaluate(() => { document.querySelector("[data-composer]").style.width = ""; });
          ok(Number(n.drop) >= 2 && n.h === 32 && n.over <= 0 && !/cached|so far/.test(n.text), `400 px: ${JSON.stringify(n)}`); });
        await c5.close();
      }
      // 1000 px: the panel opens over the conversation; a press on a number keeps it open (no shut-and-open), Esc gives the
      // number its focus back; Settings at Larger text keeps the numbers' keys inside the card
      { const [c6, r] = await ctxOf({ theme, w: 1000, h: 760 }), [c7, z] = await ctxOf({ theme, w: 800, h: 608, scale: 1.25 });
        await open(r, VIBE);
        await step(r, `${T}-effort-labels`, async () => { await r.getByRole("textbox", { name: "Message" }).focus(); await r.keyboard.press("Control+k"); await r.keyboard.type("effort"); await r.waitForTimeout(300);
          await r.screenshot({ path: `${OUT}/${T}-effort-palette.png` });
          const t = await r.evaluate(() => [...document.querySelectorAll("[role=dialog]")].map((d) => d.innerText).join(" | ")); await esc(r); log.push(`${T} palette efforts: ${JSON.stringify(t)}`);
          ok(/Effort\n(Off|Low)\n.*High/s.test(t) && !/\n(high|low|max|off)\n/.test(t), `the palette's efforts: ${JSON.stringify(t)}`); });
        await step(r, `${T}-1000-floating`, async () => { await r.mouse.move(600, 300); const b = r.locator(".tz-nums button").first();
          await b.click(); await r.waitForTimeout(500); const one = await r.locator("div[data-panel].tz-pop").count();
          await b.click(); await r.waitForTimeout(500); const two = await r.locator("div[data-panel].tz-pop").count();
          await r.keyboard.press("Escape"); await r.waitForTimeout(300); const back = await r.evaluate(() => !!document.activeElement?.closest(".tz-nums"));
          ok(one === 1 && two === 1 && back, `the floating panel: open ${one}, after a second press ${two}, focus back ${back}`); });
        await step(z, `${T}-1000-larger-settings`, async () => { await z.keyboard.press("Control+,"); await z.waitForTimeout(300);
          await z.getByRole("button", { name: "Appearance", exact: true }).click(); await z.waitForTimeout(200);
          const fit = await z.evaluate(() => { const g = document.querySelector("[role=radiogroup][aria-label='Conversation numbers']").getBoundingClientRect(), card = document.querySelector("[role=radiogroup][aria-label='Conversation numbers']").closest(".rounded-lg").getBoundingClientRect(); return { past: Math.round(g.right - card.right) }; });
          log.push(`${T} Larger text, the numbers' keys: ${JSON.stringify(fit)}`); ok(fit.past <= 0, `past the card: ${JSON.stringify(fit)}`); });
        await c6.close(); await c7.close(); }
    }
    if (process.env.ONLY === "v12" || process.env.ONLY === "v13") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  // review 14, usage sources and their fix (ONLY=sources: these alone): Settings › Providers' usage line in every state of
  // every way of reading (the API, a key's permission, the CLI not installed, signed out, without the plan, reading; the
  // console never opened, opened with nothing found, the page found, reading, its sign-in forgotten; the allowance form;
  // none), each request's wait (Check again, the switch, Save, Sign in…, Forget) and a second click meanwhile, the picker
  // clicked Console then CLI within 100 ms with slow replies (it never shows Console again), the status bar on a provider
  // whose reading says nothing, and an untracked provider gone from the usage page. Light and dark at 1440, the dialog at
  // 1000; then the usage page's figures with large values at 1000 and 1440. Rows are shot alone, named by state.
  if (!process.env.ONLY || process.env.ONLY === "sources") {
    const ok = (c, what) => { if (!c) throw new Error(what); };
    const check = async (name, fn) => { try { await fn(); log.push(`ok ${name}`); } catch (e) { log.push(`FAIL ${name}: ${String(e).split("\n")[0]}`); } };
    for (const theme of ["dark", "light"]) {
      const [ctx, p] = await ctxOf({ theme, w: 1440, h: 900 });
      // the usage line (queries), and its provider's whole row (shots)
      const row = (name) => p.getByRole("switch", { name: `Track ${name}'s usage` }).locator("xpath=ancestor::div[contains(@class,'flex-col')][1]");
      const prow = (name) => p.getByRole("switch", { name: `Track ${name}'s usage` }).locator("xpath=ancestor::div[contains(@class,'py-3')][1]");
      const shot = async (name, file) => { await prow(name).scrollIntoViewIfNeeded(); await p.waitForTimeout(150); await prow(name).screenshot({ path: `${OUT}/${theme}-${file}.png` }); };
      const said = async (name) => (await row(name).innerText()).replace(/\s+/g, " ");
      // nothing joined by middle dots, never "not signed in" for a console that was opened, no Admin key line
      const clean = async (name) => { const t = await said(name); ok(!t.includes("·") && !/Admin key/.test(t), `${name}: ${t}`); return t; };
      const knob = (o) => p.evaluate((o) => Object.assign(window, o), o);
      const sent = (op) => p.evaluate((op) => window.__SENT__.filter(([c, a]) => (c === "op" ? a.msg.op : c) === op).map(([, a]) => a.msg ?? a), op);
      const refresh = () => p.evaluate(() => { const tid = window.__SENT__.find(([, a]) => a?.tid)?.[1].tid; return window.__TAURI_INTERNALS__.invoke("op", { tid, msg: { op: "usage_sources" } }); });
      const before = await p.getByText("$12.40", { exact: false }).count();
      await step(p, `${theme}-settings-providers`, async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(600); await p.getByRole("button", { name: "Providers", exact: true }).click(); await p.waitForTimeout(500);
        ok(await p.getByRole("switch", { name: /^Track / }).count() === 6, `usage lines: ${await p.getByRole("switch", { name: /^Track / }).count()}`); });
      await check(`${theme} api`, async () => { await shot("SubRouter", "api-ready"); ok((await clean("SubRouter")).includes("Reads automatically"), await said("SubRouter"));
        // the core's own words for a key, as a line of their own reads: a capital
        ok((await prow("SubRouter").innerText()).includes("Managed key (tazuna subrouter --manage)"), await prow("SubRouter").innerText()); });
      await check(`${theme} api-scope`, async () => { await shot("Cheaper Inference", "api-scope-needs-permission"); const t = await clean("Cheaper Inference");
        ok(t.includes("Needs account:read") && await row("Cheaper Inference").getByRole("button").filter({ hasText: /Turn on/ }).count() === 0, t); });
      // Check again waits for its own reply: "Checking…", and a second click sends nothing
      await check(`${theme} api-scope pending`, async () => { await knob({ __DELAY__: 2500 }); const n = (await sent("usage_sources")).length;
        await row("Cheaper Inference").getByRole("button", { name: "Check again" }).click(); await p.waitForTimeout(200);
        await row("Cheaper Inference").getByRole("button", { name: "Checking…" }).click({ force: true }); await p.waitForTimeout(200); await shot("Cheaper Inference", "api-scope-checking");
        ok((await sent("usage_sources")).length === n + 1 && (await sent("usage_sources")).pop().provider === "Cheaper Inference", `requests while pending: ${(await sent("usage_sources")).length - n}`);
        await p.waitForTimeout(2600); ok(await row("Cheaper Inference").getByRole("button", { name: "Check again" }).count() === 1, "Check again back after its reply"); await knob({ __DELAY__: 20 }); });
      await check(`${theme} console found`, async () => { await shot("Qwen Cloud Token Plan", "console-page-found"); const t = await clean("Qwen Cloud Token Plan");
        ok(t.includes("Found /usage") && t.includes("Uses your sign-in; may break the provider's terms.") && !/not signed in/i.test(t) && /Forget sign-in/.test(t) && /Open again/.test(t), t); });
      await check(`${theme} console reading`, async () => { await knob({ __CONSOLE_READY__: true }); await refresh(); await p.waitForTimeout(300); await shot("Qwen Cloud Token Plan", "console-reading");
        ok((await clean("Qwen Cloud Token Plan")).includes("Reads /usage"), await said("Qwen Cloud Token Plan")); await knob({ __CONSOLE_READY__: false }); await refresh(); await p.waitForTimeout(300); });
      await check(`${theme} cli missing`, async () => { await row("Qwen Cloud Token Plan").getByRole("radio", { name: "CLI" }).click(); await p.waitForTimeout(300); await shot("Qwen Cloud Token Plan", "cli-not-installed");
        const t = await clean("Qwen Cloud Token Plan"); ok(t.includes("Not installed") && await row("Qwen Cloud Token Plan").locator("code").count() === 2 && await row("Qwen Cloud Token Plan").getByRole("button", { name: "Check again" }).count() === 1, t); });
      // CLI 1.7.0 answers in 2-3 s: the button says so meanwhile
      await check(`${theme} cli checking`, async () => { await knob({ __DELAY__: 2500, __CLI__: "signed_out" }); const n = (await sent("usage_sources")).length;
        await row("Qwen Cloud Token Plan").getByRole("button", { name: "Check again" }).click(); await p.waitForTimeout(200);
        await row("Qwen Cloud Token Plan").getByRole("button", { name: "Checking…" }).click({ force: true }); await p.waitForTimeout(150); await shot("Qwen Cloud Token Plan", "cli-checking");
        ok((await sent("usage_sources")).length === n + 1, "a second click while checking sent a request"); await p.waitForTimeout(2600); await knob({ __DELAY__: 20 }); });
      await check(`${theme} cli signed out`, async () => { await shot("Qwen Cloud Token Plan", "cli-not-signed-in"); const t = await clean("Qwen Cloud Token Plan");
        ok(t.includes("Not signed in") && (await row("Qwen Cloud Token Plan").locator("code").allInnerTexts()).join() === "qwencloud auth login", t); });
      // signed in, its usage without the plan (it may not see an Individual plan): nothing claimed, the console offered
      await check(`${theme} cli no plan`, async () => { await knob({ __CLI__: "no_plan" }); await row("Qwen Cloud Token Plan").getByRole("button", { name: "Check again" }).click(); await p.waitForTimeout(300);
        await shot("Qwen Cloud Token Plan", "cli-doesnt-show-plan"); const t = await clean("Qwen Cloud Token Plan");
        ok(t.includes("CLI doesn't show this plan") && !/no Token Plan/i.test(t) && await row("Qwen Cloud Token Plan").locator("code").count() === 0 && await row("Qwen Cloud Token Plan").getByRole("button", { name: "Use Console" }).count() === 1, t); });
      await check(`${theme} cli ready`, async () => { await knob({ __CLI__: "ready" }); await refresh(); await p.waitForTimeout(300); await shot("Qwen Cloud Token Plan", "cli-signed-in");
        ok((await clean("Qwen Cloud Token Plan")).includes("Signed in") && await row("Qwen Cloud Token Plan").getByRole("button", { name: "Check again" }).count() === 0, await said("Qwen Cloud Token Plan")); await knob({ __CLI__: "no_plan" }); await refresh(); await p.waitForTimeout(300); });
      // read another way, or not at all: its console sign-in can still go
      await check(`${theme} sign-in kept`, async () => { await shot("Qwen Cloud Token Plan", "cli-console-sign-in-kept");
        ok((await said("Qwen Cloud Token Plan")).includes("Console sign-in kept") && await row("Qwen Cloud Token Plan").getByRole("button", { name: "Forget", exact: true }).count() === 1, await said("Qwen Cloud Token Plan"));
        await row("Qwen Cloud Token Plan").getByRole("switch").click(); await p.waitForTimeout(300); await shot("Qwen Cloud Token Plan", "untracked-console-sign-in-kept");
        ok((await said("Qwen Cloud Token Plan")) === "Usage Console sign-in kept Forget", await said("Qwen Cloud Token Plan"));
        await row("Qwen Cloud Token Plan").getByRole("switch").click(); await p.waitForTimeout(300); });
      // a reply that never comes (the core gone): the wait ends with it, the line as last known
      await check(`${theme} core exit`, async () => { await p.evaluate(() => { window.__DELAY__ = () => 1e9; }); await row("Qwen Cloud Token Plan").getByRole("radio", { name: "Count here" }).click(); await p.waitForTimeout(200);
        ok(await row("Qwen Cloud Token Plan").getByLabel("Saving").count() === 1, "no wait shown");
        await p.evaluate(() => window.__TAURI_INTERNALS__.emit("tazuna-exit", "t-gone")); await p.waitForTimeout(300);
        ok(await row("Qwen Cloud Token Plan").getByLabel("Saving").count() === 0 && await row("Qwen Cloud Token Plan").getByRole("radio", { name: "CLI" }).getAttribute("aria-checked") === "true", `after the exit: ${await said("Qwen Cloud Token Plan")}`);
        await knob({ __DELAY__: 20 }); });
      // Use Console: the method switches
      await check(`${theme} use console`, async () => { await row("Qwen Cloud Token Plan").getByRole("button", { name: "Use Console" }).click(); await p.waitForTimeout(300);
        ok(await row("Qwen Cloud Token Plan").getByRole("radio", { name: "Console" }).getAttribute("aria-checked") === "true" && (await sent("usage_track")).pop().method === "console", "Use Console"); });
      // Console then CLI within 100 ms, each reply 400 ms late and saying the state as its op found it: the picker shows CLI
      // from the second click on, never Console again (the user's recording: it jumped back to Console, then CLI)
      await check(`${theme} race`, async () => { await row("Qwen Cloud Token Plan").getByRole("radio", { name: "CLI" }).click(); await p.waitForTimeout(300); await knob({ __DELAY__: 400 });
        const seen = await p.evaluate(() => new Promise((done) => {
          const group = document.querySelector(`[role=radiogroup][aria-label="How tazuna reads Qwen Cloud Token Plan's usage"]`), key = (n) => [...group.querySelectorAll("[role=radio]")].find((b) => b.textContent === n);
          const picked = () => [...group.querySelectorAll("[role=radio]")].find((b) => b.getAttribute("aria-checked") === "true")?.textContent, out = [], t0 = performance.now();
          const id = setInterval(() => out.push([Math.round(performance.now() - t0), picked()]), 8);
          key("Console").click(); out.push([0, `click Console: ${picked()}`]);
          setTimeout(() => { key("CLI").click(); out.push([Math.round(performance.now() - t0), "click CLI"]); }, 60);
          setTimeout(() => { clearInterval(id); done(out); }, 1500);
        }));
        const at = seen.findIndex(([, w]) => w === "click CLI"), after = seen.slice(at + 1).map(([, w]) => w);
        log.push(`${theme} race: ${JSON.stringify(seen.filter((x, i) => i === 0 || x[1] !== seen[i - 1][1]))}`);
        ok(at > 0 && after.length > 100 && after.every((w) => w === "CLI"), `the picker after the CLI click: ${[...new Set(after)].join(", ")}`);
        const tracks = (await sent("usage_track")).slice(-2).map((m) => m.method).join();
        ok(tracks === "console,cli", `sent ${tracks}`); await knob({ __DELAY__: 20 }); await shot("Qwen Cloud Token Plan", "cli-after-race"); });
      // the switch: its spinner while saving, a second click does nothing
      await check(`${theme} track pending`, async () => { await knob({ __DELAY__: 2500 }); const n = (await sent("usage_track")).length;
        await row("DeepSeek").getByRole("switch").click(); await p.waitForTimeout(150); await row("DeepSeek").getByRole("switch").click({ force: true }); await p.waitForTimeout(150); await shot("DeepSeek", "track-switch-saving");
        ok((await sent("usage_track")).length === n + 1 && await row("DeepSeek").getByRole("switch").getAttribute("aria-busy") === "true", "a second switch click while saving");
        await p.waitForTimeout(2600); ok(await row("DeepSeek").getByRole("switch").getAttribute("aria-checked") === "false" && await row("DeepSeek").getByRole("switch").getAttribute("aria-busy") === null, "after the reply");
        await knob({ __DELAY__: 20 }); await row("DeepSeek").getByRole("switch").click(); await p.waitForTimeout(300); });
      // a method chosen: shown at once, a spinner beside the choice until its reply
      await check(`${theme} method saving`, async () => { await knob({ __DELAY__: 1500 }); await row("Qwen Cloud Token Plan").getByRole("radio", { name: "Count here" }).click(); await p.waitForTimeout(150);
        await shot("Qwen Cloud Token Plan", "method-saving"); ok(await row("Qwen Cloud Token Plan").getByLabel("Saving").count() === 1, "no spinner beside the choice");
        await p.waitForTimeout(1600); await knob({ __DELAY__: 20 }); ok(await row("Qwen Cloud Token Plan").getByLabel("Saving").count() === 0, "the spinner after the reply"); });
      await check(`${theme} local not set up`, async () => { await p.waitForTimeout(100); await shot("Qwen Cloud Token Plan", "local-not-set-up");
        ok((await clean("Qwen Cloud Token Plan")).includes("Not set up"), await said("Qwen Cloud Token Plan")); });
      await check(`${theme} local saving`, async () => { const r = row("Qwen Cloud Token Plan");
        await r.getByLabel("Qwen Cloud Token Plan's allowance").fill("2000000"); await r.getByLabel("Period").selectOption("week"); await r.getByLabel("Resets on").selectOption("3");
        await knob({ __DELAY__: 2000 }); await r.getByRole("button", { name: "Save" }).click(); await p.waitForTimeout(150); await r.getByRole("button", { name: "Saving…" }).click({ force: true }); await p.waitForTimeout(100);
        await shot("Qwen Cloud Token Plan", "local-saving"); ok((await sent("usage_allowance")).length === 1, "a second Save while saving");
        await p.waitForTimeout(2100); await knob({ __DELAY__: 20 }); await shot("Qwen Cloud Token Plan", "local-saved");
        ok((await clean("Qwen Cloud Token Plan")).includes("Counts use through tazuna"), await said("Qwen Cloud Token Plan"));
        const a = (await sent("usage_allowance")).pop(); delete a.req;
        ok(JSON.stringify(a) === JSON.stringify({ op: "usage_allowance", provider: "Qwen Cloud Token Plan", allowance: { amount: 2000000, unit: "tokens", period: "week", reset: 3 } }), JSON.stringify(a)); });
      // Mistral Vibe: counted here, its admin key never shown
      await check(`${theme} vibe`, async () => { await shot("Mistral Vibe", "local-mistral-vibe"); ok(await row("Mistral Vibe").getByRole("radio", { name: "Admin key" }).count() === 0, await clean("Mistral Vibe")); });
      // a console without a key (More providers): never opened, opening, opened with nothing found, the page found, forgotten
      await check(`${theme} console off`, async () => { await p.getByRole("button", { name: /^More providers/ }).click(); await p.getByLabel("Search providers").fill("caffeine"); await p.waitForTimeout(300);
        await shot("Caffeine", "console-untracked"); ok(await row("Caffeine").getByRole("switch").getAttribute("aria-checked") === "false" && (await said("Caffeine")) === "Usage", await said("Caffeine")); });
      await check(`${theme} console not set up`, async () => { await row("Caffeine").getByRole("switch").click(); await p.waitForTimeout(300); await shot("Caffeine", "console-not-set-up");
        const t = await clean("Caffeine"); ok(t.includes("Not set up") && await row("Caffeine").getByRole("button", { name: "Sign in…" }).count() === 1 && await row("Caffeine").getByRole("button", { name: "Forget sign-in" }).count() === 0, t); });
      await check(`${theme} console opening`, async () => { await knob({ __OPEN_DELAY__: 1500 }); await row("Caffeine").getByRole("button", { name: "Sign in…" }).click(); await p.waitForTimeout(150);
        await row("Caffeine").getByRole("button", { name: "Opening…" }).click({ force: true }); await p.waitForTimeout(100); await shot("Caffeine", "console-opening");
        ok((await sent("console_open")).length === 1, "a second Sign in… while opening"); await p.waitForTimeout(2000); await knob({ __OPEN_DELAY__: 0 }); });
      // the user: "Done doesn't work: it goes back to 'not signed in yet'"
      await check(`${theme} console no data`, async () => { await shot("Caffeine", "console-no-usage-data"); const t = await clean("Caffeine");
        ok(t.includes("No usage data found yet") && !/not signed in/i.test(t) && await row("Caffeine").getByRole("button", { name: "Open again" }).count() === 1 && await row("Caffeine").getByRole("button", { name: "Forget sign-in" }).count() === 1, t);
        ok(JSON.stringify((await sent("console_open")).pop()) === JSON.stringify({ provider: "Caffeine", learn: true }), "console_open"); });
      await check(`${theme} console learned`, async () => { await knob({ __VISIT__: { page: "/inference/usage", fields: 2 } }); await row("Caffeine").getByRole("button", { name: "Open again" }).click(); await p.waitForTimeout(800);
        await shot("Caffeine", "console-page-found-after-visit"); ok((await clean("Caffeine")).includes("Found /inference/usage"), await said("Caffeine")); await knob({ __VISIT__: null }); });
      await check(`${theme} console forgetting`, async () => { await knob({ __FORGET_DELAY__: 1500 }); await row("Caffeine").getByRole("button", { name: "Forget sign-in" }).click(); await p.waitForTimeout(150);
        await row("Caffeine").getByRole("button", { name: "Forgetting…" }).click({ force: true }); await p.waitForTimeout(100); await shot("Caffeine", "console-forgetting");
        ok((await sent("console_forget")).length === 1 && await row("Caffeine").getByRole("button", { name: "Open again" }).isDisabled(), "Forget while forgetting, Open again meanwhile");
        await p.waitForTimeout(1800); await knob({ __FORGET_DELAY__: 0 }); await shot("Caffeine", "console-sign-in-forgotten");
        const t = await clean("Caffeine"); ok(t.includes("Signed out of its console.") && await row("Caffeine").getByRole("button", { name: "Sign in…" }).count() === 1 && await row("Caffeine").getByRole("button", { name: "Forget sign-in" }).count() === 0, t); });
      await check(`${theme} refused`, async () => { await row("Caffeine").getByRole("radio", { name: "Count here" }).click(); await p.waitForTimeout(400); await shot("Caffeine", "refused");
        ok((await said("Caffeine")).includes("Not saved: ~/.config/tazuna/usage.json is read-only") && await row("Caffeine").getByRole("radio", { name: "Console" }).getAttribute("aria-checked") === "true", await said("Caffeine")); });
      await p.getByLabel("Search providers").fill(""); await p.getByRole("button", { name: /^More providers/ }).click(); await p.waitForTimeout(200);
      await check(`${theme} none`, async () => { await row("Groq").getByRole("switch").click(); await p.waitForTimeout(300); await row("Groq").getByRole("radio", { name: "None" }).click(); await p.waitForTimeout(300);
        await shot("Groq", "none"); const t = await clean("Groq"); ok(t.includes("No usage API") && await row("Groq").getByRole("button").count() === 0, t); });
      await check(`${theme} track off`, async () => { await row("SubRouter").getByRole("switch").click(); await p.waitForTimeout(300); await shot("SubRouter", "untracked");
        ok((await said("SubRouter")) === "Usage" && await row("SubRouter").getByRole("radio").count() === 0, await said("SubRouter")); });
      // the whole dialog at 1440, with the lines as they now stand
      await step(p, `${theme}-settings-1440-lower`, async () => { await row("Qwen Cloud Token Plan").scrollIntoViewIfNeeded(); });
      await esc(p);
      await check(`${theme} usage-untracked`, async () => { await p.keyboard.press("Control+Shift+U"); await p.waitForTimeout(900);
        const after = await p.getByText("$12.40", { exact: false }).count(); log.push(`${theme} SubRouter's "$12.40" on screen: ${before} tracked, ${after} untracked`); ok(after === 0, `an untracked provider still shows: ${after}`); });
      await esc(p);
      // the status bar on Qwen, whose reading says nothing (its CLI does not show the plan): its word alone, not a bare name
      await step(p, `${theme}-statusbar-qwen`, async () => {
        await p.evaluate(() => { const tid = window.__SENT__.find(([, a]) => a?.tid)?.[1].tid; return window.__TAURI_INTERNALS__.invoke("op", { tid, msg: { op: "model", model: "qwen3.8-max", url: "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", key_env: "QWENCLOUD_TOKEN_PLAN_API_KEY" } }); });
        await p.waitForTimeout(600); const first = (await p.locator("footer[aria-label=Status] button").first().innerText()).trim();
        await p.locator("footer[aria-label=Status]").screenshot({ path: `${OUT}/${theme}-statusbar-qwen-bar.png` });
        log.push(`${theme} status bar on Qwen: ${JSON.stringify(first)}`); ok(first === "Usage", `the bar says ${JSON.stringify(first)}`); });
      if (p.errs.length) log.push(`FAIL ${theme} page errors: ${p.errs.join(" | ")}`);
      await ctx.close();
      // a narrow window: the dialog at its width there, the lines in their states
      const [c2, q] = await ctxOf({ theme, w: 1000, h: 760 });
      await q.evaluate(() => { window.__CLI__ = "no_plan"; });
      await step(q, `${theme}-settings-1000`, async () => { await q.keyboard.press("Control+,"); await q.waitForTimeout(600); await q.getByRole("button", { name: "Providers", exact: true }).click(); await q.waitForTimeout(500); });
      await step(q, `${theme}-settings-1000-lower`, async () => { await q.getByRole("switch", { name: "Track Qwen Cloud Token Plan's usage" }).scrollIntoViewIfNeeded(); });
      await step(q, `${theme}-settings-1000-cli`, async () => { await q.getByRole("radiogroup", { name: "How tazuna reads Qwen Cloud Token Plan's usage" }).getByRole("radio", { name: "CLI" }).click(); await q.waitForTimeout(400);
        const wide = await q.evaluate(() => window.__wide(document.querySelector("[role=dialog] .overflow-auto"))); ok(wide <= 0, `the page is ${wide} px wider than the dialog`); });
      await c2.close();
    }
    // the usage page with large values: every figure's caption whole (it was "$1,045.98 at API prices, not …"), at 1000 and 1440
    for (const theme of ["dark", "light"]) for (const w of [1000, 1440]) {
      const [ctx, p] = await ctxOf({ theme, w, h: 900, extra: "window.__BIG__ = true" });
      await step(p, `${theme}-usage-big-${w}`, async () => { await p.keyboard.press("Control+Shift+U"); await p.waitForTimeout(1200);
        const strip = p.getByRole("dialog", { name: "Usage" }).locator(".grid-cols-3").first(); await strip.scrollIntoViewIfNeeded(); await p.waitForTimeout(200);
        await strip.screenshot({ path: `${OUT}/${theme}-usage-figures-${w}.png` });
        const fig = await strip.evaluate((g) => [...g.children].map((f) => { const r = f.getBoundingClientRect();
          return { text: f.innerText.replace(/\s+/g, " "), cut: [...f.querySelectorAll("span")].some((s) => s.scrollWidth > s.clientWidth + 1 || s.getBoundingClientRect().right > r.right + 0.5 || getComputedStyle(s).textOverflow === "ellipsis") }; }));
        log.push(`${theme} ${w} figures: ${JSON.stringify(fig)}`);
        ok(fig.length === 3 && fig.every((f) => !f.cut) && /\$\d{2},\d{3}/.test(fig[0].text) && /at API prices/.test(fig[1].text) && /not billed/.test(fig[1].text) && / B tokens/.test(fig[2].text), JSON.stringify(fig)); });
      await ctx.close();
    }
    if (process.env.ONLY === "sources") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }

  // design review 14 (ONLY=r14: these alone): a row's menu (PopMenu) by pointer and keyboard, focus back after Esc; the
  // header's "Open in" (its editors under a rule); best-of's check rows by Space; a retry's countdown with Stop and Change
  // model, the live status above a message the core holds (`queued`) and kept in place when one comes; the picker's
  // Current row; an undone turn's card
  // design review 14's build (mockups/v14.html, the user's picks S1-a, S2-a, the terminal on paper in light; ONLY=v14): the
  // header's folder with its branch and its one menu (Open in folded into it), the branch dropped first in a short header, a
  // plain chat's header with nothing extra, a project row's path from ~ on hover; the work panel's tabs (Work, Terminal),
  // the terminal idle, running (Stop, the tab's spinner, the Work tab's dot), two sessions, all closed; the PTY asked for
  // in the project's folder, its size after the panel's width, Ctrl-C from Stop, a close; the in-page audit on each. At
  // 1440 x 900 (the panel beside) and 1100 x 750 (over the conversation), light and dark
  if (!process.env.ONLY || process.env.ONLY === "v14") {
    const ok = (c, what) => { if (!c) throw new Error(what); };
    const AUDIT = require("./audit.cjs");
    // (left out: the shimmering words, drawn by a background through their transparent text, and a colour-mix() ground the
    // audit reads as fractions: both the conversation's, measured elsewhere)
    const audit = async (p, name) => { const a = await p.evaluate(AUDIT);
      const contrast = Object.fromEntries(Object.entries(a.contrast).filter(([k]) => !k.startsWith("rgba(0, 0, 0, 0)") && !/ on rgb\(0\.\d/.test(k)));
      if (Object.keys(contrast).length || a.clipped.length || a.overflowX) log.push(`FAIL ${name} audit: ${JSON.stringify({ contrast, clipped: a.clipped, overflowX: a.overflowX })}`); };
    const stopBtn = (p) => p.locator("button[title='Stop (Ctrl+C)']");
    const ptab = (p, n) => (n ? p.getByRole("tablist", { name: "The work panel shows" }).getByRole("tab", { name: n }) : p.getByRole("tablist", { name: "The work panel shows" }).getByRole("tab"));
    const stabs = (p) => p.getByRole("tablist", { name: "Terminals" }).getByRole("tab");
    const inTerm = (p) => p.evaluate(() => !!document.activeElement?.closest(".xterm"));
    // the chosen session's ×, by its place (the window's tooltip takes a hovered element's title away)
    const closeX = (p) => p.locator("[role=tablist][aria-label=Terminals] span:has(> [role=tab][aria-selected=true]) > button[aria-hidden=true]");
    const sent = (p, cmd) => p.evaluate((c) => window.__SENT__.filter(([x]) => x === c).map(([, a]) => a), cmd);
    const RUN = "npm test\n\n\x1b[90m> api-gateway@1.4.0 test\n> vitest run\x1b[0m\n\n \x1b[32m✓\x1b[0m tests/retry.test.ts \x1b[90m(6 tests) 41ms\x1b[0m\n \x1b[32m✓\x1b[0m tests/limits.test.ts \x1b[90m(4 tests) 18ms\x1b[0m\n \x1b[31m✗\x1b[0m tests/proxy.test.ts \x1b[90m(3 tests | 1 failed)\x1b[0m\n   \x1b[31mAssertionError: expected 502 to be 504\x1b[0m\n";
    const DEV = "npm run dev\n\n\x1b[90m> api-gateway@1.4.0 dev\n> vite\x1b[0m\n\n  \x1b[1;32mVITE\x1b[0m \x1b[32mv7.3.8\x1b[0m  \x1b[90mready in\x1b[0m \x1b[1m312\x1b[0m \x1b[90mms\x1b[0m\n\n  \x1b[32m➜\x1b[0m  \x1b[1mLocal\x1b[0m:   \x1b[36mhttp://localhost:5173/\x1b[0m\n  \x1b[32m➜\x1b[0m  \x1b[90mNetwork: use --host to expose\x1b[0m\n";
    const APPS = `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T); T.invoke = async (c, a) => c === "open_in" ? (a?.app ? [] : ["files", "terminal", "vscode", "zed"]) : inv(c, a); })();`;
    for (const theme of ["light", "dark"]) for (const [w, h] of [[1440, 900], [1100, 750]]) {
      const T = `v14-${theme}-${w}`, [ctx, p] = await ctxOf({ theme, w, h, mac: true, extra: APPS });
      const place = () => p.locator("main > header button[aria-haspopup=menu][title^='~']");
      await step(p, `${T}-head`, async () => {
        await open(p, "Fix the flaky retry test");
        await p.waitForTimeout(300);
        const t = await place().innerText();
        ok(/api-gateway/.test(t) && /fix\/retry-backoff/.test(t), `the header's place: ${t}`);
        ok(await place().getAttribute("title") === "~/api-gateway", `its tooltip: ${await place().getAttribute("title")}`);
        ok(!(await p.locator("main > header button").filter({ hasText: /^Open in/ }).count()), "the header still has its own Open in");
        await audit(p, `${T}-head`);
      });
      await step(p, `${T}-head-menu`, async () => {
        await place().click(); await p.waitForTimeout(250);
        const items = await p.getByRole("menu").locator("[role=menuitem], [role=separator], div.font-mono").evaluateAll((es) => es.map((e) => e.getAttribute("role") === "separator" ? "|" : e.textContent));
        ok(/^~\/api-gateway,\|,Open terminal here,Open conversation in CLI,Open in (Finder|the file manager|File manager),Copy path,\|,Add folder…,\|,Instructions and tools,\|,Open in VS Code,Open in Zed,Open in Terminal$/.test(items.join(",")), `the folder's menu: ${items}`);
        await audit(p, `${T}-head-menu`);
      });
      await esc(p);
      if (w === 1440) await step(p, `${T}-tooltip`, async () => {
        const row = side(p).locator("button[title^='~']").first();
        ok(await row.getAttribute("title") === "~/api-gateway", `the project row's tooltip: ${await row.getAttribute("title")}`);
        await row.hover(); await p.mouse.move(5, 5); await row.hover({ position: { x: 30, y: 10 } }); await p.waitForTimeout(900);
        const tip = await p.evaluate(() => document.querySelector(".tz-tip")?.textContent ?? "");
        ok(tip === "~/api-gateway", `the tooltip: "${tip}"`);
      });
      await p.mouse.move(w / 2, h / 2);
      await step(p, `${T}-panel-work`, async () => {
        await p.locator("main > header button[data-panel=true]").click(); await p.waitForTimeout(500);
        const tabs = await ptab(p).allInnerTexts();
        ok(tabs.join(",") === "Work,Terminal,Browser,Subagents", `the panel's tabs: ${tabs}`);
        ok(await p.locator(`#${await ptab(p, "Work").getAttribute("aria-controls")}[role=tabpanel]`).count() === 1, "the Work tab controls no panel");
        ok(!(await sent(p, "pty_open")).length, "a shell started before the Terminal tab opened");
        await audit(p, `${T}-panel-work`);
      });
      await step(p, `${T}-term-idle`, async () => {
        await ptab(p, /^Terminal/).click(); await p.waitForTimeout(900);
        const opened = await sent(p, "pty_open");
        ok(opened.length === 1 && opened[0].cwd === "/Users/x/api-gateway", `pty_open: ${JSON.stringify(opened)}`);
        ok((await p.locator(".xterm-rows").innerText()).includes("api-gateway fix/retry-backoff %"), "no prompt in the terminal");
        ok((await stabs(p).allInnerTexts()).join(",") === "api-gateway", `the sessions: ${await stabs(p).allInnerTexts()}`);
        ok(await inTerm(p), "the Terminal tab pressed: the keyboard is not in the terminal");
        await audit(p, `${T}-term-idle`);
      });
      await step(p, `${T}-term-running`, async () => {
        await p.evaluate((s) => { const [id] = window.__TERM__.ids(); window.__TERM__.out(id, s); window.__TERM__.busy(id, "node"); }, RUN); await p.waitForTimeout(400);
        ok((await stabs(p).allInnerTexts()).join(",") === "node", `the running tab: ${await stabs(p).allInnerTexts()}`);
        ok(await stopBtn(p).count() === 1, "no Stop while it runs");
        ok((await sent(p, "pty_ack")).length > 0, "nothing drawn was acknowledged");
        await audit(p, `${T}-term-running`);
      });
      await step(p, `${T}-term-dot`, async () => {
        await ptab(p, "Work").click(); await p.waitForTimeout(300);
        ok(await p.locator("[role=tab] span[title='A command is running']").count() === 1, "no dot on Terminal while a command runs");
      });
      await step(p, `${T}-term-stopped`, async () => {
        await ptab(p, /^Terminal/).click(); await p.waitForTimeout(500);
        await stopBtn(p).click(); await p.waitForTimeout(300);
        ok((await sent(p, "pty_interrupt")).length === 1, "Stop sent no interrupt");
        ok(!(await stopBtn(p).count()), "Stop stayed after the command ended");
        // input its program does not read is refused: said, not dropped silently
        await p.evaluate(() => { window.__TERM__.refuse = true; });
        await p.locator(".xterm-helper-textarea").focus(); await p.keyboard.type("a"); await p.waitForTimeout(300);
        ok((await p.getByText("Input dropped: the program in this terminal isn't reading it").count()) === 1, "refused input was not said");
        await p.evaluate(() => { window.__TERM__.refuse = false; });
        // the panel's width: the PTY's size follows (its edge by the keyboard, 64 px wider)
        const before = (await sent(p, "pty_resize")).at(-1)?.cols ?? 0;
        const edge = p.getByRole("separator", { name: "Width of the work panel" });
        await edge.focus(); await p.keyboard.press("Shift+ArrowLeft"); await p.waitForTimeout(500);
        const after = (await sent(p, "pty_resize")).at(-1)?.cols ?? 0;
        ok(after > before, `the PTY's columns after a wider panel: ${before} to ${after}`);
        await edge.focus(); await p.keyboard.press("Enter"); await p.waitForTimeout(400);
      });
      await step(p, `${T}-term-two`, async () => {
        await p.getByRole("button", { name: "New terminal" }).click(); await p.waitForTimeout(700);
        await p.evaluate((s) => { const ids = window.__TERM__.ids(), id = ids[ids.length - 1]; window.__TERM__.out(id, s); window.__TERM__.busy(id, "node"); }, DEV); await p.waitForTimeout(400);
        ok((await stabs(p).allInnerTexts()).join(",") === "api-gateway,node", `two sessions: ${await stabs(p).allInnerTexts()}`);
        await audit(p, `${T}-term-two`);
        // each keeps the number it started with: the second, idle, is "2"
        await p.evaluate(() => { const ids = window.__TERM__.ids(); window.__TERM__.busy(ids[ids.length - 1], ""); }); await p.waitForTimeout(200);
        ok((await stabs(p).allInnerTexts()).join(",") === "api-gateway,api-gateway 2", `numbered: ${await stabs(p).allInnerTexts()}`);
        await p.evaluate(() => { const ids = window.__TERM__.ids(); window.__TERM__.busy(ids[ids.length - 1], "node"); }); await p.waitForTimeout(200);
      });
      await step(p, `${T}-term-confirm`, async () => {
        // closing one that runs a command asks first; Esc takes the question back
        const kills = (await sent(p, "pty_kill")).length;
        await closeX(p).click(); await p.waitForTimeout(250);
        // (the question is read whole: the other's name gives way, down to its icon in a narrow panel)
        ok((await stabs(p).allTextContents()).join(",") === "api-gateway,Stop and close?" && (await sent(p, "pty_kill")).length === kills, `the question: ${await stabs(p).allTextContents()}`);
        await p.screenshot({ path: `${OUT}/${T}-term-confirm-asked.png` });
        await stabs(p).nth(1).focus(); await p.keyboard.press("Escape"); await p.waitForTimeout(200);
        ok((await stabs(p).allInnerTexts()).join(",") === "api-gateway,node", `after Esc: ${await stabs(p).allInnerTexts()}`);
      });
      await step(p, `${T}-term-keys`, async () => {
        // the sessions: the arrows move and choose, the focus stays on the tabs
        await stabs(p).nth(1).focus(); await p.keyboard.press("ArrowLeft"); await p.waitForTimeout(200);
        const chosen = await stabs(p).evaluateAll((ts) => ts.map((t) => `${t.textContent}:${t.getAttribute("aria-selected")}:${t.tabIndex}`).join(","));
        ok(chosen === "api-gateway:true:0,node:false:-1", `after ArrowLeft: ${chosen}`);
        ok(await p.evaluate(() => document.activeElement?.getAttribute("role")) === "tab", "the focus left the tabs");
        ok(await p.locator(`#tz-term-panel[role=tabpanel][aria-labelledby="${await stabs(p).first().getAttribute("id")}"]`).count() === 1, "the session's panel is not labelled by its tab");
        await p.keyboard.press("End"); await p.waitForTimeout(200);
        // the panel's tabs: by the arrows, and Terminal reached that way leaves the keyboard on the tabs
        await ptab(p, /^Terminal/).focus(); await p.keyboard.press("ArrowLeft"); await p.waitForTimeout(250);
        ok(await ptab(p, "Work").getAttribute("aria-selected") === "true", "ArrowLeft did not choose Work");
        await p.keyboard.press("ArrowRight"); await p.waitForTimeout(400);
        ok(await ptab(p, /^Terminal/).getAttribute("aria-selected") === "true" && !(await inTerm(p)), "Terminal by the arrows: not chosen, or it took the keyboard");
        // F6 leaves the terminal for its session tab
        await p.locator(".xterm-helper-textarea").focus(); await p.keyboard.press("F6"); await p.waitForTimeout(150);
        ok(await p.evaluate(() => document.activeElement?.getAttribute("role") === "tab" && document.activeElement?.closest("[aria-label=Terminals]") != null), "F6 did not leave the terminal");
      });
      await step(p, `${T}-term-exit`, async () => {
        // (typed at it: one over before anything was typed stays and says why, review/work.cjs)
        await p.locator(".xterm-helper-textarea").last().focus(); await p.keyboard.type("exit");
        await p.evaluate(() => { const ids = window.__TERM__.ids(); window.__TERM__.exit(ids[ids.length - 1]); }); await p.waitForTimeout(300);
        ok((await stabs(p).allInnerTexts()).join(",") === "api-gateway", `after a shell ended: ${await stabs(p).allInnerTexts()}`);
      });
      await step(p, `${T}-term-empty`, async () => {
        // the chosen one closed by ⌘⌫ on its tab, a Mac's Delete (Backspace alone closes nothing)
        await stabs(p).first().focus(); await p.keyboard.press("Backspace"); await p.waitForTimeout(200);
        ok(await stabs(p).count() === 1, "Backspace closed a session");
        await p.keyboard.press("Meta+Backspace"); await p.waitForTimeout(300);
        ok((await sent(p, "pty_kill")).length === 1, `pty_kill: ${JSON.stringify(await sent(p, "pty_kill"))}`);
        // ⌘W (the menu's close) with the keyboard on a session's tab: the session, not the window (the mock keeps both of
        // StrictMode's listeners, so the close may be sent twice)
        await p.getByRole("button", { name: "New terminal" }).last().click(); await p.waitForTimeout(600);
        await stabs(p).first().focus();
        await p.evaluate(() => window.__TAURI_INTERNALS__.emit("menu", "close")); await p.waitForTimeout(300);
        ok(!(await stabs(p).count()) && (await sent(p, "pty_kill")).length >= 2 && !(await sent(p, "plugin:window|close")).length, "⌘W on the session's tab closed the window, or no session");
        ok((await p.locator("#tz-panel-term").filter({ hasText: "No terminal open" }).count()) > 0, "no empty state");
      });
      await step(p, `${T}-term-failed`, async () => {
        await p.evaluate(() => { window.__TERM__.fail = "not a folder: /Users/x/api-gateway"; });
        await p.getByRole("button", { name: "New terminal" }).last().click(); await p.waitForTimeout(500);
        ok((await p.locator("#tz-panel-term").filter({ hasText: "Could not start a terminal: not a folder: /Users/x/api-gateway" }).count()) > 0, "the failure is not said");
        await audit(p, `${T}-term-failed`);
      });
      await step(p, `${T}-term-kept`, async () => {
        await p.getByRole("button", { name: "New terminal" }).last().click(); await p.waitForTimeout(600);
        const kills = (await sent(p, "pty_kill")).length;
        await closeX(p).click(); await p.waitForTimeout(250);
        ok((await sent(p, "pty_kill")).length === kills + 1, "the × closed nothing");
        await p.getByRole("button", { name: "New terminal" }).last().click(); await p.waitForTimeout(600);
        const n = (await sent(p, "pty_open")).length;
        // another conversation in the same folder: the same sessions, nothing new, the keyboard where it was. Over the
        // conversation (1100) the panel shuts with the click on the sidebar, and its switch opens it on Work
        await p.locator("[data-composer] textarea").first().focus();
        await open(p, "Bump the TLS library"); await p.waitForTimeout(500);
        if (w < 1372) {
          await p.locator("main > header button[data-panel=true]").click(); await p.waitForTimeout(400);
          ok(await ptab(p, "Work").getAttribute("aria-selected") === "true", "the panel's switch did not open it on Work");
          await ptab(p, /^Terminal/).click(); await p.waitForTimeout(400);
        } else ok(!(await inTerm(p)), "the terminal took the keyboard on a switch");
        ok((await stabs(p).allInnerTexts()).join(",") === "api-gateway", `the folder's sessions in its other conversation: ${await stabs(p).allInnerTexts()}`);
        ok((await sent(p, "pty_open")).length === n, "a shell started on a switch");
      });
      await step(p, `${T}-term-elsewhere`, async () => {
        // a conversation in another place (a plain chat, home): none of the project's sessions, and none started; the
        // project's open one is counted there, quietly
        const n = (await sent(p, "pty_open")).length;
        await p.evaluate(() => { const ids = window.__TERM__.ids(); window.__TERM__.busy(ids[ids.length - 1], "node"); }); await p.waitForTimeout(200);
        await open(p, "Names for a grey cat"); await p.waitForTimeout(500);
        if (w < 1372) { await p.locator("main > header button[data-panel=true]").click(); await p.waitForTimeout(400); }
        else {
          ok(!(await stabs(p).count()) && (await p.locator("#tz-panel-term").filter({ hasText: "No terminal open" }).count()) > 0, "another folder shows this one's sessions");
          ok((await p.locator("#tz-panel-term").filter({ hasText: "1 open in another folder" }).count()) > 0, "the project's terminal is not counted");
        }
        ok((await sent(p, "pty_open")).length === n && !(await inTerm(p)), "a shell started or took the keyboard in another folder");
        ok(!(await place().count()), "a plain chat's header has the folder's button");
        ok((await p.locator("main > header").innerText()).startsWith("Chat"), `the plain chat's header: ${await p.locator("main > header").innerText()}`);
      });
      await step(p, `${T}-plain`, async () => {
        await ptab(p, "Work").click(); await p.waitForTimeout(200);
        await audit(p, `${T}-plain`);
      });
      await ctx.close();
    }
    // on Windows and Linux the shell's keys win in the terminal (Ctrl+K is the shell's kill-line, not the palette); F6 leaves
    // it, and then the window's Ctrl+K opens the palette
    {
      const T = "v14-light-1440-linux", [ctx, p] = await ctxOf({ theme: "light", w: 1440, h: 900, extra: APPS });
      await step(p, `${T}-term-keys`, async () => {
        await open(p, "Fix the flaky retry test");
        await p.locator("main > header button[data-panel=true]").click(); await p.waitForTimeout(400);
        await ptab(p, /^Terminal/).click(); await p.waitForTimeout(800);
        ok(await inTerm(p), "the Terminal tab pressed: the keyboard is not in the terminal");
        await p.keyboard.press("Control+k"); await p.waitForTimeout(300);
        ok(!(await p.getByRole("dialog", { name: "Commands" }).count()), "Ctrl+K in the terminal opened the palette");
        ok((await sent(p, "pty_write")).some((a) => a.data === "\x0b"), "Ctrl+K did not reach the shell");
        await p.keyboard.press("F6"); await p.waitForTimeout(150);
        await p.keyboard.press("Control+k"); await p.waitForTimeout(400);
        ok(await p.getByRole("dialog", { name: "Commands" }).count() === 1, "out of the terminal by F6, Ctrl+K does not open the palette");
        await esc(p);
        // Delete on a tab closes it
        await stabs(p).first().focus(); await p.keyboard.press("Delete"); await p.waitForTimeout(300);
        ok((await sent(p, "pty_kill")).length === 1, "Delete on a tab closed nothing");
      });
      await ctx.close();
    }
    // on Windows, whose console does not say what runs: Stop always, and every close asks first
    {
      const T = "v14-light-1440-windows", [ctx, p] = await ctxOf({ theme: "light", w: 1440, h: 900, win: true, extra: APPS });
      await step(p, `${T}-term-close`, async () => {
        await open(p, "Fix the flaky retry test");
        await p.locator("main > header button[data-panel=true]").click(); await p.waitForTimeout(400);
        await ptab(p, /^Terminal/).click(); await p.waitForTimeout(800);
        ok(await stopBtn(p).count() === 1, "no Stop on Windows");
        await closeX(p).click(); await p.waitForTimeout(250);
        ok((await stabs(p).allInnerTexts()).join(",") === "Close this terminal?" && !(await sent(p, "pty_kill")).length, `the question: ${await stabs(p).allInnerTexts()}`);
        await p.screenshot({ path: `${OUT}/${T}-term-close-asked.png` });
        await closeX(p).click(); await p.waitForTimeout(250);
        ok((await sent(p, "pty_kill")).length === 1 && !(await stabs(p).count()), "the second × closed nothing");
      });
      await ctx.close();
    }
    // the UI's face: Geist on Windows, with a medium and a semibold of its own (Segoe UI has no medium); elsewhere the
    // system's, and Geist is never loaded. Answers in Sans and a plugin's own --font-ui follow
    for (const [os, agent] of [["windows", { win: true }], ["mac", { mac: true }], ["linux", {}]]) {
      const [ctx, p] = await ctxOf({ theme: "light", w: 1280, h: 800, ...agent });
      await step(p, `v14-ui-font-${os}`, async () => {
        const r = await p.evaluate(async () => {
          await document.fonts.ready;
          const root = document.documentElement, probe = document.createElement("div"), first = (e) => getComputedStyle(e).fontFamily.split(",")[0].replace(/"/g, "");
          probe.className = "prose-answer"; document.body.append(probe);
          const width = (w) => { const s = document.createElement("span"); s.style.cssText = `font:${w} 40px var(--font-ui);position:absolute`; s.textContent = "Hamburgefonts 0123"; document.body.append(s); const x = s.getBoundingClientRect().width; s.remove(); return x; };
          const out = { body: first(document.body), button: first(document.querySelector("aside button")), widths: [400, 500, 600].map(width), geist: [...document.fonts].filter((f) => f.family.replace(/"/g, "") === "Geist").map((f) => f.status).join() };
          root.classList.add("prose-sans"); out.sans = first(probe); root.classList.remove("prose-sans");
          root.style.setProperty("--font-ui", "Georgia"); out.plugin = first(document.body); root.style.removeProperty("--font-ui"); probe.remove();
          return out;
        });
        const face = os === "windows" ? "Geist" : "-apple-system";
        ok(r.body === face && r.button === face && r.sans === face && r.plugin === "Georgia", `the UI's face: ${JSON.stringify(r)}`);
        ok(r.geist === (os === "windows" ? "loaded" : "unloaded"), `Geist: ${JSON.stringify(r)}`);
        if (os === "windows") ok(r.widths[0] < r.widths[1] && r.widths[1] < r.widths[2], `its weights: ${JSON.stringify(r)}`);
      });
      await ctx.close();
    }
    // a short header drops the branch first (the folder's name would be cut): beside the widest panel
    for (const theme of ["light", "dark"]) {
      // each conversation's last view, to send one of them again changed (by its session's id)
      const LAST = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); window.__views = {}; T.emit = (e, p) => { if (p?.msg?.type === "view") window.__views[p.tid] = p; return emit(e, p); };
        window.__again = (sid, f) => { const { tid, msg } = Object.values(window.__views).find((v) => v.msg.session_id === sid); T.view(tid, f({ ...msg, from: 0 })); }; })();`;
      const T = `v14-${theme}-1440`, [ctx, p] = await ctxOf({ theme, w: 1440, h: 900, mac: true, extra: APPS + LAST + ';localStorage.setItem("tazuna.panel-width", "548");' });
      await step(p, `${T}-head-narrow`, async () => {
        await open(p, "Fix the flaky retry test");
        await p.locator("main > header button[data-panel=true]").click(); await p.waitForTimeout(600);
        const chip = p.locator("main > header button[aria-haspopup=menu] span.rounded-full"), name = p.locator("main > header button[aria-haspopup=menu] > span.truncate");
        ok(await chip.count() === 1 && (await chip.isVisible()) === !SHEET, "the branch stayed in a short header (on one ground it is as wide as the window: it has room)");
        ok(await name.evaluate((e) => e.scrollWidth <= e.clientWidth), "the folder's name is cut");
        await p.screenshot({ path: `${OUT}/${T}-head-narrow-panel.png` });
        await p.locator("main > header button[data-panel=true]").click(); await p.waitForTimeout(600);
        ok(await chip.isVisible(), "the branch did not come back with the room");
        // a new title (no resize): measured again, the branch stays where the name still fits
        await p.evaluate(() => window.__again("p1", (v) => ({ ...v, blocks: v.blocks.map((b, i) => (i === 0 ? { ...b, text: "Make the flaky retry test wait on the fake clock instead of a real sleep, then run the suite ten times" } : b)) })));
        ok((await p.locator("main > header h1").innerText()).startsWith("Make the flaky"), `the title did not change: ${await p.locator("main > header h1").innerText()}`);
        await p.waitForTimeout(300);
        ok(await chip.isVisible() && await name.evaluate((e) => e.scrollWidth <= e.clientWidth), "the branch went with a longer title");
      });
      await ctx.close();
    }
    if (process.env.ONLY === "v14") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  // design review 15 (mockups/v15.html: S1 a, S2 a, S3 b, S4 a): claude's subagents in "The upload e2e test fails about one
  // run in five on CI" (review/mock.js s15): the pill over the box with the latest batch and its popover, the Subagents tab
  // (beside Work and Terminal, its live dot) with its list and each state's detail (running with its grouped trail, done with
  // its trail and slip unfolded, failed, stopped by you), the rows in the transcript (in front in the reply's steps, in the
  // background in a card under the answer, "2 subagents ended" before claude goes on), the full transcript's sheet, the
  // panel at 300 px and over the conversation; light and dark, 1440 and 1100. Nothing of it loads before a subagent shows.
  // ONLY=v15: these alone
  if (!process.env.ONLY || process.env.ONLY === "v15") {
    const ok = (c, what) => { if (!c) throw new Error(what); };
    const AUDIT = require("./audit.cjs");
    const audit = async (p, name) => { const a = await p.evaluate(AUDIT);
      const contrast = Object.fromEntries(Object.entries(a.contrast).filter(([k]) => !k.startsWith("rgba(0, 0, 0, 0)") && !/ on rgb\(0\.\d/.test(k)));
      if (Object.keys(contrast).length || a.clipped.length || a.overflowX) log.push(`FAIL ${name} audit: ${JSON.stringify({ contrast, clipped: a.clipped, overflowX: a.overflowX })}`); };
    const ptab = (p, n) => (n ? p.getByRole("tablist", { name: "The work panel shows" }).getByRole("tab", { name: n }) : p.getByRole("tablist", { name: "The work panel shows" }).getByRole("tab"));
    const pill = (p) => p.locator("button[aria-haspopup=dialog][aria-expanded]").filter({ hasText: /running|done|failed|stopped/ });
    const panel = (p) => p.locator("#tz-panel-subs");
    const moment = (p, m) => p.evaluate((x) => window.__SUBS__.moment(x), m).then(() => p.waitForTimeout(400));
    const noDots = async (p, where) => { const t = await where.innerText(); ok(!t.includes("·"), `a middle dot: ${t.slice(0, 200)}`); };
    // the subagents' own checks (Subagents.tsx demo, fromView.ts demoView, tazuna.ts demoSeq: the lists' merges)
    for (const [file, fn] of [["components/Subagents.tsx", "demo"], ["lib/fromView.ts", "demoView"], ["lib/tazuna.ts", "demoSeq"]]) {
      try { require("child_process").execFileSync("npx", ["tsx", "-e", `import("./src/${file}").then((m) => m.${fn}())`], { cwd: path.join(__dirname, ".."), stdio: "pipe" }); log.push(`ok v15-check-${fn}`); }
      catch (e) { log.push(`FAIL v15-check-${fn}: ${String(e.stderr || e).split("\n").find((l) => /Error/.test(l)) ?? e}`); }
    }
    for (const theme of ["light", "dark"]) for (const [w, h] of [[1440, 900], [1100, 750]]) {
      const T = `v15-${theme}-${w}`, [ctx, p] = await ctxOf({ theme, w, h, mac: true, extra: `localStorage.setItem("tazuna.panel-width", "440");` });
      const asked = []; p.on("request", (r) => { if (/Subagents/.test(r.url())) asked.push(r.url()); });
      // footprint: another conversation, its panel's tabs, nothing of the subagents' code loads
      await step(p, `${T}-none-loaded`, async () => {
        await open(p, "Fix the flaky retry test");
        await p.locator("main > header button[data-panel=true]").click(); await p.waitForTimeout(500);
        ok((await ptab(p).allInnerTexts()).join(",") === "Work,Terminal,Browser,Subagents", `the panel's tabs: ${await ptab(p).allInnerTexts()}`);
        ok(!asked.length, `the subagents' code loaded with no subagent: ${asked}`);
        if (w === 1100) await p.locator("main > header button[data-panel=true]").click(); else await p.locator("main > header button[data-panel=true]").click();
        await p.waitForTimeout(300);
      });
      await step(p, `${T}-moment-bg`, async () => {
        await open(p, "The upload e2e test fails"); await moment(p, "bg");
        // with a side chat in front the subagents are offered all the same: it is put aside, not ended, and comes back
        if (w === 1440) {
          await p.locator("main > header button[aria-label='Side chat']").click(); await p.waitForTimeout(500);
          ok(await p.locator("main [data-msg] button").filter({ hasText: /^(Watch|Open)$/ }).count(), "no Watch or Open with a side chat open");
          await pill(p).click(); await p.waitForTimeout(250); await p.getByRole("button", { name: /All subagents/ }).click(); await p.waitForTimeout(500);
          ok(await panel(p).count() === 1 && !(await p.locator("aside[aria-label='Side chat']").count()), "All subagents did not take the side chat's place");
          await p.locator("main > header button[aria-label^='Side chat']").click(); await p.waitForTimeout(500);
          ok(await p.locator("aside[aria-label='Side chat']").count() === 1, "the side chat did not come back");
          await sideShut(p); await p.locator("main > header button[data-panel=true]").click(); await p.waitForTimeout(400);
        }
        ok(asked.length > 0, "the subagents' code did not load with them");
        const t = await pill(p).innerText();
        // the latest batch only: the earlier turn's "Find the upload tests" is not in it
        ok(/2 running/.test(t) && /Reading upload\.e2e\.ts/.test(t) && /2 done/.test(t) && /1 failed/.test(t), `the pill: ${t}`);
        ok(!(await p.getByText("Subagent in the background").count()), "the old background row is still there");
        const card = p.locator("[data-msg] .rounded-lg.border.bg-card").filter({ hasText: "Run the e2e suite" });
        ok(await card.count() === 1 && /Watch/.test(await card.innerText()), "the background card under the answer");
        await audit(p, `${T}-moment-bg`);
      });
      // on one ground, wide: Work opens, the figures fold into it and the subagents' pill takes the card's place, in one glide
      // (the pill came at once: the conversation went 40 px up and down again, 2027-01-01)
      if (!SHEET && w === 1440) await step(p, `${T}-fold`, async () => { const bad = []; await p.setViewportSize({ width: 1720, height: 900 }); await p.waitForTimeout(500);
        for (const way of ["open", "shut"]) { const at = await p.evaluate(async () => { const m = [...document.querySelectorAll("[data-msg]")].pop(), out = [], t0 = performance.now(), read = () => out.push(Math.round(m.getBoundingClientRect().top * 10) / 10);
            read(); document.querySelector("main > header button[data-panel=true]").click(); while (performance.now() - t0 < 420) { await new Promise((r) => requestAnimationFrame(r)); read(); } return out; });
          // (no figures at this conversation's box: the pill's row alone, 40 px)
          const d = at.slice(1).map((y, i) => y - at[i]), way1 = Math.sign(at.at(-1) - at[0]), most = Math.max(...d.map(Math.abs)); log.push(`${T} fold, ${way}: ${at[0]} to ${at.at(-1)}, largest step ${most}`);
          if (Math.abs(at.at(-1) - at[0]) > 41 || d.some((x) => x * way1 < -1) || most > 32) bad.push(`${way}: ${at.join(" ")}`); }
        await p.setViewportSize({ width: w, height: 900 }); await p.waitForTimeout(400); ok(!bad.length, `the conversation jumps as Work goes ${bad.join("; ")}`); });
      await step(p, `${T}-pop`, async () => {
        await pill(p).click(); await p.waitForTimeout(300);
        const pop = p.getByRole("dialog", { name: "Subagents since your last message" });
        const rows = await pop.getByRole("button", { name: /./ }).filter({ has: p.locator(".tz-av") }).count();
        ok(rows === 5, `the popover's rows: ${rows}`);
        ok(/All subagents\s*6/.test(await pop.innerText()), `its footer: ${await pop.innerText()}`);
        await noDots(p, pop);
        await audit(p, `${T}-pop`);
      });
      await step(p, `${T}-tab-list`, async () => {
        await p.getByRole("button", { name: /All subagents/ }).click(); await p.waitForTimeout(500);
        const t = await panel(p).innerText();
        ok(/^Running\s*2/.test(t) && /Ended\s*4/.test(t), `the groups: ${t.slice(0, 80)}`);
        ok(t.includes("Find the upload tests"), "the whole history is not in the tab");
        await noDots(p, panel(p));
        await audit(p, `${T}-tab-list`);
      });
      // Stop from the keyboard is Stop: the row's own button is beside it, so Enter on Stop never opens the detail
      await step(p, `${T}-keyboard-stop`, async () => {
        const stop = panel(p).getByRole("button", { name: "Stop" }).first();
        await stop.focus(); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
        const sent = await p.evaluate(() => window.__SENT__.filter(([c, m]) => c === "op" && m.op === "task_stop").map(([, m]) => m.task));
        ok(sent.join() === "rev", `the keyboard's Stop: ${sent}`);
        ok(/^Running\s*2/.test(await panel(p).innerText()), "Enter on Stop opened the detail");
        ok(!(await panel(p).locator("[role=button] button, button button").count()), "a button inside a button");
      });
      await step(p, `${T}-detail-running`, async () => {
        await panel(p).getByRole("button").filter({ hasText: "Run the e2e suite" }).first().click(); await p.waitForTimeout(400);
        const t = await panel(p).innerText();
        // S3 b: steps of one tool in a row are one ("Read 2 files" with their names under it), the order kept, the live one last
        ok(/Read 2 files\s*package\.json, playwright\.config\.ts\s*0:03/.test(t) && /Ran 3 commands/.test(t) && /Working/.test(t) && /9 tools so far/.test(t), `the trail: ${t.slice(0, 600)}`);
        ok(await panel(p).getByRole("button", { name: "Stop" }).count() === 1, "no Stop while it runs");
        await audit(p, `${T}-detail-running`);
      });
      await step(p, `${T}-detail-running-slip`, async () => {
        await panel(p).locator("button[title^='Counted from its transcript']").click(); await p.waitForTimeout(300);
        const t = await panel(p).innerText();
        ok(/about \$0\.54/.test(t) && /so far/i.test(t) && /From its transcript, at list prices\./.test(t) && /On your Claude plan/.test(t), `the slip: ${t.slice(-400)}`);
      });
      await step(p, `${T}-detail-stopping`, async () => {
        await p.evaluate(() => { window.__SUBS__.slowStop = true; });
        await panel(p).getByRole("button", { name: "Stop", exact: true }).click(); await p.waitForTimeout(400);
        const b = panel(p).getByRole("button", { name: /Stopping/ });
        ok(await b.count() === 1 && await b.isDisabled(), "no disabled Stopping… while claude has not answered");
      });
      await step(p, `${T}-detail-stopped`, async () => {
        await p.evaluate(() => { window.__SUBS__.slowStop = false; window.__SUBS__.stopped(); }); await p.waitForTimeout(500);
        ok((await p.evaluate(() => window.__SENT__.filter(([c, m]) => c === "op" && m.op === "task_stop").map(([, m]) => m.task))).join() === "rev,e2e", "Stop did not stop the e2e subagent");
        const t = await panel(p).innerText();
        ok(/Stopped by you after 2 min 40 s/.test(t) && /None: you stopped it before it reported\./.test(t), `stopped: ${t.slice(0, 400)}`);
        await audit(p, `${T}-detail-stopped`);
      });
      await step(p, `${T}-detail-done-slip`, async () => {
        await moment(p, "done");
        const t0 = await panel(p).innerText();
        ok(/Done in 3 min 2 s/.test(t0), `done: ${t0.slice(0, 200)}`);
        await panel(p).getByRole("button", { name: /^Worked 3 min 2 s/ }).click(); await p.waitForTimeout(250);
        // (its slip still open from the running one's)
        const line = panel(p).locator("button[title^='Counted from its transcript']");
        if (await line.getAttribute("aria-expanded") !== "true") { await line.click(); await p.waitForTimeout(300); }
        const t = await panel(p).innerText();
        ok(/Passed 5 of 5 runs/.test(t) && /Total at API prices\s*about \$0\.79/.test(t) && /Open full transcript/.test(t), `the done detail: ${t.slice(-500)}`);
        await noDots(p, panel(p));
        await audit(p, `${T}-detail-done-slip`);
      });
      await step(p, `${T}-detail-failed`, async () => {
        await panel(p).getByRole("button", { name: "Subagents" }).click(); await p.waitForTimeout(250);
        await panel(p).getByRole("button").filter({ hasText: "Check the CI runner limits" }).first().click(); await p.waitForTimeout(300);
        const t = await panel(p).innerText();
        ok(/Failed after 22 s/.test(t) && /Claude's API was overloaded/.test(t), `failed: ${t.slice(0, 300)}`);
        await audit(p, `${T}-detail-failed`);
      });
      await step(p, `${T}-sheet`, async () => {
        await panel(p).getByRole("button", { name: "Open full transcript" }).click(); await p.waitForTimeout(600);
        ok(await p.locator("aside[aria-label=Subagent]").count() === 1, "the full transcript's sheet did not open");
        await p.screenshot({ path: `${OUT}/${T}-sheet-open.png` });
        await p.locator("aside[aria-label=Subagent] button[aria-label=Close]").click(); await p.waitForTimeout(400);
      });
      await step(p, `${T}-moment-done`, async () => {
        // (on one ground the pill is away while the list itself stands at the right)
        if (w === 1100) await esc(p); else if (!SHEET) { await p.locator("main > header button[data-panel=true]").click(); await p.waitForTimeout(400); }
        const div = p.locator("[data-msg]").filter({ hasText: /^2 subagents ended$/ });
        ok(await div.count() === 1, "no \"2 subagents ended\" divider");
        const t = await pill(p).innerText();
        ok(/4 done/.test(t) && /1 failed/.test(t) && !/running/.test(t), `the pill once all ended: ${t}`);
        await p.locator("section.tz-scroller").evaluate((e) => { e.scrollTop = e.scrollHeight; });
        await audit(p, `${T}-moment-done`);
      });
      await step(p, `${T}-reply-steps`, async () => {
        await p.getByRole("button", { name: /^Worked 2 min 48 s/ }).click(); await p.waitForTimeout(400);
        const fold = p.locator("[data-msg]").filter({ hasText: "Worked 2 min 48 s" });
        const t = await fold.innerText();
        ok(/Started\s*Run the e2e suite\s*in the background/.test(t) && /Map the upload flow/.test(t) && /Failed:/.test(t), `the reply's steps: ${t.slice(0, 600).replace(/\n/g, " | ")}`);
        await fold.evaluate((e) => e.scrollIntoView({ block: "start" }));
        await audit(p, `${T}-reply-steps`);
      });
      await step(p, `${T}-moment-fg`, async () => {
        await moment(p, "fg");
        const t = await pill(p).innerText();
        ok(/2 running/.test(t) && !/done/.test(t), `the pill while the reply runs: ${t}`);
        const rows = p.locator("[data-msg]").filter({ hasText: "Map the upload flow" });
        ok(/Watch/.test(await rows.last().innerText()), "the running row in the steps has no Watch");
        await p.locator("section.tz-scroller").evaluate((e) => { e.scrollTop = e.scrollHeight; });
        await audit(p, `${T}-moment-fg`);
      });
      ok(!p.errs.length, `page errors: ${p.errs.join(" | ")}`);
      await ctx.close();
    }
    // the panel at its least widths (300 px, the window's first; 260 px dragged): the tab strip fits, nothing runs past its edge
    for (const theme of ["light", "dark"]) for (const pw of [300, 260]) {
      const T = `v15-${theme}-1440-pw${pw}`, [ctx, p] = await ctxOf({ theme, w: 1440, h: 900, mac: true, extra: `localStorage.setItem("tazuna.panel-width", "${pw}");` });
      await step(p, `${T}-list`, async () => {
        await open(p, "The upload e2e test fails"); await moment(p, "bg");
        await p.locator("main > header button[data-panel=true]").click(); await p.waitForTimeout(400);
        await ptab(p, /^Subagents/).click(); await p.waitForTimeout(400);
        const fit = await p.getByRole("tablist", { name: "The work panel shows" }).evaluate((e) => ({ right: e.getBoundingClientRect().right, w: innerWidth, sw: e.scrollWidth, cw: e.clientWidth }));
        ok(fit.sw <= fit.cw + 1 && fit.right <= fit.w - 8, `the tabs do not fit at ${pw}: ${JSON.stringify(fit)}`);
        await audit(p, `${T}-list`);
      });
      await step(p, `${T}-detail`, async () => {
        await panel(p).getByRole("button").filter({ hasText: "Run the e2e suite" }).first().click(); await p.waitForTimeout(400);
        await panel(p).locator("button[title^='Counted from its transcript']").click(); await p.waitForTimeout(300);
        await audit(p, `${T}-detail`);
      });
      ok(!p.errs.length, `page errors: ${p.errs.join(" | ")}`);
      await ctx.close();
    }
    // reduced motion: a running subagent's avatar stands drawn whole, its words plain
    {
      const [ctx, p] = await ctxOf({ theme: "light", w: 1440, h: 900, mac: true, motion: "reduce", extra: `localStorage.setItem("tazuna.panel-width", "440");` });
      await step(p, "v15-reduced-motion", async () => {
        await open(p, "The upload e2e test fails"); await moment(p, "bg");
        const anim = await p.locator(".tz-av.running > svg").first().evaluate((e) => getComputedStyle(e).animationName);
        ok(anim === "none", `a running avatar moves under reduced motion: ${anim}`);
      });
      await ctx.close();
    }
    if (process.env.ONLY === "v15") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  // a compaction (2026-12-01; ONLY=compact: these alone), in "Move the session store to Postgres" (mock.js k1, a
  // conversation that compacted by itself mid-turn before): while a /compact runs, the Working row says "compacting the
  // conversation" with its time and the strip says "Compacting…" (the user saw nothing but Stop: the part above the earlier
  // divider was taken for the running reply's fold); its turn's receipt says what it paid for, its slip too; claude
  // compacting by itself mid-turn says so in the reply's fold; a failed one is said in words
  if (!process.env.ONLY || process.env.ONLY === "compact") {
    const ok = (c, what) => { if (!c) throw new Error(what); };
    const AUDIT = require("./audit.cjs");
    const audit = async (p, name) => { const a = await p.evaluate(AUDIT);
      const contrast = Object.fromEntries(Object.entries(a.contrast).filter(([k]) => !k.startsWith("rgba(0, 0, 0, 0)") && !/ on rgb\(0\.\d/.test(k)));
      if (Object.keys(contrast).length || a.clipped.length || a.overflowX) log.push(`FAIL ${name} audit: ${JSON.stringify({ contrast, clipped: a.clipped, overflowX: a.overflowX })}`); };
    const moment = (p, m) => p.evaluate((x) => window.__COMPACT__.moment(x), m).then(() => p.waitForTimeout(500));
    const receipt = (p) => p.locator("button[title^='The receipt:']").last();
    try { require("child_process").execFileSync("npx", ["tsx", "-e", `import("./src/lib/fromView.ts").then((m) => m.demoView())`], { cwd: path.join(__dirname, ".."), stdio: "pipe" }); log.push("ok compact-check-demoView"); }
    catch (e) { log.push(`FAIL compact-check-demoView: ${String(e.stderr || e).split("\n").find((l) => /Error/.test(l)) ?? e}`); }
    try { require("child_process").execFileSync("npx", ["tsx", "-e", `import("./src/lib/drafts.ts").then((m) => m.demoDrafts())`], { cwd: path.join(__dirname, ".."), stdio: "pipe" }); log.push("ok drafts-check"); }
    catch (e) { log.push(`FAIL drafts-check: ${String(e.stderr || e).split("\n").find((l) => /Error/.test(l)) ?? e}`); }
    for (const theme of ["dark", "light"]) for (const [w, h] of [[1440, 900], [1100, 750]]) {
      const T = `compact-${theme}-${w}`, [ctx, p] = await ctxOf({ theme, w, h, mac: true });
      await open(p, "Move the session store");
      await step(p, `${T}-running`, async () => {
        await moment(p, "running");
        const row = p.locator("div[role=status]").filter({ hasText: "compacting the conversation" });
        ok(await row.count() === 1, "no Working row while compacting");
        const said = (await row.innerText()).replace(/\s+/g, " ");
        ok(/^compacting the conversation \.*\s*1[4-9] s$/.test(said), `the Working row: "${said}"`);
        const strip = (await p.locator(".tz-nums").innerText()).replace(/\s+/g, " ");
        ok(strip.includes("Compacting…") && !strip.includes("·"), `the strip: "${strip}"`);
        await audit(p, `${T}-running`);
      });
      await step(p, `${T}-auto`, async () => {
        await moment(p, "auto");
        const fold = p.locator("button[aria-expanded]").filter({ hasText: "Compacting the conversation" });
        ok(await fold.count() === 1, "the reply's fold does not say it compacts");
        ok(/Compacting the conversation\s*(9|10) s/.test(await fold.innerText()), `the fold: "${await fold.innerText()}"`);
        ok(await p.locator("div[role=status]").filter({ hasText: "compacting the conversation" }).count() === 0, "the fold says it: no Working row too");
        ok((await p.locator(".tz-nums").innerText()).includes("Compacting…"), "the strip does not say it compacts");
      });
      await step(p, `${T}-done`, async () => {
        await moment(p, "done");
        const line = (await receipt(p).innerText()).replace(/\s+/g, " ").trim();
        ok(line === "Compacting the conversation $0.344 at API prices, not billed 1 min 2 s", `the receipt line: "${line}"`);
        const before = (await p.locator("button[title^='The receipt:']").first().innerText()).replace(/\s+/g, " ");
        ok(/includes compacting$/.test(before.trim()), `the turn that compacted by itself: "${before}"`);
        ok(await p.getByText("Context compacted", { exact: true }).count() === 2, "the dividers");
        ok(!(await p.locator(".tz-nums").innerText()).includes("Compact"), "Compact after the compaction");
        await receipt(p).click(); await p.waitForTimeout(400);
        const slip = (await p.locator(".tz-slip").last().innerText()).replace(/\s+/g, " ");
        ok(slip.startsWith("Compacting the conversation") && slip.includes("Total at Claude's API prices $0.344") && slip.includes("On your Claude plan not billed"), `the slip: "${slip}"`);
        await audit(p, `${T}-done`);
      });
      await step(p, `${T}-earlier-slip`, async () => {
        await receipt(p).click(); await p.waitForTimeout(300);
        await p.locator("button[title^='The receipt:']").first().click(); await p.waitForTimeout(400);
        const slip = (await p.locator(".tz-slip").first().innerText()).replace(/\s+/g, " ");
        ok(slip.startsWith("Receipt") && slip.includes("Compacting the conversation is in the total, not in the rows."), `the earlier turn's slip: "${slip}"`);
        await p.locator(".tz-slip").first().scrollIntoViewIfNeeded();
      });
      await step(p, `${T}-failed`, async () => {
        // the earlier slip shut, the end in sight
        await p.locator("button[title^='The receipt:']").first().click(); await p.waitForTimeout(300);
        await moment(p, "failed");
        await p.locator("section.tz-scroller").evaluate((el) => { el.scrollTop = el.scrollHeight; }); await p.waitForTimeout(200);
        const note = p.getByText("Compaction failed: Conversation too long.", { exact: false });
        ok(await note.count() === 1, "the failure is not said");
        const line = (await receipt(p).innerText()).replace(/\s+/g, " ").trim();
        ok(line === "Compacting the conversation $0.12 at API prices, not billed 31 s", `the failed one's receipt: "${line}"`);
      });
      await ctx.close();
    }
    if (process.env.ONLY === "compact") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  // another repository from one conversation (2026-12-01; ONLY=multirepo: these alone), in "Point the gateway at the new
  // queue" (mock.js w1): claude keeps the session in a worktree, so the header says "Worktree only" by the folder, its menu
  // says where and offers Leave isolation (a message to the agent); the folder's menu lists the added folders, each with its
  // ×, and Add folder… (the native picker); after ExitWorktree the chip goes
  if (!process.env.ONLY || process.env.ONLY === "multirepo") {
    const ok = (c, what) => { if (!c) throw new Error(what); };
    const AUDIT = require("./audit.cjs");
    const audit = async (p, name) => { const a = await p.evaluate(AUDIT);
      const contrast = Object.fromEntries(Object.entries(a.contrast).filter(([k]) => !k.startsWith("rgba(0, 0, 0, 0)") && !/ on rgb\(0\.\d/.test(k)));
      if (Object.keys(contrast).length || a.clipped.length || a.overflowX) log.push(`FAIL ${name} audit: ${JSON.stringify({ contrast, clipped: a.clipped, overflowX: a.overflowX })}`); };
    const moment = (p, m) => p.evaluate((x) => window.__MULTI__.moment(x), m).then(() => p.waitForTimeout(400));
    const sent = (p, op) => p.evaluate((o) => window.__SENT__.filter(([c, a]) => (o === "send" ? c === "send" : a?.msg?.op === o)).map(([, a]) => a), op);
    const chip = (p) => p.locator("main > header button").filter({ hasText: "Worktree only" });
    const folder = (p) => p.locator("main > header button[aria-haspopup=menu]").first();
    const menu = (p) => p.locator("div[role=menu]");
    for (const theme of ["dark", "light"]) for (const [w, h] of [[1440, 900], [1100, 750]]) {
      const T = `multirepo-${theme}-${w}`, [ctx, p] = await ctxOf({ theme, w, h, mac: true });
      await open(p, "Point the gateway");
      await step(p, `${T}-isolated`, async () => {
        ok(await chip(p).count() === 1, "no Worktree only chip");
        const head = (await p.locator("main > header").innerText()).replace(/\s+/g, " ");
        ok(!head.includes("·"), `the header: "${head}"`);
        await audit(p, `${T}-isolated`);
      });
      await step(p, `${T}-chip-menu`, async () => {
        await chip(p).click(); await p.waitForTimeout(300);
        const said = (await menu(p).innerText()).replace(/\s+/g, " ");
        ok(said.includes("Claude refuses git and edits outside this worktree.") && said.includes("~/api-gateway/.claude/worktrees/queue-switch") && said.includes("Leave isolation"), `the chip's menu: "${said}"`);
        await audit(p, `${T}-chip-menu`);
      });
      await step(p, `${T}-leave`, async () => {
        await menu(p).getByRole("menuitem", { name: /Leave isolation/ }).click(); await p.waitForTimeout(300);
        const s = await sent(p, "send");
        ok(s.some((a) => /ExitWorktree with action "keep"/.test(a.text)), `what Leave isolation sent: ${JSON.stringify(s.slice(-1))}`);
        ok(await menu(p).count() === 0, "the menu stayed open");
      });
      await step(p, `${T}-folder-menu`, async () => {
        await folder(p).click(); await p.waitForTimeout(300);
        const said = (await menu(p).innerText()).replace(/\s+/g, " ");
        ok(said.includes("Added folders") && said.includes("~/infrastructure") && said.includes("~/shared-config") && said.includes("Add folder…"), `the folder's menu: "${said}"`);
        ok(await menu(p).getByRole("menuitem", { name: "Remove ~/shared-config" }).count() === 1, "no × for a folder");
        await audit(p, `${T}-folder-menu`);
      });
      await step(p, `${T}-removed`, async () => {
        await menu(p).getByRole("menuitem", { name: "Remove ~/shared-config" }).click(); await p.waitForTimeout(400);
        ok((await sent(p, "add_dir")).some((a) => a.msg.path === "/Users/x/shared-config" && a.msg.remove === true), "the removal did not go to the core");
        await folder(p).click(); await p.waitForTimeout(300);
        const said = (await menu(p).innerText()).replace(/\s+/g, " ");
        ok(said.includes("~/infrastructure") && !said.includes("shared-config"), `after the removal: "${said}"`);
      });
      await step(p, `${T}-added`, async () => {
        await menu(p).getByRole("menuitem", { name: "Add folder…" }).click(); await p.waitForTimeout(400);
        ok((await sent(p, "add_dir")).some((a) => a.msg.path === "/Users/x/terraform-modules" && !a.msg.remove), "Add folder… did not go to the core");
        await folder(p).click(); await p.waitForTimeout(300);
        ok((await menu(p).innerText()).includes("~/terraform-modules"), "the added folder is not listed");
      });
      await step(p, `${T}-left`, async () => {
        await esc(p);
        await moment(p, "left");
        ok(await chip(p).count() === 0, "the chip stayed after ExitWorktree");
      });
      await ctx.close();
    }
    if (process.env.ONLY === "multirepo") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  if (!process.env.ONLY || process.env.ONLY === "r14") {
    const ok = (c, what) => { if (!c) throw new Error(what); };
    const L14 = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T), inv = T.invoke.bind(T);
      T.emit = (e, p) => { if (p?.msg?.type === "view") window.__lastView = p; return emit(e, p); };
      window.__again = (f) => { const { tid, msg } = window.__lastView; T.view(tid, f({ ...msg, from: 0 })); };
      T.invoke = async (c, a) => c === "open_in" ? (a?.app ? (window.__opened = [a.path, a.app], []) : ["files", "terminal", "vscode", "zed"]) : inv(c, a); })();`;
    for (const theme of ["dark", "light"]) {
      const T = `r14-${theme[0]}`, [ctx, p] = await ctxOf({ theme, extra: L14 });
      await step(p, `${T}-row-menu`, async () => {
        // (by its place in the list: the tooltip takes a hovered row's title away)
        const row = side(p).locator("[data-flip] > a").first();
        await row.click({ button: "right" }); await p.waitForTimeout(200);
        const menu = p.getByRole("menu");
        ok((await menu.innerText()).includes("Rename") && (await menu.innerText()).includes("Remove from the list"), `the row's menu: ${await menu.innerText()}`);
        ok(await p.evaluate(() => document.activeElement?.getAttribute("role")) === "menuitem", "focus is not on the menu's first item");
        await p.screenshot({ path: `${OUT}/${T}-row-menu-open.png` });
        await p.keyboard.press("Escape"); await p.waitForTimeout(150); ok(!(await menu.count()), "Esc left the menu open");
        // by the keyboard: Shift+F10 on the focused row, the arrows, Esc, and the focus back on the row
        await row.focus(); await p.keyboard.press("Shift+F10"); await p.waitForTimeout(200); ok(await menu.count(), "Shift+F10 opened no menu");
        await p.keyboard.press("ArrowDown"); ok(await p.evaluate(() => { const a = document.activeElement, all = [...a.closest("[role=menu]").querySelectorAll("[role=menuitem]")]; return all.indexOf(a) === 1; }), "ArrowDown did not move");
        await p.keyboard.press("Escape"); await p.waitForTimeout(150);
        ok(await row.evaluate((r) => document.activeElement === r), "the focus did not come back to the row");
      });
      await step(p, `${T}-project-menu`, async () => {
        await side(p).locator("button[title^='~']").first().click({ button: "right" }); await p.waitForTimeout(200);
        const t = await p.getByRole("menu").innerText();
        ok(t.includes("New chat here") && t.includes("Copy path"), `the project's menu: ${t}`);
      });
      await esc(p);
      await step(p, `${T}-open-in`, async () => {
        // "Open in" is the header folder's menu since design review 14 (mockups/v14.html), the other apps under a rule
        await open(p, "Fix the flaky retry test");
        await p.locator("main > header button[aria-haspopup=menu][title^='~']").click(); await p.waitForTimeout(200);
        const items = await p.getByRole("menu").locator("[role=menuitem], [role=separator]").evaluateAll((es) => es.map((e) => e.getAttribute("role") === "separator" ? "|" : e.textContent));
        ok(items.join(",") === "|,Open terminal here,Open conversation in CLI,Open in the file manager,Copy path,|,Add folder…,|,Instructions and tools,|,Open in VS Code,Open in Zed,Open in Terminal", `Open in: ${items}`);
        await p.screenshot({ path: `${OUT}/${T}-open-in-menu.png` });
        await p.getByRole("menuitem", { name: "Open in Zed" }).click(); await p.waitForTimeout(100);
        ok(JSON.stringify(await p.evaluate(() => window.__opened)) === '["/Users/x/api-gateway","zed"]', `opened ${JSON.stringify(await p.evaluate(() => window.__opened))}`);
      });
      await step(p, `${T}-undone`, async () => {
        await p.evaluate(() => window.__again((v) => ({ ...v, changes: (v.changes ?? []).map((c) => ({ ...c, undone: true, can_undo: false })) })));
        await p.waitForTimeout(200);
        const card = p.locator("[data-msg] .rounded-lg.border.bg-card").filter({ hasText: "changed in this turn" }).first();
        await card.scrollIntoViewIfNeeded();
        ok((await card.innerText()).includes("Undone") && (await card.getByRole("button", { name: "Diff" }).evaluateAll((bs) => bs.every((b) => b.disabled))), `the undone card: ${await card.innerText()}`);
        await card.screenshot({ path: `${OUT}/${T}-undone-card.png` });
      });
      await step(p, `${T}-best-of-checks`, async () => {
        await p.keyboard.press("Control+k"); await p.keyboard.type("several"); await p.keyboard.press("Enter"); await p.waitForTimeout(500);
        const rows = p.getByRole("dialog", { name: "Try on several models" }).getByRole("checkbox");
        ok(await rows.first().getAttribute("tabindex") === "0", "a check row is no Tab stop");
        await rows.first().focus(); await p.keyboard.press("Space"); await rows.nth(1).focus(); await p.keyboard.press("Space");
        const on = await rows.evaluateAll((r) => r.map((x) => x.getAttribute("aria-checked")));
        ok(on[0] === "true" && on[1] === "true" && on.slice(2).every((x) => x === "false"), `the checks: ${on}`);
      });
      await esc(p);
      await step(p, `${T}-retry-countdown`, async () => {
        await open(p, "Names for a grey cat");
        await p.evaluate(() => window.__again((v) => ({ ...v, activity: "Waiting", blocks: [...v.blocks, { kind: "prompt", text: "fail please" },
          { kind: "notice", text: "the provider is rate limiting this model: 2 tries failed, trying again (HTTP 429: busy)", error: false, retry_at: Date.now() + 12_000, tries: 2 }] })));
        await p.waitForTimeout(300);
        const st = await p.getByRole("status").allInnerTexts(), all = st.join(" | ").replace(/\s+/g, " ");
        // (its clock once, in the reply's own status: review 55)
        ok(/The provider is rate limiting this model.*2 tries failed.*Stop.*Change model/.test(all) && /waiting to retry.*next try in 1\d s/.test(all) && all.match(/next try in/g).length === 1, `the retry: ${all}`);
        await p.screenshot({ path: `${OUT}/${T}-retry-countdown.png` });
      });
      await step(p, `${T}-held-below-status`, async () => {
        await p.getByRole("status").last().evaluate((e) => { e.dataset.seen = "1"; });
        await p.evaluate(() => window.__again((v) => ({ ...v, blocks: [...v.blocks, { kind: "prompt", text: "and then this", queued: true }] })));
        await p.waitForTimeout(300);
        const live = p.locator("[role=status][data-seen]"), held = p.locator("[data-msg]").filter({ hasText: "and then this" });
        ok(await live.count() === 1, "the live status was drawn again when a message was held (its mark started over)");
        ok((await held.innerText()).includes("Queued"), "the held message is not shown queued");
        ok((await live.boundingBox()).y < (await held.boundingBox()).y, "the live status sits under the held message");
        await p.screenshot({ path: `${OUT}/${T}-held-below-status.png` });
      });
      await ctx.close();
      const [c2, q] = await ctxOf({ theme });
      await step(q, `${T}-picker-current`, async () => {
        await q.locator("button[aria-haspopup=dialog]").filter({ hasText: "Opus" }).first().click(); await q.waitForTimeout(600);
        const heads = await q.locator("input[aria-label='Search models and providers']").locator("xpath=ancestor::div[contains(@class,'tz-pop')]").locator("div.font-semibold").allInnerTexts();
        ok(/^Current/.test(heads[0] ?? ""), `the picker's first group: ${heads.slice(0, 3)}`);
      });
      // searching, the provider whose row runs comes before a keyless one listed first (the user's Qwen4 Max under five)
      await step(q, `${T}-picker-search-order`, async () => {
        await q.keyboard.type("qwen3.8"); await q.waitForTimeout(300);
        const heads = await q.locator("input[aria-label='Search models and providers']").locator("xpath=ancestor::div[contains(@class,'tz-pop')]").locator("div.font-semibold").allInnerTexts();
        ok(heads[0] === "Qwen Cloud Token Plan" && await q.getByText("1 more that can't run yet").count() === 1, `the search's groups: ${heads.slice(0, 4)}`);
      });
      await c2.close();
    }
    if (process.env.ONLY === "r14") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  // the conversation's context and Claude's cache (the user, 2026-11-27; ONLY=ctx: these alone): the strip's context in the
  // warning colour from 85% (84, 85, 94, 99, 100%) with Claude's Compact button, pending until the turn runs and then gone;
  // how long the cache stays warm ("warm 59m" of an hour, "warm <1m" and "cold" in the warning colour), its tooltip, and the
  // cold box's placeholder; an own-loop conversation with neither; narrow rows dropping the cache's share before its warmth;
  // the status bar's placement; Stats' Context bar and row; Settings' Auto-compact and its pending state; the Changes
  // section's long branch wrapped, never cut
  if (!process.env.ONLY || process.env.ONLY === "ctx") {
    const ok = (c, what) => { if (!c) throw new Error(what); };
    // __REFUSE__: the core refuses the next /compact as it refuses a send (a notice marked rejected, no send_rejected: the
    // window sent no draft)
    const LC = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T), inv = T.invoke.bind(T);
      T.emit = (e, p) => { if (p?.msg?.type === "view") window.__lastView = p; return emit(e, p); };
      window.__again = (f) => { const { tid, msg } = window.__lastView; T.view(tid, f({ ...msg, from: 0 })); };
      window.__pr = (m) => T.emit("tazuna-view", { tid: window.__lastView.tid, msg: { type: "pr", ...m } });
      T.invoke = async (c, a) => { if (c === "send" && a?.text === "/compact" && window.__REFUSE__) { setTimeout(() => window.__again((v) => ({ ...v,
        blocks: [...v.blocks, { kind: "notice", text: "the conversation is busy elsewhere", error: true, rejected: true }] })), 30); return null; } return inv(c, a); }; })();`;
    const M = 60_000;
    // a Claude conversation at `c` tokens of a 1M window between replies, its cache warm `left` ms more (negative: cold) of
    // `ttl`, the next message re-reading `re` tokens once cold (at Opus's cache-write price unless `usd`)
    // (the strip's context is the last call's input and output: 200 out, so 940,000 reads "940.2k"); its turns on the Claude
    // plan, so the cost says "at API prices, not billed", the longest words it has
    // `more`: the cache's own flags otherwise (plan false: billed by an API key), and the view's compact (false: claude takes
    // no commands)
    const at = (p, c, left, ttl = 300_000, re = c, usd = null, { compact = true, ...more } = {}) => p.evaluate(([c, left, ttl, re, usd, compact, more]) => window.__again((v) => ({ ...v, model: "claude-opus-5-5", activity: "Done", context: c, context_window: 1_000_000, cost: 1.84, compact,
      usage: { input: 14_000, cache_write: 60_000, cache_read: 1_120_000, output: 9_000 },
      blocks: v.blocks.map((b) => (b.kind === "done" ? { ...b, cost: 1.84, run_cost: 1.84, model: "claude-opus-5-5", plan: true, provider: null, price_m: [5, 0.5, 25] } : b)),
      calls: [{ block: 1, fresh: 60_000, cached: 1_120_000, out: 200, cost: 1.84, first_ms: 1400, tps: 74, total_ms: 9000, model: "claude-opus-5-5", estimate: true, plan: true }],
      cache: { ttl_ms: ttl, warm_until: Date.now() + left, rebuild: re >= 50_000 ? re : null, rebuild_usd: usd ?? (re >= 50_000 ? (re / 1e6) * 4 * (ttl < 3_600_000 ? 1.25 : 2) : null), plan: true, ...more } })), [c, left, ttl, re, usd, compact, more]);
    const colour = (p, c) => p.evaluate((c) => { const d = document.createElement("i"); d.style.color = c; document.body.append(d); const r = getComputedStyle(d).color; d.remove(); return r; }, c);
    // what the strip shows: its text, whether it runs over, the percent's and the bar's colours, the warmth and Compact
    const strip = (p) => p.evaluate(() => { const g = document.querySelector(".tz-nums"); if (!g) return null;
      const pct = [...g.querySelectorAll("span")].find((e) => /^\d+%$/.test(e.textContent.trim())), bar = g.querySelector("span.h-\\[5px\\] > i");
      const warm = [...g.querySelectorAll("button")].find((b) => /^(warm|cold)/.test(b.textContent.trim())), compact = [...g.querySelectorAll("button")].find((b) => /^Compact/.test(b.textContent.trim()));
      const shown = (e) => !!e && getComputedStyle(e.closest(".tz-n4") ?? e).display !== "none";
      return { text: g.innerText.replace(/\s+/g, " ").trim(), over: g.scrollWidth - g.clientWidth, drop: g.dataset.drop, pct: pct && getComputedStyle(pct).color, bar: bar && getComputedStyle(bar).backgroundColor,
        warm: shown(warm) ? warm.innerText.replace(/\s+/g, " ").trim() : null, warmTitle: warm?.title ?? null, warmColour: warm && getComputedStyle(warm.querySelector("span")).color,
        compact: compact ? compact.innerText.trim() : null, compactTitle: compact?.title ?? null, placeholder: [...document.querySelectorAll("[data-composer] textarea")].map((t) => t.placeholder).find(Boolean) }; });
    const box = (p, name) => p.locator("[data-composer]").screenshot({ path: `${OUT}/${name}.png` });
    for (const theme of ["dark", "light"]) {
      const T = `ctx-${theme[0]}`, [ctx, p] = await ctxOf({ theme, extra: LC, scale: 2 });
      const warn = await colour(p, "var(--warn)");
      await open(p, "Names for a grey cat");
      // [name, context, warm for, cache life, re-read, its dollars, the warmth shown]
      for (const [n, c, left, ttl, re, usd, said] of [["84", 840_000, 4.5 * M, 300_000, 840_000, null, "warm 4m"], ["85", 850_000, 4.5 * M, 300_000, 850_000, null, "warm 4m"],
        ["94", 940_000, 59.5 * M, 3_600_000, 940_000, null, "warm 59m"], ["99", 990_000, 30_000, 300_000, 990_000, null, "warm <1m"], ["100-cold", 1_000_000, -1000, 3_600_000, 1_200_000, 9.6, "cold"]]) {
        await step(p, `${T}-${n}`, async () => {
          await at(p, c, left, ttl, re, usd); await p.waitForTimeout(300);
          const s = await strip(p), hot = c >= 850_000; log.push(`${T} ${n}: ${JSON.stringify(s)}`);
          ok((s.pct === warn) === hot && (s.bar === warn) === hot, `${n}: the percent ${s.pct}, the bar ${s.bar} (warn ${warn})`);
          ok(!!s.compact === hot && (!hot || s.compactTitle === "Summarise the conversation to free context (/compact)"), `${n}: Compact ${s.compact} "${s.compactTitle}"`);
          ok(s.warm === said && (s.warmColour === warn) === /<1m|cold/.test(said), `${n}: the warmth "${s.warm}" in ${s.warmColour}`);
          ok(s.over <= 0 && +s.drop < 4, `${n}: the strip runs over by ${s.over} (drop ${s.drop})`);
          ok(n !== "100-cold" || s.placeholder === "Cache cold: the next message re-reads 1.2M tokens", `${n}: the placeholder "${s.placeholder}"`);
          ok(n === "100-cold" || s.placeholder === "/ for commands, @ for files and earlier conversations", `${n}: the placeholder "${s.placeholder}"`);
          ok(!s.warmTitle.includes("·"), `${n}: a middle dot in "${s.warmTitle}"`);
          await box(p, `${T}-${n}-box`);
        });
      }
      // the warmth's sentence for each kind of cache: an hour's, under a minute, cold, too small to re-read much, billed
      await step(p, `${T}-tooltips`, async () => {
        const want = { "94": "Claude's 1-hour cache stays warm for 59 more minutes; once cold, the next message re-reads 940k tokens (≈ $7.52 of plan usage)",
          "99": "Claude's 5-minute cache stays warm for less than a minute; once cold, the next message re-reads 990k tokens (≈ $4.95 of plan usage)",
          cold: "Claude's 1-hour cache is cold: the next message re-reads 1.2M tokens (≈ $9.60 of plan usage)", small: "Claude's 5-minute cache stays warm for 2 more minutes",
          billed: "Claude's 1-hour cache stays warm for 59 more minutes; once cold, the next message re-reads 940k tokens (≈ $7.52)" };
        for (const [n, c, left, ttl, re, usd, more] of [["94", 940_000, 59.5 * M, 3_600_000, 940_000], ["99", 990_000, 30_000, 300_000, 990_000], ["cold", 1_000_000, -1000, 3_600_000, 1_200_000, 9.6],
          ["small", 30_000, 2.2 * M, 300_000, 30_000], ["billed", 940_000, 59.5 * M, 3_600_000, 940_000, null, { plan: false }]]) {
          await at(p, c, left, ttl, re, usd, more); await p.waitForTimeout(150);
          const t = (await strip(p)).warmTitle; log.push(`${T} tooltip ${n}: ${t}`); ok(t === want[n], `${n}: "${t}"`);
        }
      });
      await step(p, `${T}-warm-tooltip`, async () => {
        await at(p, 940_000, 59.5 * M, 3_600_000); await p.waitForTimeout(200);
        await p.locator(".tz-nums button").filter({ hasText: "warm" }).hover(); await p.mouse.move(5, 5, { steps: 1 }); await p.locator(".tz-nums button").filter({ hasText: "warm" }).hover({ position: { x: 10, y: 8 } }); await p.waitForTimeout(900);
        const tip = await p.evaluate(() => document.querySelector(".tz-tip")?.textContent ?? "");
        ok(/^Claude's 1-hour cache stays warm for 59 more minutes; once cold, the next message re-reads 940k tokens \(≈ \$7\.52 of plan usage\)$/.test(tip), `the tooltip: "${tip}"`);
        await p.screenshot({ path: `${OUT}/${T}-warm-tooltip-box.png`, clip: { x: 200, y: 520, width: 1080, height: 280 } });
      });
      await step(p, `${T}-cold-tooltip`, async () => {
        await p.mouse.move(5, 5); await at(p, 1_000_000, -1000, 3_600_000, 1_200_000, 9.6); await p.waitForTimeout(200);
        await p.locator(".tz-nums button").filter({ hasText: "cold" }).hover({ position: { x: 10, y: 8 } }); await p.waitForTimeout(900);
        const tip = await p.evaluate(() => document.querySelector(".tz-tip")?.textContent ?? "");
        ok(tip === "Claude's 1-hour cache is cold: the next message re-reads 1.2M tokens (≈ $9.60 of plan usage)", `the tooltip: "${tip}"`);
        await p.screenshot({ path: `${OUT}/${T}-cold-tooltip-box.png`, clip: { x: 200, y: 520, width: 1080, height: 280 } });
      });
      await p.mouse.move(5, 5);
      await step(p, `${T}-compact-pending`, async () => {
        await at(p, 940_000, 59.5 * M, 3_600_000); await p.waitForTimeout(200);
        await p.locator(".tz-nums button").filter({ hasText: "Compact" }).click(); await p.waitForTimeout(150);
        const s = await strip(p), sent = await p.evaluate(() => window.__SENT__.filter(([c]) => c === "send").pop());
        ok(s.compact === "Compacting…", `pending: "${s.compact}"`);
        ok(sent?.[1]?.text === "/compact" && sent[1].draft == null, `sent ${JSON.stringify(sent)}`);
        await box(p, `${T}-compact-pending-box`);
      });
      await step(p, `${T}-compact-running`, async () => {
        await p.evaluate(() => window.__again((v) => ({ ...v, activity: "Thinking", blocks: [...v.blocks, { kind: "prompt", text: "/compact" }] }))); await p.waitForTimeout(300);
        const s = await strip(p); ok(!s.compact, `Compact while the reply runs: ${s.compact}`);
        await box(p, `${T}-compact-running-box`);
      });
      // its turn ends with the context the summary left (compact_boundary's post_tokens): no warning, no Compact
      await step(p, `${T}-compact-done`, async () => {
        await p.evaluate(() => window.__again((v) => ({ ...v, activity: "Done", context: 36_948, blocks: [...v.blocks, { kind: "notice", text: "── context compacted: earlier turns are now a summary ──", error: false },
          { kind: "done", ok: true, secs: 54, turns: 1, cost: 0.2, usage: { input: 0, cache_write: 0, cache_read: 0, output: 0 }, stopped: false }] }))); await p.waitForTimeout(300);
        const s = await strip(p); log.push(`${T} compacted: ${JSON.stringify(s)}`);
        ok(!s.compact && s.pct !== warn && /^37\.1k of 1M 4%/.test(s.text), `after compaction: ${JSON.stringify(s)}`);
        await box(p, `${T}-compact-done-box`);
      });
      // while an earlier message is being edited, no Compact (it would have gone through the edit's rewind); back after
      await step(p, `${T}-compact-editing`, async () => {
        await at(p, 940_000, 59.5 * M, 3_600_000); await p.evaluate(() => window.__again((v) => ({ ...v, edit_points: [{ cp: 0, block: 0 }] }))); await p.waitForTimeout(300);
        await p.locator("[data-msg]").first().hover(); await p.getByRole("button", { name: "Edit from here" }).first().click(); await p.waitForTimeout(300);
        const s = await strip(p); ok(!s.compact && await p.getByText("Editing an earlier message").count() === 1, `Compact while editing: ${JSON.stringify(s)}`);
        await p.screenshot({ path: `${OUT}/${T}-compact-editing-box.png`, clip: { x: 200, y: 420, width: 1080, height: 380 } });
        await p.getByRole("button", { name: "Cancel" }).click(); await p.waitForTimeout(300);
        ok((await strip(p)).compact === "Compact", "Compact did not come back after the edit");
      });
      // refused (the core's notice): the box's draft is left as it was, nothing put back in it, and the button is free again
      await step(p, `${T}-compact-refused`, async () => {
        const box2 = p.locator("[data-composer] textarea:not([aria-hidden])");
        await box2.fill("half-typed draft"); await p.evaluate(() => { window.__REFUSE__ = true; });
        await p.locator(".tz-nums button").filter({ hasText: "Compact" }).click(); await p.waitForTimeout(400);
        const s = await strip(p), draft = await box2.inputValue();
        ok(draft === "half-typed draft" && s.compact === "Compact", `refused: the draft "${draft}", the button "${s.compact}"`);
        await box(p, `${T}-compact-refused-box`);
        await p.evaluate(() => { window.__REFUSE__ = false; }); await box2.fill("");
      });
      // where claude takes no commands (a plain chat, the Lean profile): the warmth, no Compact
      await step(p, `${T}-no-commands`, async () => {
        await at(p, 940_000, 59.5 * M, 3_600_000, 940_000, null, { compact: false }); await p.waitForTimeout(300);
        const s = await strip(p); ok(!s.compact && s.warm === "warm 59m" && s.pct === warn, `no commands: ${JSON.stringify(s)}`);
        await box(p, `${T}-no-commands-box`);
      });
      // the clock alone, no new view: warm 1m to <1m, then <1m to cold (the box's placeholder with it), refitted each time
      await step(p, `${T}-timer`, async () => {
        await p.evaluate(() => { document.querySelector("[data-composer]").style.maxWidth = "520px"; });
        await at(p, 940_000, 61_200, 300_000); await p.waitForTimeout(250);
        const a = await strip(p); await p.waitForTimeout(2600); const b = await strip(p);
        await at(p, 940_000, 1_400, 300_000); await p.waitForTimeout(250);
        const c = await strip(p); await p.waitForTimeout(2600); const d = await strip(p);
        log.push(`${T} timer: ${[a, b, c, d].map((x) => `${x.warm} (drop ${x.drop}, over ${x.over})`).join(" -> ")}; placeholder "${d.placeholder}"`);
        ok(a.warm === "warm 1m" && b.warm === "warm <1m" && c.warm === "warm <1m" && d.warm === "cold" && [a, b, c, d].every((x) => x.over <= 0), "the clock's changes");
        ok(d.placeholder === "Cache cold: the next message re-reads 940k tokens", `the placeholder "${d.placeholder}"`);
        await box(p, `${T}-timer-cold-box`);
        await p.evaluate(() => { document.querySelector("[data-composer]").style.maxWidth = ""; });
      });
      // a core that never answers: the button is free again after 15 s
      if (theme === "dark") await step(p, `${T}-compact-release`, async () => {
        await at(p, 940_000, 59.5 * M, 3_600_000); await p.waitForTimeout(200);
        await p.locator(".tz-nums button").filter({ hasText: "Compact" }).click(); await p.waitForTimeout(200);
        const a = (await strip(p)).compact; await p.waitForTimeout(15_200); const b = (await strip(p)).compact;
        ok(a === "Compacting…" && b === "Compact", `released: ${a} -> ${b}`);
      });
      // the own loop: no cache's warmth; its own Compact since 2026-11-27 (ONLY=cmp has the rest of it)
      await step(p, `${T}-own-loop`, async () => {
        await p.evaluate(() => window.__again((v) => ({ ...v, model: "deepseek-v4.1-flash", activity: "Done", context: 940_000, context_window: 1_000_000, cache: null, compact: true }))); await p.waitForTimeout(300);
        const s = await strip(p); log.push(`${T} own loop: ${JSON.stringify(s)}`);
        ok(!s.warm && s.compact === "Compact" && s.pct === warn && s.placeholder === "/ for commands, @ for files and earlier conversations", `own loop: ${JSON.stringify(s)}`);
        await box(p, `${T}-own-loop-box`);
      });
      // narrow rows: the strip never runs over; the cache's share goes before its warmth, which goes last
      for (const w of [1100, 1000, 960, 820, 760]) await step(p, `${T}-narrow-${w}`, async () => {
        await p.setViewportSize({ width: w, height: 800 }); await at(p, 940_000, 59.5 * M, 3_600_000); await p.waitForTimeout(400);
        // [the cache's share shown, its warmth shown]: the warmth goes last
        const s = await strip(p), n1 = await p.evaluate(() => [".tz-n1", ".tz-n4"].map((c) => [...document.querySelectorAll(`.tz-nums ${c}`)].some((e) => getComputedStyle(e).display !== "none")));
        log.push(`${T} ${w}: drop ${s.drop}, over ${s.over}, ${s.text}`);
        ok(s.over <= 0 && n1.length === 2 && (n1[1] || !n1[0]) && s.compact === "Compact", `${w}: ${JSON.stringify(s)} ${n1}`);
        await box(p, `${T}-narrow-${w}-box`);
      });
      await p.setViewportSize({ width: 1280, height: 800 });
      // the box narrower than any window makes it (a reading column of 580 beside a wide work panel, then less): the drops
      // in order, the warmth last, Compact kept
      for (const bw of [580, 520, 470, 420]) await step(p, `${T}-box-${bw}`, async () => {
        await at(p, 940_000, 59.5 * M, 3_600_000); await p.evaluate((bw) => { document.querySelector("[data-composer]").style.maxWidth = `${bw}px`; }, bw); await p.waitForTimeout(400);
        const s = await strip(p), n1 = await p.evaluate(() => [".tz-n1", ".tz-n4"].map((c) => [...document.querySelectorAll(`.tz-nums ${c}`)].some((e) => getComputedStyle(e).display !== "none")));
        log.push(`${T} box ${bw}: drop ${s.drop}, over ${s.over}, ${s.text}`);
        ok(s.over <= 0 && (n1[1] || !n1[0]) && s.compact === "Compact", `box ${bw}: ${JSON.stringify(s)} ${n1}`);
        await box(p, `${T}-box-${bw}-box`);
      });
      await p.evaluate(() => { document.querySelector("[data-composer]").style.maxWidth = ""; });
      // in the status bar (Settings › Appearance › Conversation numbers)
      await toBar(p);
      for (const [n, c, left, ttl, re, usd, want] of [["84", 840_000, 4.5 * M, 300_000, 840_000, null, /context 84% of 1M.*warm 4m/], ["94", 940_000, 59.5 * M, 3_600_000, 940_000, null, /context 94% of 1M.*warm 59m/],
        ["99", 990_000, 30_000, 300_000, 990_000, null, /context 99% of 1M.*warm <1m/], ["cold", 1_000_000, -1000, 3_600_000, 1_200_000, 9.6, /context 100% of 1M.*cold/]]) {
        await step(p, `${T}-bar-${n}`, async () => {
          await at(p, c, left, ttl, re, usd); await p.waitForTimeout(300);
          const bar = p.locator("footer[aria-label=Status]"), t = (await bar.innerText()).replace(/\s+/g, " ");
          const pc = await bar.locator("[title=\"This conversation's context\"] span").evaluate((e) => getComputedStyle(e).color);
          ok(want.test(t) && (pc === warn) === (c >= 850_000) && !(await p.locator(".tz-nums").count()), `the bar: "${t}" ${pc}`);
          ok((await bar.getByRole("button", { name: "Compact" }).count()) === (c >= 850_000 ? 1 : 0), `the bar's Compact at ${n}`);
          await bar.screenshot({ path: `${OUT}/${T}-bar-${n}-strip.png` });
        });
      }
      // the bar's Compact: the same pending state, gone once the turn runs
      await step(p, `${T}-bar-compact`, async () => {
        await at(p, 940_000, 59.5 * M, 3_600_000); await p.waitForTimeout(300);
        const bar = p.locator("footer[aria-label=Status]");
        await bar.getByRole("button", { name: "Compact" }).click(); await p.waitForTimeout(150);
        ok(await bar.getByText("Compacting…").count() === 1, "the bar's Compact has no pending state");
        await bar.screenshot({ path: `${OUT}/${T}-bar-compact-pending-strip.png` });
        // another conversation at 94%: its own Compact, not the first one's pending state
        await side(p).locator('a[title^="Fix the flaky retry test"], a[title^="The retry test fails"]').first().click({ timeout: 4000 }); await p.waitForTimeout(800);
        await at(p, 940_000, 59.5 * M, 3_600_000); await p.waitForTimeout(300);
        ok(await bar.getByRole("button", { name: "Compact" }).count() === 1 && await bar.getByText("Compacting…").count() === 0, "the pending state followed into another conversation");
        await p.evaluate(() => window.__again((v) => ({ ...v, activity: "Thinking", blocks: [...v.blocks, { kind: "prompt", text: "/compact" }] }))); await p.waitForTimeout(300);
        ok(await bar.getByText(/Compact/).count() === 0, "the bar's Compact while the reply runs");
      });
      // a narrow bar: nothing runs past it (its scroll width, not its text); the cache's share goes first, the context with
      // its Compact next, the warmth last
      for (const w of [1100, 960, 900, 820, 760]) await step(p, `${T}-bar-narrow-${w}`, async () => {
        await p.setViewportSize({ width: w, height: 800 }); await at(p, 940_000, 59.5 * M, 3_600_000); await p.waitForTimeout(400);
        const bar = p.locator("footer[aria-label=Status]");
        const g = await bar.evaluate((f) => { const r = f.getBoundingClientRect(), shown = [...f.querySelectorAll("*")].filter((e) => e.getBoundingClientRect().width > 0);
          return { over: f.scrollWidth - f.clientWidth, past: Math.max(...shown.map((e) => e.getBoundingClientRect().right)) - r.right, text: f.innerText.replace(/\s+/g, " ").trim() }; });
        log.push(`${T} bar ${w}: ${JSON.stringify(g)}`);
        ok(g.over <= 0 && g.past <= 0 && (/warm 59m/.test(g.text) || !/context/.test(g.text)), `the bar at ${w}: ${JSON.stringify(g)}`);
        await bar.screenshot({ path: `${OUT}/${T}-bar-narrow-${w}-strip.png` });
      });
      await p.setViewportSize({ width: 1280, height: 800 });
      await p.evaluate(() => { localStorage.setItem("tazuna.numbers", "under"); window.dispatchEvent(new Event("tz-looks")); });
      // Stats over the conversation: the Context bar (tiles) and row in the warning colour
      await step(p, `${T}-stats-context`, async () => {
        await at(p, 940_000, 59.5 * M, 3_600_000); await p.waitForTimeout(300);
        await p.locator(".tz-nums button").first().click(); await p.waitForTimeout(700);
        const sec = p.locator("section[aria-label=Stats]"), bar = await sec.locator(".bg-warn, .fill-warn").count();
        ok(bar === 1, `Stats' Context bar in the warning colour: ${bar}`);
        await sec.screenshot({ path: `${OUT}/${T}-stats-context-tiles.png` });
        await p.evaluate(() => { localStorage.setItem("tazuna.stats", "rows"); window.dispatchEvent(new Event("tz-looks")); }); await p.waitForTimeout(300);
        const row = await sec.locator("div").filter({ hasText: /^Context/ }).last().locator("span.text-warn").count();
        ok(row === 1, `Stats' Context row in the warning colour: ${row}`);
        await sec.screenshot({ path: `${OUT}/${T}-stats-context-rows.png` });
        await p.evaluate(() => { localStorage.setItem("tazuna.stats", "tiles"); window.dispatchEvent(new Event("tz-looks")); });
      });
      // a large cost in its tile (the user, 2026-11-27: "about $243.…" cut, "at API prices · not billed"): the figure steps
      // down until it fits, never cut, and the plan's words carry no middle dot
      await step(p, `${T}-stats-cost-large`, async () => {
        await p.evaluate(() => window.__again((v) => ({ ...v, cost: 1243.57, blocks: v.blocks.map((b) => (b.kind === "done" ? { ...b, cost: 1243.57, run_cost: 1243.57, estimate: true } : b)),
          calls: v.calls.map((c) => ({ ...c, cost: 1243.57, estimate: true })) }))); await p.waitForTimeout(500);
        const sec = p.locator("section[aria-label=Stats]");
        const t = await sec.evaluate((s) => { const l = [...s.querySelectorAll("div")].find((d) => d.textContent === "Cost" && d.className.includes("text-faint")), v = l.nextElementSibling;
          return { value: v.textContent, over: v.scrollWidth - v.clientWidth, size: getComputedStyle(v).fontSize, sub: v.nextElementSibling?.textContent.replace(/\s+/g, " ") ?? null }; });
        log.push(`${T} cost tile: ${JSON.stringify(t)}`);
        ok(t.over <= 0 && /^about \$1,243/.test(t.value) && t.sub === "at API prices, not billed", `the Cost tile: ${JSON.stringify(t)}`);
        await sec.screenshot({ path: `${OUT}/${T}-stats-cost-large.png` });
      });
      await esc(p);
      // Settings › General: Auto-compact, the choice at once with a spinner until the settings come back
      await step(p, `${T}-settings-autocompact`, async () => {
        await p.evaluate(() => { window.__SETTINGS_MS__ = 1500; localStorage.setItem("tazuna.settings.tab", "General"); });
        await side(p).locator("button", { hasText: "Settings" }).last().click(); await p.waitForTimeout(1900);
        const group = p.getByRole("radiogroup", { name: "Auto-compact" }), dialog = p.locator("[role=dialog][aria-label=Settings]");
        ok(await group.getByRole("radio", { name: "Default" }).getAttribute("aria-checked") === "true", "the default is not chosen at first");
        await dialog.screenshot({ path: `${OUT}/${T}-settings-default.png` });
        // (read in the page: the spinner stands 0.6 s, and a slow machine looked too late)
        const soon = await p.evaluate(async () => { const d = document.querySelector("[role=dialog][aria-label=Settings]"), x = () => [...d.querySelectorAll("[role=radiogroup][aria-label=Auto-compact] [role=radio]")].find((e) => e.innerText === "80%"); x().click(); await new Promise((r) => setTimeout(r, 200)); return [x().getAttribute("aria-checked"), d.querySelectorAll("[aria-label=Saving]").length]; });
        ok(soon.join() === "true,1", `no pending state on 80%: ${soon}`);
        await dialog.screenshot({ path: `${OUT}/${T}-settings-pending.png` });
        await p.waitForTimeout(1700);
        ok(await p.evaluate(() => window.__AUTOCOMPACT__) === 80 && await dialog.locator("[aria-label=Saving]").count() === 0 && await group.getByRole("radio", { name: "80%" }).getAttribute("aria-checked") === "true", "80% not saved");
        await dialog.screenshot({ path: `${OUT}/${T}-settings-80.png` });
        await group.getByRole("radio", { name: "Default" }).click(); await p.waitForTimeout(1900);
        ok(await p.evaluate(() => window.__AUTOCOMPACT__) === null, `the default sent as ${await p.evaluate(() => window.__AUTOCOMPACT__)}`);
        // not written: the settings come back without it, and after 6 s the row says so and shows what holds
        await p.evaluate(() => { window.__AUTOCOMPACT_FAIL__ = true; window.__SETTINGS_MS__ = 20; });
        await group.getByRole("radio", { name: "50%" }).click(); await p.waitForTimeout(6400);
        ok(await dialog.getByText("Not saved").count() === 1 && await dialog.locator("[aria-label=Saving]").count() === 0
          && await group.getByRole("radio", { name: "Default" }).getAttribute("aria-checked") === "true", "a value not written is not said");
        await dialog.screenshot({ path: `${OUT}/${T}-settings-not-saved.png` });
        // the settings coming back later with it after all: the note goes, the value shows
        await p.evaluate(() => { window.__AUTOCOMPACT_FAIL__ = false; window.__AUTOCOMPACT__ = 50; window.__TAURI_INTERNALS__.invoke("op", { tid: window.__lastView.tid, msg: { op: "settings" } }); });
        await p.waitForTimeout(300);
        ok(await dialog.getByText("Not saved").count() === 0 && await group.getByRole("radio", { name: "50%" }).getAttribute("aria-checked") === "true", "a late reply with the value left the note");
        await p.evaluate(() => { window.__AUTOCOMPACT__ = null; });
      });
      await esc(p);
      // the Changes section's branch: a long one wraps under itself, nothing cut, at 300 and at 260
      await step(p, `${T}-branch`, async () => {
        await side(p).locator('a[title^="Fix the flaky retry test"], a[title^="The retry test fails"]').first().click({ timeout: 4000 }); await p.waitForTimeout(800);
        await p.evaluate(() => window.__pr({ number: 42, title: "Offer retry backoff for long-running uploads", state: "OPEN", headRefName: "fix/offer-retry-backoff-for-long-running-uploads-section", baseRefName: "main", statusCheckRollup: [], reviews: [], comments: [] }));
        if (!(await p.locator("aside[aria-label='The work']").count())) { await p.evaluate(() => document.querySelector("main > header button[data-panel=true]").click()); await p.waitForTimeout(450); }
        for (const w of [300, 260]) {
          if (w === 260) { await p.locator("[role=separator][aria-label='Width of the work panel']").focus(); await p.keyboard.press("Home"); await p.waitForTimeout(300); }
          const b = await p.evaluate(() => { const e = [...document.querySelectorAll("aside[aria-label='The work'] div.font-mono")].find((d) => d.textContent.includes(" → ")), a = document.querySelector("aside[aria-label='The work']");
            const r = e.getBoundingClientRect(), ar = a.getBoundingClientRect(); return { text: e.textContent, lines: Math.round(r.height / parseFloat(getComputedStyle(e).lineHeight)), over: e.scrollWidth - e.clientWidth, past: r.right - ar.right }; });
          log.push(`${T} branch at ${w}: ${JSON.stringify(b)}`);
          ok(b.text === "fix/offer-retry-backoff-for-long-running-uploads-section → main" && b.lines >= 2 && b.over <= 0 && b.past <= 0, `the branch at ${w}: ${JSON.stringify(b)}`);
          // the section with a margin round it, so its right edge shows whole
          const bb = await p.locator("aside[aria-label='The work'] section").filter({ hasText: "Changes" }).first().boundingBox();
          await p.screenshot({ path: `${OUT}/${T}-branch-${w}.png`, clip: { x: bb.x - 12, y: bb.y - 8, width: bb.width + 24, height: bb.height + 16 } });
        }
        await p.locator("[role=separator][aria-label='Width of the work panel']").focus(); await p.keyboard.press("Enter"); await p.waitForTimeout(200);
      });
      if (p.errs.length) log.push(`FAIL ${T} page errors: ${p.errs.join(" | ")}`);
      await ctx.close();
    }
    if (process.env.ONLY === "ctx") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }

  // own-loop compaction (2026-11-27; ONLY=cmp: these alone): an own-loop conversation (no Claude cache) on a known window,
  // no Compact at 84%; from 85% the warning colour and Compact, its pending state, none while the reply runs; after it the
  // context the summary left, the divider in the conversation and the summary call's row on the receipt; a mid-run
  // compaction's divider under the turn; the status bar's Compact; a window not known (a local model): no share, no Compact
  if (!process.env.ONLY || process.env.ONLY === "cmp") {
    const ok = (c, what) => { if (!c) throw new Error(what); };
    const LC = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T);
      T.emit = (e, p) => { if (p?.msg?.type === "view") window.__lastView = p; return emit(e, p); };
      window.__again = (f) => { const { tid, msg } = window.__lastView; T.view(tid, f({ ...msg, from: 0 })); }; })();`;
    const DS = "deepseek-v4.1-flash", NOTICE = "── context compacted: earlier turns are now a summary ──";
    const run = (b) => ({ kind: "done", ok: true, secs: 41, turns: 6, cost: 0.0213, run_cost: 0.0213, usage: { input: 52_000, cache_write: 0, cache_read: 888_000, output: 2_100 }, stopped: false,
      model: DS, plan: false, provider: "SubRouter", price_m: [0.15, 0.003, 0.6], ...b });
    // the conversation on the own loop at `c` tokens of a 1M window (the view's compact: its engine lists /compact), between replies
    const own = (p, c, more = {}) => p.evaluate(([c, more, DS, run]) => window.__again((v) => ({ ...v, model: DS, effort: "high", activity: "Done", context: c, context_window: 1_000_000,
      cache: null, compact: true, cost: 0.0213, usage: run.usage, blocks: [{ kind: "prompt", text: "Names for a grey cat" }, { kind: "text", text: "Ash, Smoke, Pebble, Earl Grey.", live: false }, run],
      calls: [{ block: 1, fresh: 52_000, cached: 888_000, out: 2_100, cost: 0.0213, first_ms: 900, tps: 120, total_ms: 18_000, model: DS, provider: "SubRouter" }], ...more })), [c, more, DS, run({})]);
    const strip = (p) => p.evaluate(() => { const g = document.querySelector(".tz-nums"); if (!g) return null;
      const pct = [...g.querySelectorAll("span")].find((e) => /^\d+%$/.test(e.textContent.trim())), compact = [...g.querySelectorAll("button")].find((b) => /^Compact/.test(b.textContent.trim()));
      const warm = [...g.querySelectorAll("button")].find((b) => /^(warm|cold)/.test(b.textContent.trim()));
      return { text: g.innerText.replace(/\s+/g, " ").trim(), over: g.scrollWidth - g.clientWidth, pct: pct && getComputedStyle(pct).color, compact: compact ? compact.innerText.trim() : null,
        title: compact?.title ?? null, warm: !!warm }; });
    const colour = (p, c) => p.evaluate((c) => { const d = document.createElement("i"); d.style.color = c; document.body.append(d); const r = getComputedStyle(d).color; d.remove(); return r; }, c);
    const box = (p, name) => p.locator("[data-composer]").screenshot({ path: `${OUT}/${name}.png` });
    // the reading column from its last messages to the box: the divider and the strip in one picture
    const column = async (p, name) => { const b = await p.locator("[data-composer]").boundingBox();
      const top = await p.evaluate(() => { const m = [...document.querySelectorAll("[data-msg]")].slice(-4); return m.length ? m[0].getBoundingClientRect().top : 0; });
      const y = Math.max(0, Math.floor(top) - 16); await p.screenshot({ path: `${OUT}/${name}.png`, clip: { x: b.x - 20, y, width: b.width + 40, height: b.y + b.height + 10 - y } }); };
    for (const theme of ["dark", "light"]) {
      const T = `cmp-${theme[0]}`, [ctx, p] = await ctxOf({ theme, extra: LC, scale: 2, sheet: true });
      const warn = await colour(p, "var(--warn)");
      await open(p, "Names for a grey cat");
      await step(p, `${T}-84`, async () => {
        await own(p, 840_000); await p.waitForTimeout(300);
        const s = await strip(p); log.push(`${T} 84: ${JSON.stringify(s)}`);
        ok(!s.compact && s.pct !== warn && !s.warm && s.over <= 0 && /84%/.test(s.text), `84%: ${JSON.stringify(s)}`);
        await box(p, `${T}-84-box`);
      });
      await step(p, `${T}-94`, async () => {
        await own(p, 940_000); await p.waitForTimeout(300);
        const s = await strip(p); log.push(`${T} 94: ${JSON.stringify(s)}`);
        ok(s.compact === "Compact" && s.title === "Summarise the conversation to free context (/compact)" && s.pct === warn && !s.warm && s.over <= 0, `94%: ${JSON.stringify(s)}`);
        await box(p, `${T}-94-box`);
      });
      await step(p, `${T}-pending`, async () => {
        await p.locator(".tz-nums button").filter({ hasText: "Compact" }).click(); await p.waitForTimeout(150);
        const s = await strip(p), sent = await p.evaluate(() => window.__SENT__.filter(([c]) => c === "send").pop());
        ok(s.compact === "Compacting…" && sent?.[1]?.text === "/compact" && sent[1].draft == null, `pending: ${JSON.stringify(s)} sent ${JSON.stringify(sent)}`);
        await box(p, `${T}-pending-box`);
      });
      // the summary call runs (the view's `compacting`): "Compacting…" in Compact's place, and the working row says so too
      await step(p, `${T}-running`, async () => {
        await p.evaluate(() => window.__again((v) => ({ ...v, activity: "Thinking", compacting: true, blocks: [...v.blocks, { kind: "prompt", text: "/compact" }] }))); await p.waitForTimeout(300);
        const s = await strip(p); ok(s.compact === "Compacting…", `Compact while the summary runs: ${JSON.stringify(s)}`);
        const row = await p.evaluate(() => document.querySelector("[role=status]")?.innerText.replace(/\s+/g, " ") ?? "");
        log.push(`${T} running: ${row}`);
        ok(/^compacting/.test(row) && !/thinking/.test(row), `the working row: "${row}"`);
        await column(p, `${T}-running-column`);
      });
      // done: the context the summary left (compact_boundary's post_tokens), the divider, the call's row on the receipt
      await step(p, `${T}-done`, async () => {
        await p.evaluate(([DS, NOTICE, done]) => window.__again((v) => ({ ...v, activity: "Done", compacting: false, live: null, context: 31_240, cost: 0.0295,
          blocks: [...v.blocks, { kind: "notice", text: NOTICE, error: false }, done],
          calls: [...v.calls, { block: v.blocks.length, fresh: 6_100, cached: 934_000, out: 1_650, cost: 0.0082, first_ms: 2100, tps: 95, total_ms: 19_500, model: DS, provider: "SubRouter", role: "Compaction" }] })),
          [DS, NOTICE, run({ secs: 21, turns: 1, cost: 0.0082, run_cost: 0.0082, usage: { input: 6_100, cache_write: 0, cache_read: 934_000, output: 1_650 } })]);
        await p.waitForTimeout(400);
        const s = await strip(p); log.push(`${T} done: ${JSON.stringify(s)}`);
        ok(!s.compact && s.pct !== warn && /^32\.9k of 1M 3%/.test(s.text), `after compaction: ${JSON.stringify(s)}`);
        const divider = await p.locator("[data-msg]").filter({ hasText: /^Context compacted$/ }).count();
        ok(divider === 1, `the divider: ${divider}`);
        const dots = await p.evaluate(() => [...document.querySelectorAll("[data-msg]")].map((e) => e.innerText).filter((t) => t.includes("·")));
        ok(!dots.length, `a middle dot: ${dots}`);
        await column(p, `${T}-done-column`);
      });
      await step(p, `${T}-receipt`, async () => {
        await p.getByTitle(/^The receipt:/).last().click(); await p.waitForTimeout(500);
        const t = await p.evaluate(() => [...document.querySelectorAll(".tz-slip")].pop()?.innerText ?? "");
        log.push(`${T} receipt: ${t.replace(/\s+/g, " ")}`);
        ok(/Compaction/.test(t) && !/Answer/.test(t), `the receipt: ${t}`);
        const s = await p.locator(".tz-slip").last().boundingBox(); await p.screenshot({ path: `${OUT}/${T}-receipt-slip.png`, clip: { x: s.x - 12, y: s.y - 8, width: s.width + 24, height: s.height + 16 } });
        await p.getByTitle(/^The receipt:/).last().click(); await p.waitForTimeout(400);
      });
      // compacting inside a run: the turn's fold says "Compacting" while the summary runs
      await step(p, `${T}-mid-run-compacting`, async () => {
        await p.evaluate(() => window.__again((v) => ({ ...v, activity: "Thinking", compacting: true, blocks: [...v.blocks, { kind: "prompt", text: "Now add a test for the names" },
          { kind: "tool", id: "r1", name: "read", input: { path: "cat_names.py" }, result: "NAMES = [...]", error: false, secs: 0.1, running: false }] }))); await p.waitForTimeout(400);
        // (its last fold with a clock: a step under it has one of its own)
        const fold = await p.evaluate(() => [...document.querySelectorAll("[data-msg] button[aria-expanded]")].map((b) => b.innerText.replace(/\s+/g, " ").trim()).filter((t) => /\d s\b/.test(t)).pop() ?? "");
        log.push(`${T} mid-run compacting: ${fold}`);
        ok(/^Compacting/.test(fold), `the fold: "${fold}"`);
        await column(p, `${T}-mid-run-compacting-column`);
      });
      // compacted inside a run: the divider under the turn, its steps above it, the run going on
      await step(p, `${T}-mid-run`, async () => {
        await p.evaluate(([DS, NOTICE]) => window.__again((v) => ({ ...v, activity: "Thinking", compacting: false, context: 28_900, blocks: [...v.blocks.slice(0, -2), { kind: "prompt", text: "Now add a test for the names" },
          { kind: "tool", id: "r1", name: "read", input: { path: "cat_names.py" }, result: "NAMES = [...]", error: false, secs: 0.1, running: false },
          { kind: "notice", text: NOTICE, error: false },
          { kind: "tool", id: "r2", name: "read", input: { path: "cat_names.py" }, result: "NAMES = [...]", error: false, secs: 0.1, running: false }] })), [DS, NOTICE]); await p.waitForTimeout(400);
        // the turn's steps before the divider above it (done there), the rest of it below, still at work
        const order = await p.evaluate(() => [...document.querySelectorAll("[data-msg]")].slice(-4).map((e) => e.innerText.split("\n")[0].replace(/\s+/g, " ")));
        log.push(`${T} mid-run: ${JSON.stringify(order)}`);
        ok(order[0] === "Now add a test for the names" && /^Worked/.test(order[1]) && order[2] === "Context compacted" && /^Working/.test(order[3]), `mid-run order: ${JSON.stringify(order)}`);
        await column(p, `${T}-mid-run-column`);
      });
      // then a failed auto-compaction, the answer and the turn's end: all under the divider, in that order
      await step(p, `${T}-failed`, async () => {
        await p.evaluate(([done]) => window.__again((v) => ({ ...v, activity: "Done", blocks: [...v.blocks, { kind: "notice", text: "Compaction failed: HTTP 500: upstream error", error: true },
          { kind: "text", text: "Added three tests for the names.", live: false }, done] })), [run({ secs: 64, turns: 4 })]); await p.waitForTimeout(400);
        const tail = await p.evaluate(() => [...document.querySelectorAll("[data-msg]")].slice(-3).map((e) => e.innerText.replace(/\s+/g, " ")));
        log.push(`${T} failed: ${JSON.stringify(tail)}`);
        const below = tail[2] ?? "";
        // the /compact turn's cost line above stays in the flow, under the divider, never over the next message
        const overlap = await p.evaluate(() => { const ms = [...document.querySelectorAll("[data-msg]")], u = ms.find((e) => e.innerText.startsWith("Now add a test for the names"));
          const line = [...document.querySelectorAll("[data-msg] button[title^='The receipt:']")].map((b) => b.getBoundingClientRect()), r = u?.getBoundingClientRect();
          return r ? line.filter((b) => b.bottom > r.top && b.top < r.bottom && b.width > 0).length : -1; });
        ok(overlap === 0, `a cost line over the next message: ${overlap}`);
        // (in a block its notes come after its answer, as always)
        ok(tail[1] === "Context compacted" && ["read 1 file", "Compaction failed: HTTP 500: upstream error", "Added three tests", "2.1k out"].every((t) => below.includes(t))
          && !/Compaction failed|Added three tests|2\.1k out/.test(tail[0]), `the order: ${JSON.stringify(tail)}`);
        await column(p, `${T}-failed-column`);
      });
      // a window the request may fill only part of (Claude on Messages asks 64k out of 200k): the share of 136k, and
      // the hover says both
      await step(p, `${T}-usable`, async () => {
        await own(p, 120_000, { model: "claude-haiku-4.5", context_window: 136_000, context_window_full: 200_000 }); await p.waitForTimeout(300);
        const s = await strip(p), title = await p.evaluate(() => document.querySelector(".tz-nums button")?.title ?? "");
        log.push(`${T} usable: ${JSON.stringify(s)} "${title}"`);
        ok(/^122\.1k of 136k 90%/.test(s.text) && /^Compact/.test(s.compact ?? "") && title.startsWith("Context: 122.1k of 136k usable (200k window), 90%") && !title.includes("·"), `usable: ${JSON.stringify(s)} "${title}"`);
        await box(p, `${T}-usable-box`);
        await p.locator(".tz-nums button").first().click(); await p.waitForTimeout(700);
        const sub = await p.evaluate(() => document.querySelector("section[aria-label=Stats]")?.innerText.replace(/\s+/g, " ") ?? "");
        log.push(`${T} usable stats: ${sub}`);
        ok(sub.includes("of 136k usable (200k window)"), `Stats: "${sub}"`);
        const sec = p.locator("section[aria-label=Stats]"); await sec.screenshot({ path: `${OUT}/${T}-usable-stats.png` });
        await esc(p);
      });
      // the status bar's Compact on the own loop, the same pending state
      await step(p, `${T}-bar`, async () => {
        await toBar(p); await own(p, 940_000); await p.waitForTimeout(300);
        const bar = p.locator("footer[aria-label=Status]"), t = (await bar.innerText()).replace(/\s+/g, " ");
        ok(/context 94% of 1M/.test(t) && await bar.getByRole("button", { name: "Compact" }).count() === 1 && !/warm|cold/.test(t), `the bar: "${t}"`);
        await bar.screenshot({ path: `${OUT}/${T}-bar-strip.png` });
        await bar.getByRole("button", { name: "Compact" }).click(); await p.waitForTimeout(150);
        ok(await bar.getByText("Compacting…").count() === 1, "the bar's pending state");
        await bar.screenshot({ path: `${OUT}/${T}-bar-pending-strip.png` });
        await p.evaluate(() => { localStorage.setItem("tazuna.numbers", "under"); window.dispatchEvent(new Event("tz-looks")); });
      });
      // a model whose window is not known (a local one): the context alone, no share and no Compact
      await step(p, `${T}-no-window`, async () => {
        await own(p, 940_000, { model: "qwen3.8-flash", context_window: null }); await p.waitForTimeout(300);
        const s = await strip(p); log.push(`${T} no window: ${JSON.stringify(s)}`);
        ok(!s.compact && !s.pct && /^942\.1k tokens \$/.test(s.text), `no window: ${JSON.stringify(s)}`);
        await box(p, `${T}-no-window-box`);
      });
      if (p.errs.length) log.push(`FAIL ${T} page errors: ${p.errs.join(" | ")}`);
      await ctx.close();
      // on one ground, Work open: its Stats say all the message box said, the warmth and, nearly full, Compact, and the box
      // says nothing then (the offer was lost with Work open for a day, 2027-01-01); shut, the figures are back at the box
      const [c2, q] = await ctxOf({ theme, w: 1440, h: 900, extra: LC, sheet: false });
      const at = () => q.evaluate(() => { const g = document.querySelector("[data-composer] .tz-nums"), s = document.querySelector(".tz-dock section[aria-label=Stats]"), h = (t) => [...document.querySelectorAll("main > header button")].find((b) => t.test(b.getAttribute("aria-label") ?? ""));
        return { box: !!g && g.getBoundingClientRect().height > 0 && getComputedStyle(g).visibility === "visible", stats: s?.innerText.replace(/\s+/g, " ").trim() ?? null, side: !!document.querySelector("aside[aria-label='Side chat']"), panel: h(/work panel/)?.getAttribute("aria-pressed") ?? null, chat: h(/^Side chat/)?.getAttribute("aria-label") ?? null }; });
      await step(q, `${T}-work-stats`, async () => { await open(q, "Names for a grey cat"); await own(q, 300_000); let rest = await at(); for (let i = 0; i < 20 && !rest.box; i++) { await q.waitForTimeout(100); rest = await at(); } await panelUp(q); await q.waitForTimeout(500);
        const calm = await at(); await own(q, 940_000); await q.waitForTimeout(300); const near = await at();
        await own(q, 300_000, { cache: { ttl_ms: 3_600_000, warm_until: Date.now() + 2_400_000, rebuild: 300_000, rebuild_usd: null, plan: false } }); await q.waitForTimeout(300); const warm = await at(); log.push(`${T} Work's Stats: ${JSON.stringify([rest, calm, near, warm])}`);
        ok(rest.box && !calm.box && /30% used/.test(calm.stats) && !/Compact|warm/.test(calm.stats) && !near.box && /94% used Compact/.test(near.stats) && /cache warm \d+m/.test(warm.stats), `Work's Stats: ${JSON.stringify([rest, calm, near, warm])}`); });
      // a side chat leaves the panel's button where it is; the button puts it aside, its own brings it back with its words
      await step(q, `${T}-side-aside`, async () => { const press = async (t) => { await q.locator(`main > header button[aria-label${t}]`).click(); await q.waitForTimeout(500); };
        await press("*='work panel'"); const shut = await at(); await press("^='Side chat'"); const open2 = await at();
        await q.getByRole("textbox", { name: "Side message" }).fill("And shorter ones"); await press("*='work panel'"); const aside = await at(); await press("^='Side chat'"); const back = await at(), words = await q.getByRole("textbox", { name: "Side message" }).inputValue();
        ok(shut.box && !shut.stats && open2.side && open2.box && open2.panel === "false" && !aside.side && aside.stats && /still open/.test(aside.chat) && back.side && !back.stats && words === "And shorter ones", `aside: ${JSON.stringify([shut, open2, aside, back, words])}`); });
      // a whole page over the conversation: nothing of what stands at the right shows through the ground it stands on, and it is
      // there as it was afterwards (a side chat lay half under Automations, 758 px wide, and Work under Review, 2027-01-01)
      await step(q, `${T}-under-page`, async () => { const seen = (l) => q.evaluate((l) => { const e = document.querySelector(`aside[aria-label='${l}']`), r = e?.getBoundingClientRect(); return e ? [getComputedStyle(e).visibility, Math.round(r.width), Math.round(r.left)] : null; }, l), out = [];
        for (const what of ["Side chat", "The work"]) { if (what === "The work") { await q.locator("main > header button[aria-label*='work panel']").click(); await q.waitForTimeout(500); }
          const was = await seen(what); await side(q).getByRole("button", { name: /^Automations/ }).first().click(); await q.waitForTimeout(600); const under = await seen(what), page = await q.locator("section[aria-label=Automations]").count();
          await q.screenshot({ path: `${OUT}/${T}-under-page-${what.replace(/ /g, "-")}.png` }); await esc(q); await q.waitForTimeout(500); out.push([was, under, page, await seen(what)]); }
        ok(out.every(([was, under, page, back]) => was?.[0] === "visible" && page === 1 && under[0] === "hidden" && under[1] === was[1] && back.join() === was.join()), `under Automations: ${JSON.stringify(out)}`); });
      await c2.close();
    }
    if (process.env.ONLY === "cmp") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  // review 14, a step's insides (ONLY=steps: these alone; review/mock.js "Order the summary lines"): every kind of step
  // unfolded, its code drawn as code: a read's numbers in a gutter (none in a copy) and its long lines hanging under their
  // indent in the code's column, a printed file (`sed -n 1,40p x.ts` after a cd into a folder of the project, said "in …")
  // and a numbered search coloured by the file's language, an edit and a multi-edit as diffs (rows tinted, changed words
  // marked, numbered from the turn's diff as the review pane numbers the same lines, the "updated successfully" hidden), a
  // new file with its numbers, a Python and a YAML read, a cd into the project
  // left out; in both themes, under every accent, in the approval card (edit, multi-edit, write), and the review pane on
  // the same rows (a click on a line still comments)
  if (!process.env.ONLY || process.env.ONLY === "steps") {
    const ok = (c, what) => { if (!c) throw new Error(what); };
    // a check whose picture is its own element's (no page shot beside it)
    const check = async (name, fn) => { try { await fn(); log.push(`ok ${name}`); } catch (e) { log.push(`FAIL ${name}: ${String(e).split("\n")[0]}`); } };
    const shot = async (p, el, name) => { await el.evaluate((e) => e.scrollIntoView({ block: "center" })); await p.mouse.move(2, 2); await p.waitForTimeout(150); await el.screenshot({ path: `${OUT}/${name}.png` }); };
    // what a copy of a box takes: its text as selected, the gutters' numbers and signs drawn by CSS left out
    const copied = (el) => el.evaluate((e) => { const s = getSelection(); s.selectAllChildren(e); const t = s.toString(); s.removeAllRanges(); return t; });
    const guts = (el) => el.locator(".tz-gut").evaluateAll((g) => g.map((e) => e.dataset.n).filter(Boolean));
    // each code row's numbers ("old/new"), its sign and its text: a step's and the review pane's alike (CodeRow)
    const rowNums = (el) => el.evaluate((e) => [...e.querySelectorAll("div:has(> .tz-gut)")].map((r) => { const g = [...r.querySelectorAll(":scope > .tz-gut")].map((x) => x.dataset.n ?? "");
      return [g.slice(0, -1).join("/"), g.at(-1), r.querySelector(":scope > span.flex-1")?.textContent ?? ""]; }));
    // the contrast of every coloured text in a diff's tinted rows (their tokens, signs, marked words) against what is under it:
    // the card, the row's tint, a mark's over it, composited in a canvas as the screen does; the lowest, and where
    const lowest = (box) => box.evaluate((root) => {
      const c = document.createElement("canvas").getContext("2d", { willReadFrequently: true }); c.canvas.width = c.canvas.height = 1;
      const px = (...fills) => { c.clearRect(0, 0, 1, 1); for (const f of fills) { c.fillStyle = "#000"; c.fillStyle = f; c.fillRect(0, 0, 1, 1); } return [...c.getImageData(0, 0, 1, 1).data].slice(0, 3); };
      const L = (p) => { const [r, g, b] = p.map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
      const ratio = (a, b) => { const [h, l] = [L(a), L(b)].sort((x, y) => y - x); return (h + 0.05) / (l + 0.05); };
      const card = getComputedStyle(root).backgroundColor;
      let low = { ratio: 99, what: "" };
      for (const row of root.querySelectorAll(".bg-diff-add, .bg-diff-del")) for (const el of [...row.querySelectorAll("span[class*=tok-], mark, .tz-gut")]) {
        if (el.classList.contains("tz-gut") && !el.dataset.n) continue;
        const under = [card, getComputedStyle(row).backgroundColor, ...(el.closest("mark") ? [getComputedStyle(el.closest("mark")).backgroundColor] : [])];
        const r = ratio(px(getComputedStyle(el).color), px(...under));
        if (r < low.ratio) low = { ratio: Math.round(r * 100) / 100, what: `${el.tagName.toLowerCase()}.${el.className} "${el.textContent || el.dataset.n}"` };
      }
      return { ...low, inMarks: root.querySelectorAll("mark span").length };
    });
    const KINDS = ["read-ts", "sed-ts", "grep-ts", "edit", "multi-edit", "write", "read-py", "read-yaml", "cd-project", "deep-path"];
    for (const theme of ["dark", "light"]) {
      const T = `steps-${theme[0]}`, [ctx, p] = await ctxOf({ theme, w: 1280, h: 900 });
      const rows = p.locator("[data-msg] button:has(svg.lucide-chevron-right)"), at = (k) => rows.nth(KINDS.indexOf(k) + 1).locator("xpath=../..");
      const stepRows = []; // the edit's and the multi-edit's numbered rows, for the review pane's
      await step(p, `${T}-unfolded`, async () => {
        await open(p, "Order the summary lines");
        await p.getByRole("button", { name: /^Worked/ }).first().click(); await p.waitForTimeout(300);
        for (let i = 1; i <= KINDS.length; i++) { await rows.nth(i).click(); await p.waitForTimeout(60); }
        await p.waitForTimeout(300);
      });
      for (const k of KINDS) await check(`${T}-${k}`, async () => {
        const el = at(k), text = await el.innerText();
        if (k === "read-ts") {
          const code = el.locator(".border-line.bg-card");
          ok(JSON.stringify(await guts(code)) === JSON.stringify(["88", "89", "90", "91", "92", "93", "94", "95"]), `the read's gutter: ${await guts(code)}`);
          const c = (await copied(code)).replace(/^\n/, ""); // (Chromium begins a whole box with a line break)
          ok(c.startsWith("  // A hold") && !/\b88\b/.test(c), `a copy of the read takes its numbers: ${c.slice(0, 60)}`);
          // the long comment wraps under its indent, in the code's column: its second line starts right of its first and of the gutter
          const wrap = await code.locator(".tok-comment").first().evaluate((e) => { const r = document.createRange(); r.selectNodeContents(e); const rs = [...r.getClientRects()];
            const gut = e.closest(".flex").querySelector(".tz-gut").getBoundingClientRect(); return { lines: rs.length, first: rs[0].left, second: rs[1]?.left, gut: gut.right }; });
          ok(wrap.lines >= 2 && wrap.second > wrap.first && wrap.second > wrap.gut + 20, `the read's long line: ${JSON.stringify(wrap)}`);
        }
        if (k === "sed-ts") {
          const given = el.locator("[title]").filter({ hasText: "$ sed" }).first();
          ok((await given.innerText()).startsWith("in src/routes/orders $ sed -n 1,40p summary.unit.ts") && (await given.getAttribute("title")).startsWith('cd "/Users/x/api-gateway/src/routes/orders" && sed'), `the command: ${await given.innerText()}`);
          ok(await el.locator(".bg-card .tok-keyword").count() > 3 && await el.locator(".bg-card .tok-string").count() > 3 && !(await guts(el)).length, "the printed file is not coloured as TypeScript, or has a gutter");
        }
        if (k === "grep-ts") ok(JSON.stringify(await guts(el.locator(".bg-card"))) === '["141","156"]' && await el.locator(".bg-card .tok-keyword").count() > 2, `the search's gutter: ${await guts(el)}`);
        if (k === "edit" || k === "multi-edit") {
          ok(!/updated successfully|Applied 2 edits/.test(text), `${k}: its result that only says it worked shows`);
          const box = el.locator(".bg-card").first(), add = box.locator(".bg-diff-add").first();
          ok(await box.locator(".bg-diff-del").count() >= 1 && await add.count(), `${k}: no tinted rows`);
          const tint = await add.evaluate((e) => [getComputedStyle(e).backgroundColor, getComputedStyle(e.closest(".bg-card")).backgroundColor]);
          ok(tint[0] !== tint[1] && !/rgba\(0, 0, 0, 0\)|transparent/.test(tint[0]), `${k}: the row's tint ${tint}`);
          ok(!/^[+−-]/m.test(await copied(box)), `${k}: a copy takes the signs`);
          // every coloured text on a tinted row reads 4.5:1, a marked word in ink 7:1 (review of review 14: tokens in a mark fell to 3.0)
          const low = await lowest(box);
          ok(low.ratio >= 4.5 && !low.inMarks, `${k}: ${JSON.stringify(low)}`);
          const marked = await box.locator("mark").first().evaluate((m) => getComputedStyle(m).color === getComputedStyle(document.body).color);
          ok(marked, `${k}: a marked word is not in ink`);
          log.push(`${theme} ${k} lowest contrast on a tinted row ${low.ratio} (${low.what})`);
          if (k === "edit") ok((await box.locator("mark.bg-diff-add-word").innerText()).includes("sortSummaryLines"), "the edit's changed words are not marked");
          // numbered from the turn's diff (review/mock.js answers the review's op): old on removed and unchanged lines, new on added and unchanged ones
          const nums = await rowNums(box);
          const wantNums = k === "edit" ? ["2/", "/2"] : ["174/178", "175/", "/179", "176/180", "2/", "/2", "/3", "/4", "/5", "/6"];
          ok(JSON.stringify(nums.map((r) => r[0])) === JSON.stringify(wantNums), `${k}: its numbers ${nums.map((r) => r[0])}`);
          stepRows.push(...nums);
          if (k === "multi-edit") ok(await box.locator(":scope > div").count() === 2, "the multi-edit is not two pieces");
        }
        if (k === "write") {
          ok(text.includes("new file, 10 lines") && (await guts(el)).join(",") === "1,2,3,4,5,6,7,8,9,10" && !text.includes("created successfully"), `the write: ${text.slice(0, 120)}`);
          // its blank lines copy as nothing, not a space
          const c = await copied(el.locator(".bg-card"));
          ok(c.includes("as const;\n\nexport type") && !/\n[ \u200b]+\n/.test(c), `a copy of the write: ${JSON.stringify(c.slice(0, 160))}`);
        }
        if (k === "read-py") ok((await el.locator(".tok-comment").allInnerTexts()).some((t) => t.startsWith("# next to this script")), "the Python comment is not a comment");
        if (k === "read-yaml") ok((await el.locator(".tok-comment").allInnerTexts()).some((t) => t.startsWith("# runs on every push")), "the YAML comment is not a comment");
        if (k === "cd-project") ok(/^\$ npm test -- summary/.test(await el.locator("[title]").filter({ hasText: "$ npm" }).first().innerText()), `the cd into the project shows: ${text}`);
        if (k === "deep-path") {
          // the folder cut from its left, the file name whole, the whole path on hover
          const cut = await rows.nth(KINDS.indexOf(k) + 1).locator("[title$='SummaryLineDetailBadge.tsx']").evaluate((e) => {
            const [dir, name] = e.children; return { dir: dir.scrollWidth > dir.clientWidth + 1, name: name.scrollWidth <= name.clientWidth + 1, title: e.title, left: getComputedStyle(dir).direction }; });
          ok(cut.dir && cut.name && cut.left === "rtl" && cut.title.startsWith("/Users/x/api-gateway/packages/"), `the deep path: ${JSON.stringify(cut)}`);
        }
        await shot(p, el, `${T}-${k}-step`);
      });
      // the tints are the result colours', whatever the accent: an edit and a multi-edit under each
      await check(`${T}-accents`, async () => {
        for (const accent of ["ai", "indigo", "jade", "amber", "rose", "graphite"]) {
          await p.evaluate((a) => { document.documentElement.dataset.accent = a; }, accent);
          const a = await at("edit").boundingBox(), b = (await at("multi-edit").evaluate((e) => (e.scrollIntoView({ block: "center" }), 0)), await at("multi-edit").boundingBox());
          const top = (await at("edit").boundingBox()).y;
          await p.mouse.move(2, 2); await p.waitForTimeout(100);
          await p.screenshot({ path: `${OUT}/${T}-accent-${accent}.png`, clip: { x: b.x - 4, y: Math.max(0, top - 4), width: b.width + 8, height: b.y + b.height - top + 8 } });
          ok(a && b, "no edit steps");
        }
        await p.evaluate(() => { delete document.documentElement.dataset.accent; });
      });
      // the approval card: what would change, as the step draws it, under the file's path from the project
      for (const kind of ["edit", "multi", "write"]) await step(p, `${T}-approval-${kind}`, async () => {
        await p.evaluate((k) => window.__STEPS__.ask(k), kind); await p.waitForTimeout(400);
        const card = p.locator("[data-asking]");
        await card.getByText("Allow this edit?").waitFor({ timeout: 4000 });
        const t = await card.innerText();
        ok(t.includes("src/routes/orders/") && !t.includes("/Users/x/api-gateway"), `the card's path: ${t.slice(0, 120)}`);
        // before its result a write may be over a file: "whole file", never "new file" (review of review 14)
        ok(kind === "write" ? t.includes("whole file, 10 lines") && !t.includes("new file") : await card.locator(".bg-diff-add").count() > 0, `the card's change: ${t.slice(0, 200)}`);
        await card.screenshot({ path: `${OUT}/${T}-approval-${kind}-card.png` });
      });
      // a path outside the project, long: wrapped in the card, its "~/" kept (it was cut from the left and read as inside)
      await step(p, `${T}-approval-far`, async () => {
        await p.evaluate(() => window.__STEPS__.ask("far")); await p.waitForTimeout(400);
        const card = p.locator("[data-asking]"), path = card.locator("[title$='config.ts']").first();
        await card.getByText("Allow this edit?").waitFor({ timeout: 4000 });
        const t = await path.innerText(), cut = await path.evaluate((e) => e.scrollWidth > e.clientWidth + 1);
        ok(t.replace(/\s/g, "") === "~/other-app/src/features/settings/components/forms/advanced/sections/billing/config.ts" && !cut, `the far path: ${t} (cut ${cut})`);
        await card.screenshot({ path: `${OUT}/${T}-approval-far-card.png` });
      });
      // one minified line of 476 KB in the card: drawn plain, at once (it took 32 s)
      await step(p, `${T}-approval-huge`, async () => {
        const ms = await p.evaluate(async () => { const t0 = performance.now(); window.__STEPS__.ask("huge");
          for (let i = 0; i < 400 && !document.querySelector("[data-asking] [title$='vendor.min.js']"); i++) await new Promise((r) => setTimeout(r, 5));
          await new Promise((r) => requestAnimationFrame(() => setTimeout(r, 0))); return performance.now() - t0; });
        const card = p.locator("[data-asking]");
        ok(ms < 1500 && !(await card.locator("span[class*=tok-]").count()) && (await card.innerText()).includes("whole file, 1 line"), `the huge write took ${Math.round(ms)} ms`);
        log.push(`${theme} a 476 KB one-line write in the card: ${Math.round(ms)} ms`);
      });
      // the review pane on the shared rows: its numbers, tints and marks as before, and a click on a line still comments
      await step(p, `${T}-review-pane`, async () => {
        await p.evaluate(() => window.__STEPS__.done()); await p.waitForTimeout(400);
        await p.getByTitle(/Go through this turn/).first().click(); await p.waitForTimeout(600);
        const pane = p.locator("section[aria-label='Review changes']");
        ok(await pane.locator(".bg-diff-add").count() > 3 && await pane.locator("mark.bg-diff-add-word").count() > 0, "the review's rows lost their tints or marks");
        const first = pane.locator("[aria-label^='Comment on line']").first();
        ok(!/^\s*\d/.test(await copied(first)), "a copy of the review's line takes its number");
        // the steps' numbers are the pane's for the same lines
        const paneRows = await rowNums(pane);
        for (const [n, sign, text] of stepRows) ok(paneRows.some((r) => r[0] === n && r[1] === sign && r[2] === text), `the step's ${n} ${sign} ${text.slice(0, 40)} is not the review's`);
        ok(stepRows.length === 12, `the steps' numbered rows: ${stepRows.length}`);
        await first.click(); await p.waitForTimeout(200);
        ok(await pane.locator("textarea").count() === 1, "a click on the review's line wrote no comment");
        await p.screenshot({ path: `${OUT}/${T}-review-pane-comment.png` });
        await pane.locator("textarea").press("Escape"); await p.waitForTimeout(150);
      });
      await ctx.close();
    }
    if (process.env.ONLY === "steps") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok"); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  }
  const rows = [];
  // (ONLY=main: what comes after these rows, alone)
  for (const [mac, theme, w, h] of (process.env.ONLY === "main" ? [] : [true, false]).flatMap((mac) => ["dark", "light"].flatMap((theme) => (mac ? [[1440, 900], [1280, 800], [960, 600], [760, 640]] : [[1440, 900], [960, 600]]).map(([w, h]) => [mac, theme, w, h])))) {
    const [ctx, p] = await ctxOf({ theme, w, h, mac }), N = `rows-${mac ? "mac" : "linux"}-${theme[0]}-${w}`;
    const nav = async () => { if (w < 1000) { await p.getByRole("button", { name: "Conversations", exact: true }).click(); await p.waitForTimeout(250); } };
    await step(p, `${N}-start`, async () => {});
    await step(p, `${N}-shut`, async () => { await nav(); await open(p, "Why is the CI build"); });
    rows.push(`${N} shut: ${await at(p)}`);
    // where a press drags the window, by Tauri's own rule (its drag.js: an element marked "deep" covers what is in it but a
    // control; a bare mark only itself)
    rows.push(`${N} drags: ${await p.evaluate((w) => {
      const drags = (el) => { for (let e = el; e; e = e.parentElement) { const a = e.getAttribute("data-tauri-drag-region"), click = /^(A|BUTTON|INPUT|SELECT|TEXTAREA|LABEL|SUMMARY)$/.test(e.tagName) || (e.hasAttribute("tabindex") && e.getAttribute("tabindex") !== "-1");
        if (click && a === null) return false; if (a === null) continue; if (a === "false") return false; if (a === "deep") return true; return e === el; } return false; };
      const title = document.querySelector("main > header h1").getBoundingClientRect(), side = document.querySelector("main > header button[aria-label='Side chat'], main > header button[aria-pressed]").getBoundingClientRect();
      const pts = { title: [title.left + 10, 28], "header's gap": [title.right + 40, 28], "desk over the sheet": [w / 2, 3], "header's button": [side.left + side.width / 2, 28] };
      if (w >= 1000) Object.assign(pts, { brand: [125, 28], search: [100, 74] });
      return Object.entries(pts).map(([k, [x, y]]) => `${k} ${drags(document.elementFromPoint(x, y)) ? "yes" : "no"}`).join(", ");
    }, w)}`);
    await step(p, `${N}-open`, async () => { await panelUp(p); await p.waitForTimeout(600); });
    rows.push(`${N} open: ${await at(p)}`);
    // over the conversation: Esc shuts it; beside: its button
    if (await p.locator("div[data-panel]").count()) { await esc(p); rows.push(`${N} after Esc: ${await at(p)}`); }
    else await p.getByTitle(/^Close the work panel/).click();
    await p.waitForTimeout(300);
    await step(p, `${N}-long`, async () => { await nav(); await open(p, "Question 1"); await p.mouse.move(w / 2, h / 2); await p.mouse.wheel(0, -900); });
    await step(p, `${N}-long-open`, async () => { await panelUp(p); await p.waitForTimeout(600); });
    rows.push(`${N} long, open: ${await at(p)}`);
    if (await p.locator("div[data-panel]").count()) { await p.mouse.click(w / 3, h / 2); await p.waitForTimeout(300); rows.push(`${N} after a click outside: ${await at(p)}`); }
    else await p.getByTitle(/^Close the work panel/).click();
    await step(p, `${N}-review`, async () => { await nav(); await open(p, "Fix the flaky retry test"); await p.getByTitle(/Go through this turn/).first().click(); await p.waitForTimeout(500); });
    await esc(p);
    await step(p, `${N}-settings`, async () => { await nav(); await side(p).locator("button", { hasText: "Settings" }).last().click(); await p.waitForTimeout(600); });
    await esc(p);
    rows.push(`${N} page errors: ${JSON.stringify(p.errs.slice(0, 5))}`);
    await ctx.close();
  }
  // the review of design review 12: the reply still followed when the panel opens beside it, Esc's order (a menu, then the
  // panel, then Stop), focus in and back, a press on a drag region (Tauri's drag script stops it at the document: copied
  // here), the narrow sidebar under Settings, scrollbars that always show
  { const [ctx, p] = await ctxOf({ w: 1440, h: 900, mac: true, extra: DRAG });
    const gap = () => p.evaluate(() => { const s = document.querySelector("section.tz-scroller"); return Math.round(s.scrollHeight - s.scrollTop - s.clientHeight); });
    const jump = () => p.evaluate(() => { const b = document.querySelector("button[aria-label='Jump to the latest']")?.getBoundingClientRect(), c = document.querySelector("[data-composer]").getBoundingClientRect();
      return b ? `the way down ${Math.round(b.left + b.width / 2 - (c.left + c.width / 2))} px off the box's centre` : "no way down"; });
    await open(p, "Question 1");
    const g0 = await gap();
    await step(p, "fix-follow-open", async () => { await panelUp(p); await p.waitForTimeout(600); });
    rows.push(`follow: ${g0} px from the end, then the panel beside: ${await gap()} px, ${await jump()} (0, 0, no way down wanted)`);
    await p.getByTitle(/^Close the work panel/).click(); await p.waitForTimeout(400);
    await p.mouse.move(700, 400); await p.mouse.wheel(0, -700); await p.waitForTimeout(400);
    const g1 = await gap();
    await step(p, "fix-away-open", async () => { await panelUp(p); await p.waitForTimeout(600); });
    rows.push(`scrolled up ${g1} px, then the panel beside: ${await gap()} px, ${await jump()} (more, 0 off wanted)`);
    await ctx.close(); }
  {
    const [ctx, p] = await ctxOf({ w: 1280, h: 800, mac: true, extra: DRAG });
    const state = () => p.evaluate(() => { const a = document.activeElement;
      return `panel ${document.querySelector("div[data-panel].tz-pop") ? "open" : "shut"}, menu ${document.querySelector("#tz-complete") ? "open" : "shut"}, focus ${a?.closest("div[data-panel]") ? "in the panel" : a?.matches("textarea") ? "in the box" : a?.matches("main > header button[aria-pressed]") ? "on its button" : a?.tagName}, ${window.__SENT__.filter(([c]) => c === "interrupt").length} stops`; });
    await open(p, "Fix the flaky retry test");
    await panelUp(p); await p.waitForTimeout(400);
    rows.push(`esc: opened by its button: ${await state()} (open, in the panel)`);
    await esc(p); rows.push(`esc: Esc: ${await state()} (shut, on its button, 0 stops)`);
    await p.locator("textarea[aria-label=Message]").fill("/"); await p.waitForTimeout(300);
    await p.keyboard.press("Control+\\"); await p.waitForTimeout(400);
    await p.locator("textarea[aria-label=Message]").evaluate((t) => t.focus()); await p.waitForTimeout(200);
    await step(p, "fix-esc-menu", async () => {});
    rows.push(`esc: a menu over the open panel: ${await state()} (open, open, in the box)`);
    await esc(p); rows.push(`esc: Esc: ${await state()} (open, shut)`);
    await esc(p); rows.push(`esc: Esc: ${await state()} (shut, shut, in the box, 0 stops)`);
    await esc(p); rows.push(`esc: Esc: ${await state()} (1 stop: the reply's Stop)`);
    for (const [what, x, y] of [["the header's title", 420, 28], ["the brand", 125, 28], ["the desk over the sheet", 700, 3]]) {
      await panelUp(p); await p.waitForTimeout(300);
      await p.mouse.click(x, y); await p.waitForTimeout(300);
      rows.push(`a press on ${what} (a drag region): ${await state()} (shut)`);
    }
    await ctx.close(); }
  { const [ctx, p] = await ctxOf({ w: 960, h: 600, mac: true });
    await p.getByRole("button", { name: "Conversations", exact: true }).click(); await p.waitForTimeout(250);
    await step(p, "fix-narrow-settings", async () => { await side(p).locator("button", { hasText: "Settings" }).last().click(); await p.waitForTimeout(600); });
    rows.push(`narrow: Settings from the sidebar: the sidebar ${await p.evaluate(() => document.querySelector("aside[aria-label=Conversations]").getBoundingClientRect().width > 0 ? "OVER IT" : "shut")}, Settings ${await p.getByRole("dialog", { name: "Settings" }).count()}`);
    await ctx.close(); }
  for (const w of [1440, 1372]) {
    // a classic scrollbar, as a 15 px right border on the scroller (it takes the same place; this browser's are overlays)
    const bars = `addEventListener("DOMContentLoaded", () => { document.documentElement.style.setProperty("--tz-sbw", "15px"); const s = document.createElement("style"); s.textContent = "section.tz-scroller { border-right: 15px solid #8886 }"; document.head.append(s); });`;
    const [ctx, p] = await ctxOf({ w, h: 900, extra: bars });
    const widths = () => p.evaluate(() => { const m = document.querySelector("[data-msg]").getBoundingClientRect(), c = document.querySelector("[data-composer]").getBoundingClientRect();
      return `text ${Math.round(m.left + 28)}..${Math.round(m.right - 28)}, box ${Math.round(c.left)}..${Math.round(c.right)}`; });
    await open(p, "Why is the CI build");
    const shut = await widths();
    await step(p, `fix-scrollbars-${w}`, async () => { await panelUp(p); await p.waitForTimeout(600); });
    rows.push(`scrollbars of 15 px, ${w}: shut ${shut}; open ${await widths()} (the same edges wanted)`);
    rows.push(`fixes page errors: ${JSON.stringify(p.errs.slice(0, 5))}`);
    await ctx.close(); }
  log.push(...rows);
  if (process.env.ONLY === "rows") { fs.writeFileSync(`${OUT}/log.txt`, log.join("\n")); console.log(log.filter((l) => !l.startsWith("ok")).join("\n")); await browser.close(); if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1; return; }
  // each of what follows opens windows of its own, four of them at the same time (AT_ONCE=1: one after the other)
  const blocks = [], block = (f) => blocks.push(f);
  for (const theme of ["dark", "light"]) block(async () => {
    const [ctx, p] = await ctxOf({ theme }), T = theme[0];
    await step(p, `${T}-start`, async () => {});
    await step(p, `${T}-start-where-menu`, async () => { await p.getByTitle(/Where it runs/).click(); }); await esc(p);
    await step(p, `${T}-start-model-picker`, async () => { await p.getByTitle("Model and effort").click(); });
    await step(p, `${T}-start-model-search`, async () => { await p.keyboard.type("mis"); }); await esc(p);
    await step(p, `${T}-start-focus`, async () => { await p.locator("body").click({ position: { x: 700, y: 700 } }); for (let i = 0; i < 6; i++) await p.keyboard.press("Tab"); });
    await step(p, `${T}-usage-refresh`, async () => { await p.getByRole("button", { name: "Refresh usage" }).click(); await p.waitForTimeout(100); await p.getByRole("button", { name: "Refresh usage" }).hover(); await p.waitForTimeout(800); });
    await step(p, `${T}-sidebar-hover`, async () => { await side(p).locator('a[title="Names for a grey cat"]').hover(); });
    await step(p, `${T}-thread-busy`, async () => { await open(p, "Fix the flaky retry test"); });
    await step(p, `${T}-workfold-open`, async () => { await p.getByText(/^Worked \d+ s/).first().click(); });
    await step(p, `${T}-answer-hover`, async () => { await p.getByText("The test waits a fixed 100 ms").hover(); });
    await step(p, `${T}-review`, async () => { await p.getByTitle(/Go through this turn/).click(); await p.waitForTimeout(500); }); await esc(p);
    await step(p, `${T}-side-chat`, async () => { await p.getByRole("button", { name: "Side chat", exact: true }).click(); await p.waitForTimeout(500); });
    await sideShut(p).catch(() => {});
    await step(p, `${T}-asks`, async () => { await open(p, "Bump the TLS library"); });
    await step(p, `${T}-failed`, async () => { await side(p).locator('a[title="test"]').first().click(); await p.waitForTimeout(800); });
    await step(p, `${T}-long`, async () => { await open(p, "Question 1"); await p.mouse.move(640, 400); await p.mouse.wheel(0, -900); });
    await step(p, `${T}-markdown`, async () => { await open(p, "Why is the CI build"); });
    // the chat's hand-off (2026-11-21): in a plain chat, answers the agent gave in the chat's place (live data, a page) under
    // their line, and an ordinary chat answer with "Send to agent" beside Copy on hover
    await step(p, `${T}-handoff`, async () => { await open(p, "Will it rain in Berlin"); await p.mouse.move(640, 300); await p.mouse.wheel(0, -900); });
    await step(p, `${T}-handoff-send`, async () => { await p.mouse.wheel(0, 900); await p.getByText("Dune", { exact: true }).hover(); });
    log.push(`${theme} hand-off: ${await p.evaluate(() => `${[...document.querySelectorAll("span")].filter((e) => e.textContent.trim().startsWith("answered by the agent")).length} agent tags, ${[...document.querySelectorAll("button")].filter((b) => b.textContent === "Send to agent").length} send-to-agent`)} (2 tags, 1 send wanted)`);
    // the message box: the `/` and `@` menus, attachments as chips, and an answer that names a picture (desktop 0.1.87)
    const msg = p.locator("textarea[aria-label=Message]");
    await step(p, `${T}-slash`, async () => { await msg.fill("/"); await p.waitForTimeout(300); });
    await step(p, `${T}-at`, async () => { await msg.fill("Why does @ret"); await p.waitForTimeout(300); });
    await step(p, `${T}-attach`, async () => { await msg.fill("What is wrong in this screenshot?"); await p.getByTitle(/Attach files/).click(); });
    await step(p, `${T}-image`, async () => { await open(p, "Speed up the CI build"); await p.mouse.move(640, 300); });
    // a subagent working in the background: its row in a card under the answer (design review 15), its detail in the Subagents
    // tab, then its own conversation beside this one (0.1.92)
    await step(p, `${T}-subagent`, async () => { await p.getByRole("button", { name: "Watch" }).first().click(); await p.waitForTimeout(600);
      await p.getByRole("button", { name: "Open full transcript" }).click(); await p.waitForTimeout(600); });
    await p.getByRole("button", { name: "Close", exact: true }).click().catch(() => {});
    await open(p, "Why is the CI build");
    await step(p, `${T}-mode-menu-thread`, async () => { await p.getByTitle(/^Permission mode/).click(); }); await esc(p);
    await step(p, `${T}-palette`, async () => { await p.keyboard.press("Control+k"); await p.keyboard.type("fix"); }); await esc(p);
    await step(p, `${T}-shortcuts`, async () => { await p.keyboard.press("Control+/"); }); await esc(p);
    await step(p, `${T}-settings`, async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(600); });
    for (const t of ["General", "Providers", "Privacy & spend", "Tools & plugins", "About"]) await step(p, `${T}-settings-${t.split(" ")[0].toLowerCase()}`, async () => { await p.getByRole("button", { name: t, exact: true }).click(); });
    await step(p, `${T}-settings-key`, async () => { await p.getByRole("button", { name: "Providers", exact: true }).click(); await p.getByRole("button", { name: /Change key|Add key/ }).first().click(); });
    await p.getByRole("button", { name: "Appearance", exact: true }).click();
    await esc(p);
    await step(p, `${T}-usage`, async () => { await p.keyboard.press("Control+Shift+U"); await p.waitForTimeout(800); });
    await step(p, `${T}-usage-contributing`, async () => { await p.getByText("What's contributing to your Claude usage").click(); });
    for (let i = 1; i <= 3; i++) await step(p, `${T}-usage-${i}`, async () => { await p.mouse.move(640, 450); await p.mouse.wheel(0, 600); });
    await esc(p);
    log.push(`${theme} page errors: ${JSON.stringify(p.errs.slice(0, 5))}`);
    await ctx.close();
  });
  // desktop 0.1.97 (design review 11, the look): the start page's ledger and a day without a run, an answer's receipt (on
  // the plan and paid), the conversation's from the status bar, the empty work panel's tab and the panel opened from it,
  // the transcript's faded edges, and the dialogs the first loop does not open
  for (const theme of ["dark", "light"]) block(async () => {
    const [ctx, p] = await ctxOf({ theme }), T = theme[0];
    await open(p, "Why is the CI build");
    await step(p, `${T}-receipt-line`, async () => { await p.mouse.move(640, 400); await p.mouse.wheel(0, 9000); });
    await step(p, `${T}-receipt-open`, async () => { await p.getByTitle(/^The receipt:/).first().click(); await p.waitForTimeout(500); });
    // the same conversation's second turn ran on another model, paid to a provider: its own slip says so, and the
    // conversation's slip has the plan's part and the provider's on a line each
    await step(p, `${T}-receipt-mixed`, async () => { await p.getByTitle(/^The receipt:/).nth(1).click(); await p.waitForTimeout(500); await p.mouse.move(640, 400); await p.mouse.wheel(0, 9000); });
    await step(p, `${T}-receipt-chat`, async () => { await toBar(p); await p.getByTitle(/^This conversation's receipt/).click(); }); await esc(p);
    await step(p, `${T}-panel-tab`, async () => { await p.mouse.move(640, 400); await p.mouse.wheel(0, -9000); });
    await step(p, `${T}-panel-open`, async () => { await panelUp(p); await p.waitForTimeout(500); });
    const col = () => p.evaluate(() => `${document.querySelector('[style*="grid-template-columns"]').style.gridTemplateColumns.split(" ").pop()} column, ${document.querySelectorAll('button[aria-label*="the work panel"]').length} switch`);
    log.push(`${theme} panel opened by its tab: ${await col()} (0px, 1 tab wanted: at 1280 it opens over the conversation, design review 12)`);
    await step(p, `${T}-receipt-paid`, async () => { await open(p, "Speed up the CI build"); await p.waitForTimeout(300); await p.getByTitle(/^The receipt:/).first().click(); await p.waitForTimeout(500); });
    log.push(`${theme} then another empty project conversation: ${await col()} (0px, 1 tab wanted)`);
    await step(p, `${T}-edges`, async () => { await open(p, "Question 1"); await p.mouse.move(640, 400); await p.mouse.wheel(0, -700); });
    log.push(`${theme} then a plain chat: ${await col()} (0px, 0 tab wanted)`);
    // a turn saved before the core said how it was paid: its total alone, no price per call; and the conversation's slip
    // while a reply runs, with a row for what is not a finished turn yet
    await step(p, `${T}-receipt-old`, async () => { await open(p, "Fix the flaky retry test"); await p.getByTitle(/^The receipt:/).first().click(); await p.waitForTimeout(500); });
    await step(p, `${T}-receipt-chat-running`, async () => { await toBar(p); await p.getByTitle(/^This conversation's receipt/).click(); }); await esc(p);
    // the segmented control by keyboard: Tab stops on the chosen key, the arrows move and choose
    await step(p, `${T}-segmented-keys`, async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(600); await p.getByRole("radio", { name: "Serif" }).focus(); await p.keyboard.press("ArrowRight"); });
    log.push(`${theme} segmented by keyboard: focus on ${await p.evaluate(() => `${document.activeElement?.textContent} (checked ${document.activeElement?.getAttribute("aria-checked")}), ${document.querySelectorAll('[role=radiogroup][aria-label=Answers] [tabindex="0"]').length} tab stop`)} (Sans, true, 1 wanted)`);
    await p.keyboard.press("ArrowLeft"); await esc(p);
    await open(p, "Why is the CI build");
    for (const [n, q] of [["bestof", "Try on several"], ["pr", "Pull request"]]) {
      await step(p, `${T}-dialog-${n}`, async () => { await p.keyboard.press("Control+k"); await p.waitForTimeout(250); await p.keyboard.type(q); await p.waitForTimeout(250); await p.keyboard.press("Enter"); await p.waitForTimeout(700); }); await esc(p); await esc(p); }
    log.push(`${theme} look page errors: ${JSON.stringify(p.errs.slice(0, 5))}`);
    await ctx.close();
    const [ctx2, q] = await ctxOf({ theme, extra: "window.__NO_TODAY__ = true;" });
    await step(q, `${T}-start-no-runs-today`, async () => {});
    await ctx2.close();
    // gh answers with an error (not installed, no remote): nothing to show, so the tab, not an empty panel
    const [ctx3, r] = await ctxOf({ theme, extra: "window.__PR_ERROR__ = true;" });
    await step(r, `${T}-pr-error-tab`, async () => { await open(r, "Why is the CI build"); });
    log.push(`${theme} gh's error: ${await r.evaluate(() => `${document.querySelector('[style*="grid-template-columns"]').style.gridTemplateColumns.split(" ").pop()} column, ${document.querySelectorAll('button[aria-label*="the work panel"]').length} switch`)} (0px, 1 tab wanted)`);
    await ctx3.close();
  });
  block(async () => { const [ctx, p] = await ctxOf({ w: 760, h: 640 });
    await step(p, "w760-receipt-open", async () => { await p.getByRole("button", { name: "Conversations", exact: true }).click(); await open(p, "Why is the CI build"); await p.getByTitle(/^The receipt:/).first().click(); await p.waitForTimeout(500); });
    await step(p, "w760-receipt-chat", async () => { await toBar(p); await p.getByTitle(/^This conversation's receipt/).click(); });
    await ctx.close(); });
  for (const [w, h] of [[873, 545], [768, 480]]) block(async () => {
    const [ctx, p] = await ctxOf({ w, h });
    await step(p, `z${w}-start`, async () => {});
    await step(p, `z${w}-receipt-open`, async () => { await p.getByRole("button", { name: "Conversations", exact: true }).click(); await open(p, "Why is the CI build"); await p.getByTitle(/^The receipt:/).first().click(); await p.waitForTimeout(500); });
    await step(p, `z${w}-receipt-chat`, async () => { await toBar(p); await p.getByTitle(/^This conversation's receipt/).click(); });
    log.push(`z${w} the conversation's slip: ${await p.evaluate(() => { const r = document.querySelector('[role=dialog][aria-label="This conversation\'s receipt"]').getBoundingClientRect(); return `y ${Math.round(r.top)}..${Math.round(r.bottom)} of ${innerHeight}, x ${Math.round(r.left)}..${Math.round(r.right)} of ${innerWidth}${r.top < 0 || r.left < 0 || r.right > innerWidth ? " CUT" : ""}`; })}`);
    await ctx.close(); });
  for (const [w, h] of [[980, 720], [760, 640], [1680, 1050]]) block(async () => {
    const [ctx, p] = await ctxOf({ w, h });
    await step(p, `w${w}-start`, async () => {});
    if (w < 1000) await step(p, `w${w}-nav`, async () => { await p.getByRole("button", { name: "Conversations", exact: true }).click(); });
    await step(p, `w${w}-markdown`, async () => { await open(p, "Why is the CI build"); });
    await ctx.close();
  });
  // a new user's window: tall, one project, no saved conversation (the sidebar shrank to its rows and the start page sat
  // high, desktop 0.1.75)
  block(async () => { const none = `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T); T.invoke = async (c, a) => { if (c === "op" && a.msg.op === "sessions") { setTimeout(() => T.emit("tazuna-view", { tid: a.tid, msg: { type: "sessions", dirs: [] } }), 20); return null; } return inv(c, a); }; })();`;
    const [ctx, p] = await ctxOf({ w: 1700, h: 1300, extra: none });
    await step(p, "new-user-tall", async () => {});
    log.push(`new-user sidebar ${await p.evaluate(() => Math.round(document.querySelector("aside[aria-label=Conversations]").getBoundingClientRect().width))} px (248 wanted)`);
    await ctx.close(); });
  // a core that answers late, and a project opened before it did: the lists were never fetched (desktop 0.1.76)
  block(async () => { const slow = `(() => { const go = () => { const T = window.__TAURI_INTERNALS__; if (!T) return setTimeout(go, 0); const v = T.view.bind(T); T.view = (tid, m) => setTimeout(() => v(tid, m), 700); }; go(); })();`;
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 }, colorScheme: "dark", userAgent: "Mozilla/5.0 (X11; Linux x86_64) Chrome/140" });
    await ctx.addInitScript(`localStorage.setItem("tazuna.sidebar", "full")${SHEET ? '; localStorage.setItem("tazuna.ground", "sheet")' : ""}`);
    await ctx.addInitScript(MOCK); await ctx.addInitScript(slow);
    const p = await ctx.newPage();
    await p.goto(BASE); await p.evaluate(() => localStorage.setItem("tazuna.setup", "1")); await p.reload(); await p.waitForTimeout(150);
    await step(p, "project-opened-early", async () => { await side(p).locator('button[title="~/api-gateway"]').click(); await p.waitForTimeout(2500); });
    log.push(`project opened early: ${await side(p).locator("a").count()} conversations in the sidebar (some wanted)`);
    await ctx.close(); });
  // the core does not start: its reason and Try again, no demo numbers around it (desktop 0.1.77)
  block(async () => { const fail = `(() => { const go = () => { const T = window.__TAURI_INTERNALS__; if (!T) return setTimeout(go, 0); const inv = T.invoke.bind(T); T.invoke = async (c, a) => { if (c === "start") throw "could not start tazuna app-server: No such file or directory (os error 2)"; return inv(c, a); }; }; go(); })();`;
    const [ctx, p] = await ctxOf({ extra: fail });
    await step(p, "core-fails", async () => { await p.waitForTimeout(600); });
    log.push(`core fails: ${await p.getByText("tazuna could not start").count() ? "failure screen" : "NO failure screen"}, ${await p.getByText("Retry test fails on CI").count() ? "DEMO TITLE SHOWN" : "no demo title"}`);
    await ctx.close(); });
  // some seventy providers (core 0.1.196): yours first, the rest folded under More providers and searched, their terms quiet
  // or in the warning colour; a model whose provider has no key opens Settings on that provider, its key field open
  for (const theme of ["dark", "light"]) block(async () => {
    const [ctx, p] = await ctxOf({ theme }), T = theme[0];
    await step(p, `${T}-providers`, async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(600); await p.getByRole("button", { name: "Providers", exact: true }).click(); });
    await step(p, `${T}-providers-more`, async () => { await p.getByRole("button", { name: /^More providers/ }).click(); });
    await step(p, `${T}-providers-search`, async () => { await p.getByLabel("Search providers").fill("coding plan"); });
    await step(p, `${T}-providers-search-quiet`, async () => { await p.getByLabel("Search providers").fill("opencode"); });
    await esc(p);
    await step(p, `${T}-picker-no-key`, async () => { await p.getByTitle("Model and effort").click(); await p.keyboard.type("cerebras"); });
    await step(p, `${T}-picker-no-key-settings`, async () => { await p.getByText("Add a key in Settings").first().click(); await p.waitForTimeout(600); });
    log.push(`${theme} no key to Settings: focus on ${await p.evaluate(() => document.activeElement?.getAttribute("aria-label"))} (Cerebras key wanted)`);
    await esc(p); await esc(p);
    await step(p, `${T}-picker-caution`, async () => { await p.getByTitle("Model and effort").click(); await p.keyboard.type("glm"); });
    await esc(p); await esc(p);
    // sign-ins (core oauth.rs, 2026-11-22): a not-signed-in plan in the picker opens Settings on it; a sign-in that sends
    // another app's identity asks once, with its warning; its code to type; ChatGPT's own flow, its welcome once, then
    // signed in under Yours and its models in the picker
    await step(p, `${T}-picker-sign-in`, async () => { await p.getByTitle("Model and effort").click(); await p.keyboard.type("copilot"); });
    await step(p, `${T}-sign-in-from-picker`, async () => { await p.getByText("Sign in from Settings").first().click(); await p.waitForTimeout(600); });
    log.push(`${theme} not signed in to Settings: focus on ${await p.evaluate(() => document.activeElement?.dataset.signIn)} (GitHub Copilot wanted)`);
    await step(p, `${T}-sign-in-warning`, async () => { await p.locator('[data-sign-in="GitHub Copilot"]').click(); });
    await step(p, `${T}-sign-in-code`, async () => { await p.getByRole("button", { name: "I understand, sign in" }).click(); await p.waitForTimeout(300); });
    await step(p, `${T}-sign-in-chatgpt`, async () => { await p.getByLabel("Search providers").fill("chatgpt"); });
    await step(p, `${T}-sign-in-welcome`, async () => { await p.getByRole("button", { name: "Continue with ChatGPT" }).click(); await p.waitForTimeout(1000); });
    await step(p, `${T}-signed-in`, async () => { await p.getByRole("button", { name: "Got it" }).click(); await p.waitForTimeout(300); await p.getByRole("button", { name: /^More providers/ }).click(); });
    log.push(`${theme} signed in: ${await p.getByRole("button", { name: "Sign out" }).count()} sign-out, ${await p.getByRole("button", { name: "Other account" }).count()} other-account button (1, 1 wanted)`);
    await esc(p);
    await step(p, `${T}-picker-signed-in`, async () => { await p.getByTitle("Model and effort").click(); await p.keyboard.type("gpt-6"); });
    // a plan's model picked: the plan's row, under the model's name beside SubRouter's (one name, two providers)
    await step(p, `${T}-composer-plan-line`, async () => { await p.getByRole("dialog", { name: "Model and effort" }).getByRole("button").filter({ hasText: "on your plan" }).first().click(); await p.waitForTimeout(500); });
    log.push(`${theme} plan's model picked: ${JSON.stringify(await p.getByTitle("Model and effort").innerText())} ("GPT-6.2 Sol, high" wanted)`);
    await esc(p); await esc(p);
    // Google's two (core 0.1.198): their warning first, Google's sign-in in the browser, the account's project, signed in;
    // Antigravity's plan in the picker with Claude among its models
    await step(p, `${T}-google-warning`, async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(600); await p.getByRole("button", { name: "Providers", exact: true }).click();
      await p.getByRole("button", { name: /^More providers/ }).click(); await p.getByLabel("Search providers").fill("gemini cli"); await p.locator('[data-sign-in="Gemini CLI"]').click(); });
    await step(p, `${T}-google-signed-in`, async () => { await p.getByRole("button", { name: "I understand, sign in" }).click(); await p.waitForTimeout(1000); await p.getByLabel("Search providers").fill(""); });
    log.push(`${theme} Gemini CLI: ${await p.getByText("someone@example.com: 2 models in the model picker; they use your Gemini Code Assist quota").count()} outcome line, ${await p.getByText(/\/model|\/login/).count()} terminal commands (1, 0 wanted)`);
    await step(p, `${T}-antigravity-warning`, async () => { await p.getByLabel("Search providers").fill("antigravity"); await p.locator('[data-sign-in="Antigravity"]').click(); });
    await step(p, `${T}-antigravity-signed-in`, async () => { await p.getByRole("button", { name: "I understand, sign in" }).click(); await p.waitForTimeout(1000); });
    await esc(p); await esc(p);
    await step(p, `${T}-picker-antigravity`, async () => { await p.getByTitle("Model and effort").click(); await p.keyboard.type("antigravity"); });
    await esc(p); await esc(p);
    await step(p, `${T}-picker-mistral`, async () => { await p.getByTitle("Model and effort").click(); await p.keyboard.type("mistral"); });
    await esc(p); await esc(p);
    log.push(`${theme} providers page errors: ${JSON.stringify(p.errs.slice(0, 5))}`);
    await ctx.close();
  });
  // ChatGPT signed in with plan use declined at its consent page: said in the warning colour, "Allow plan use" beside Sign out
  block(async () => { const off = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { if (p?.msg?.type === "settings") p.msg.providers = p.msg.providers.map((x) => x.name === "ChatGPT" ? { ...x, key: "signed in, plan use not allowed", plan_off: true } : x); return emit(e, p); }; })();`;
    const [ctx, p] = await ctxOf({ extra: off });
    await step(p, "d-sign-in-plan-off", async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(600); await p.getByRole("button", { name: "Providers", exact: true }).click(); });
    log.push(`plan off: ${await p.getByRole("button", { name: "Allow plan use" }).count()} allow button (1 wanted)`);
    await ctx.close(); });
  // a key saved for both Mistral and Mistral Vibe before the split (core 0.1.198): neither uses it, each row asks which it is;
  // "Yes" sends nothing typed, even after a key typed and cancelled; how it went says so on the row
  block(async () => { const unsure = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T), inv = T.invoke.bind(T); let pair = true; T.invoke = async (c, a) => { if (c === "op" && a.msg.op === "login") { window.__sent = a.msg; pair = false; } return inv(c, a); }; T.emit = (e, p) => { if (p?.msg?.type === "settings" && pair) p.msg.providers = p.msg.providers.map((x) => x.name === "Mistral" ? { ...x, key: "same key as Mistral Vibe: is it an API key?", trusted: true, unsure: "pair" } : x.name === "Mistral Vibe" ? { ...x, key: "same key as Mistral: is it a Vibe key?", unsure: "pair" } : x); return emit(e, p); }; })();`;
    const [ctx, p] = await ctxOf({ extra: unsure });
    await step(p, "d-mistral-unsure", async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(600); await p.getByRole("button", { name: "Providers", exact: true }).click(); await p.getByText("Mistral Vibe", { exact: true }).first().scrollIntoViewIfNeeded(); });
    log.push(`mistral unsure: ${await p.getByRole("button", { name: "Yes", exact: true }).count()} yes buttons (2 wanted)`);
    await step(p, "d-mistral-yes", async () => { await p.getByRole("button", { name: "Change key" }).nth(2).click(); await p.getByLabel("Mistral Vibe key").fill("abandoned"); await p.getByRole("button", { name: "Cancel" }).click();
      await p.getByRole("button", { name: "Yes", exact: true }).nth(1).click(); await p.waitForTimeout(500); });
    log.push(`mistral yes sent: ${JSON.stringify(await p.evaluate(() => window.__sent))} (key "" wanted)`);
    await ctx.close(); });
  // that key kept under Mistral Vibe after a new API key: both rows ask, Yes or Remove it; MISTRAL_API_KEY from the
  // environment may be a Vibe key: said on Mistral's row; a Workspace Gemini CLI account: its project on the row
  block(async () => { const kept = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { if (p?.msg?.type === "settings") p.msg.providers = p.msg.providers.map((x) => x.name === "Mistral" ? { ...x, key: "key in the environment", trusted: true, unsure: "old_vibe", hint: "MISTRAL_API_KEY in your environment bills per token here; if it is a Vibe key, set MISTRAL_VIBE_API_KEY instead" } : x.name === "Mistral Vibe" ? { ...x, key: "kept from before: is it your Vibe key?", unsure: "old_vibe" } : x.name === "Gemini CLI" ? { ...x, needs_project: "", confirmed: true } : x); return emit(e, p); }; })();`;
    const [ctx, p] = await ctxOf({ extra: kept });
    await step(p, "d-mistral-kept", async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(600); await p.getByRole("button", { name: "Providers", exact: true }).click(); await p.getByText("Mistral Vibe", { exact: true }).first().scrollIntoViewIfNeeded(); });
    log.push(`mistral kept: ${await p.getByRole("button", { name: "Remove it" }).count()} remove buttons (2 wanted)`);
    await step(p, "d-gemini-project", async () => { await p.getByRole("button", { name: /^More providers/ }).click(); await p.getByLabel("Search providers").fill("gemini cli"); await p.getByLabel("Gemini CLI Google Cloud project").fill("my-project-123"); });
    await ctx.close(); });
  // a fresh install: no key yet, nothing running here
  block(async () => { const none = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { if (p?.msg?.type === "settings") p.msg.providers = p.msg.providers.filter((x) => !x.local).map((x) => ({ ...x, key: "" })); return emit(e, p); }; })();`;
    const [ctx, p] = await ctxOf({ extra: `${none} window.__NO_CLAUDE__ = true;` });
    await step(p, "d-send-no-provider", async () => {
      await p.getByRole("textbox", { name: "Message" }).fill("  Hello\nWorld  ");
      await p.getByTitle("Send (Enter)").click();
      // design review 14: the refusal in words, not the core's raw text
      await p.getByRole("alert").filter({ hasText: "Claude Code isn't installed." }).waitFor({ state: "visible", timeout: 4000 });
      if (await p.getByRole("alert").getByText(/starting claude/).count()) throw new Error("the refusal's raw text is on screen");
      await p.waitForFunction(() => document.querySelector('textarea[aria-label="Message"]')?.value === "  Hello\nWorld", null, { timeout: 4000 });
    });
    await step(p, "d-send-rejected-attachments", async () => {
      const box = p.getByRole("textbox", { name: "Message" });
      const remove = p.getByRole("button", { name: /Remove Screenshot/ });
      await box.fill("  Look at this\nplease  ");
      await p.getByTitle("Attach files or images (or drop them on the window)").click();
      await remove.waitFor({ state: "visible" });
      await p.getByTitle("Send (Enter)").click();
      await p.waitForFunction(() => document.querySelector('textarea[aria-label="Message"]')?.value === "  Look at this\nplease", null, { timeout: 4000 });
      await remove.waitFor({ state: "visible", timeout: 4000 });
      await p.getByRole("button", { name: "Remove retry-policy.md" }).waitFor({ state: "visible", timeout: 4000 });
    });
    await step(p, "d-providers-none", async () => { await p.keyboard.press("Control+,"); await p.waitForTimeout(600); await p.getByRole("button", { name: "Providers", exact: true }).click(); });
    await ctx.close(); });
  block(async () => { const [ctx, p] = await ctxOf({ extra: "window.__DRAFT_SEND_SUCCESS__ = true;" });
    const box = p.getByRole("textbox", { name: "Message" });
    await step(p, "d-send-clears-draft", async () => {
      await box.fill("First message");
      await p.getByTitle("Send (Enter)").click();
      await p.locator("[data-msg]").getByText("First message", { exact: true }).waitFor({ state: "visible", timeout: 4000 });
      if (await box.inputValue()) throw new Error("an accepted send left its draft in the box");
    });
    await step(p, "d-queue-clears-draft", async () => {
      await box.fill("Second message");
      // its title names ⌘↵ too since desktop 0.1.115 ("Send after this reply (Enter; Ctrl+Enter sends now)")
      await p.getByTitle(/^Send after this reply \(Enter/).click();
      await p.getByText("Second message", { exact: true }).waitFor({ state: "visible", timeout: 4000 });
      if (await box.inputValue()) throw new Error("a queued send left its draft in the box");
    });
    // Send now on a queued message: the reply stops and that message goes at once, no longer queued. A held message is a
    // row of the transcript while it waits (desktop 0.1.12x): its words show at once, so what is waited for is the queued
    // line going (read at once, it was still there for the few ms the stop takes)
    const sentNow = (why) => p.getByText("Queued: goes after this reply").waitFor({ state: "detached", timeout: 2000 }).catch(() => { throw new Error(why); });
    // (and once: a second copy came a moment after the first)
    const once = async (words) => { await p.waitForTimeout(500); const n = await p.locator("[data-msg]").getByText(words, { exact: true }).count(); if (n !== 1) throw new Error(`"${words}" stands there ${n} times`); };
    await step(p, "d-send-now", async () => {
      await p.getByRole("button", { name: "Send now" }).first().click();
      await sentNow("the message sent now still reads as queued");
      await once("Second message");
    });
    // ⌘↩ (Ctrl+Enter here) during a reply: the same, from the box
    await step(p, "d-send-now-key", async () => {
      await box.fill("Third message");
      await box.press("Control+Enter");
      await sentNow("Ctrl+Enter left the message queued");
      await once("Third message");
    });
    await ctx.close(); });
  // Cmd-V of an image (a screenshot, or an image file copied in Finder, which brings its name as text too): an attachment
  block(async () => { const [ctx, p] = await ctxOf({});
    const box = p.getByRole("textbox", { name: "Message" });
    await step(p, "d-paste-image", async () => {
      await box.fill("what is wrong here?");
      await p.evaluate(() => {
        const png = Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="), (c) => c.charCodeAt(0));
        const dt = new DataTransfer();
        dt.items.add(new File([png], "image.png", { type: "image/png" }));
        dt.setData("text/plain", "Screenshot 2026-11-24 at 10.00.00.png");
        document.querySelector('textarea[aria-label="Message"]').dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true }));
      });
      await p.getByText("paste-1.png").waitFor({ state: "visible", timeout: 4000 });
      if (await box.inputValue() !== "what is wrong here?") throw new Error("the pasted file's name went into the draft");
    });
    await step(p, "d-paste-linux-clipboard-image", async () => {
      await box.evaluate((el) => el.dispatchEvent(new ClipboardEvent("paste", { clipboardData: new DataTransfer(), bubbles: true, cancelable: true })));
      await p.getByText("paste-clipboard.png").waitFor({ state: "visible", timeout: 4000 });
      if (await box.inputValue() !== "what is wrong here?") throw new Error("the fallback changed the draft");
    });
    await ctx.close(); });
  // the saved conversation clicked is its row from the start (no "New conversation" of its own while its messages come), and
  // removing the one on screen closes it (it stayed, and a message sent there brought it back)
  block(async () => { const slow = "window.addEventListener('DOMContentLoaded', () => { const T = window.__TAURI_INTERNALS__; const v = T.view.bind(T); T.view = (tid, x) => setTimeout(() => v(tid, x), x && x.session_id ? 1500 : 0); });";
    const [ctx, p] = await ctxOf({ extra: slow });
    const side = p.locator('aside[aria-label="Conversations"]');
    await step(p, "d-open-saved-no-new-row", async () => {
      await side.locator("a").filter({ hasText: "Fix the flaky retry test" }).first().click();
      await p.waitForTimeout(2500);
      await side.locator("a").filter({ hasText: "What is a haiku?" }).first().click();
      for (let i = 0; i < 10; i++) {
        if (await side.getByText("New conversation", { exact: true }).count()) throw new Error("a \"New conversation\" row while the saved one opened");
        await p.waitForTimeout(100);
      }
    });
    await ctx.close(); });
  block(async () => { const [ctx, p] = await ctxOf({});
    const side = p.locator('aside[aria-label="Conversations"]');
    await step(p, "d-remove-open-conversation", async () => {
      const row = side.locator("a").filter({ hasText: "What is a haiku?" }).first();
      await row.click();
      await p.waitForTimeout(800);
      await row.hover();
      await row.locator("xpath=..").getByTitle("Remove from the list (its recording stays)").click();
      await side.getByRole("button", { name: "Remove", exact: true }).click();
      await p.getByText("What are we working on?").waitFor({ state: "visible", timeout: 4000 });
    });
    await ctx.close(); });
  // typing keeps the conversation still: the box measured itself by shrinking to one line, the conversation's scroll was
  // pulled back a line and pinned again on the next key, so the text above jumped with each key (2026-11-24)
  block(async () => { const [ctx, p] = await ctxOf({});
    await step(p, "d-typing-keeps-scroll", async () => {
      await p.locator('aside[aria-label="Conversations"] a').filter({ hasText: "Fix the flaky retry test" }).first().click();
      await p.waitForTimeout(1500);
      const box = p.getByRole("textbox", { name: "Message" });
      await box.click();
      const tops = [];
      for (const ch of "so can you TLDR again what this PR does, what the issue was and what we did to solve it? maybe also help") {
        await p.keyboard.type(ch);
        tops.push(await p.evaluate(() => { const s = [...document.querySelectorAll("section")].find((e) => e.scrollHeight > e.clientHeight); return s ? Math.round(s.scrollTop) : -1; }));
      }
      for (let i = 2; i < tops.length; i++) if (tops[i] === tops[i - 2] && tops[i] !== tops[i - 1]) throw new Error(`the conversation jumped back and forth while typing: ${tops.join(",")}`);
    });
    await ctx.close(); });
  // a sent message's attachments: a thumbnail under it (not its path in the text), whole over the window on a click
  block(async () => { const [ctx, p] = await ctxOf({ extra: "window.__DRAFT_SEND_SUCCESS__ = true;" });
    const box = p.getByRole("textbox", { name: "Message" });
    await step(p, "d-message-attachment", async () => {
      await box.fill("is this intended?");
      await p.evaluate(() => {
        const png = Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="), (c) => c.charCodeAt(0));
        const dt = new DataTransfer(); dt.items.add(new File([png], "image.png", { type: "image/png" }));
        document.querySelector('textarea[aria-label="Message"]').dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true }));
      });
      await p.getByText("paste-1.png").waitFor({ state: "visible", timeout: 4000 });
      await p.getByTitle("Send (Enter)").click();
      await p.getByRole("button", { name: "paste-1.png: show it whole" }).click();
      await p.getByRole("dialog", { name: "paste-1.png" }).waitFor({ state: "visible", timeout: 4000 });
      if (await p.locator("[data-msg]").getByText("/tmp/tazuna-desktop-images/paste-1.png").count()) throw new Error("the path still shows in the message");
    });
    await step(p, "d-message-attachment-closed", async () => {
      await p.keyboard.press("Escape");
      await p.getByRole("dialog", { name: "paste-1.png" }).waitFor({ state: "detached", timeout: 4000 });
    });
    await ctx.close(); });
  // the model picker's search takes the typing as it opens (0.1.74 to 0.1.76 it did not)
  block(async () => { const [ctx, p] = await ctxOf({});
    await p.getByTitle("Model and effort").click(); await p.waitForTimeout(400);
    log.push(`picker focus: ${await p.evaluate(() => document.activeElement?.getAttribute("placeholder") || document.activeElement?.tagName)}`);
    await ctx.close(); });
  block(async () => { const [ctx, p] = await ctxOf({ w: 1024, h: 768 });
    await step(p, "d-project-model-picker-fits", async () => {
      await side(p).locator('button[title="~/api-gateway"]').click();
      await p.getByTitle("Model and effort").click();
      await p.getByLabel("Search models and providers").fill("opus");
      const price = p.getByText("$ per M, in / cached / out", { exact: true });
      await price.waitFor({ state: "visible", timeout: 4000 });
      await p.waitForFunction(() => {
        const picker = document.querySelector('[aria-label="Search models and providers"]')?.closest(".tz-pop");
        if (!picker) return false;
        const frame = picker.closest("main").getBoundingClientRect(), pop = picker.getBoundingClientRect();
        return pop.left >= frame.left && pop.right <= frame.right && pop.width >= 459;
      }, null, { timeout: 4000 });
    });
    await ctx.close(); });
  // design review 13: the permission card, the work fold, the model picker's keys and a send the core refused; every check
  // a step's own failure. `must`: fail the step with what was seen
  const must = (ok, what) => { if (!ok) throw new Error(what); };
  const answersOf = (p) => p.evaluate(() => window.__SENT__.filter(([c, a]) => c === "op" && a?.msg?.op === "answer").map(([, a]) => `${a.msg.allow ? "allow" : "deny"}${a.msg.always ? "+always" : ""}`));
  // the last view emitted, and a way to emit another (a second question, a mode's notice)
  const LAST = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { if (p?.msg?.type === "view") window.__lastView = p; return emit(e, p); };
    window.__again = (f) => { const { tid, msg } = window.__lastView; T.view(tid, f({ ...msg, from: 0 })); }; })();`;
  // A force push auto asks about, its note as the core writes it (no `risky` field: the note says so): why under the title,
  // Allow as plain as Decline; no key typed in the box answers, not even a first one after a pause; Shift+Tab from the box
  // reaches the buttons; a key outside it after a pause does
  block(async () => { const risky = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { const m = p?.msg; if (m?.type === "view" && m.session_id === "p2" && m.asking) { m.asking = { ...m.asking, what: "git push --force origin main", once: true, note: "once only · auto asks: git push --force: rewrites the remote's history" }; } return emit(e, p); }; })();`;
    const [ctx, p] = await ctxOf({ extra: risky + LAST });
    const box = p.getByRole("textbox", { name: "Message" });
    await step(p, "d-asks-risky", async () => {
      await open(p, "Bump the TLS library"); await p.getByText("rewrites the remote's history").waitFor({ timeout: 4000 }); await p.waitForTimeout(700);
      must(!(await p.getByRole("button", { name: /^Always/ }).count()), "a once-only question offers Always");
      must(!/bg-accent/.test(await p.getByRole("button", { name: /^Allow/ }).getAttribute("class")), "Allow is the filled accent button");
      must(!(await p.locator(".tz-mark-write, .tz-mark-pulse").count()), "the mark is still moving while the reply waits for permission");
    });
    await step(p, "d-asks-typing", async () => {
      await box.click(); await p.waitForTimeout(900); await box.pressSequentially("explain why", { delay: 60 });
      must((await box.inputValue()) === "explain why", `the box holds "${await box.inputValue()}"`);
      must(!(await answersOf(p)).length, `typing answered: ${await answersOf(p)}`);
    });
    await step(p, "d-asks-first-key", async () => {
      for (const k of ["n", "y"]) {
        await box.fill(""); await p.waitForTimeout(900); await box.press(k);
        must((await box.inputValue()) === k, `a first ${k} did not reach the box: "${await box.inputValue()}"`);
      }
      must(!(await answersOf(p)).length, `a first key in the empty box answered: ${await answersOf(p)}`);
    });
    await step(p, "d-asks-shift-tab", async () => {
      await box.fill(""); await box.focus(); await p.keyboard.press("Shift+Tab");
      const at = await p.evaluate(() => document.activeElement?.textContent?.trim());
      must(/^Decline/.test(at ?? ""), `Shift+Tab from the box went to "${at}"`);
      must(!(await p.getByText(/to the buttons/).count()), "the card's hint is back (design review 14 took it out)");
    });
    // Enter on Decline reached by Shift+Tab answers, and the focus goes back to the box, not the page
    await step(p, "d-asks-key-after-pause", async () => {
      await p.keyboard.press("Enter"); await p.waitForTimeout(200);
      must((await answersOf(p)).join() === "deny", `Enter on Decline: ${await answersOf(p)} (one deny wanted)`);
      must(await p.evaluate(() => document.activeElement?.matches("[data-composer] textarea:not([aria-hidden])")), `after the answer the focus is on ${await p.evaluate(() => document.activeElement?.tagName)}`);
    });
    // the same question once more (answered by a click, asked again): its 600 ms again, the buttons off at once, and a key
    // after a pause but within them answers nothing
    await step(p, "d-asks-again", async () => {
      await p.waitForTimeout(900); await p.getByRole("button", { name: /^Decline/ }).click();
      await p.evaluate(() => window.__again((v) => ({ ...v, asking: { ...v.asking } })));
      must(await p.getByRole("button", { name: /^Decline/ }).isDisabled(), "the buttons stay enabled after an answer");
      await p.waitForTimeout(250); await p.keyboard.press("n"); await p.waitForTimeout(600);
      must(!(await p.getByRole("button", { name: /^Decline/ }).isDisabled()), "the buttons never came back");
      must((await answersOf(p)).join() === "deny,deny", `a key in the second question's first 600 ms answered: ${await answersOf(p)} (deny,deny wanted)`);
    });
    await ctx.close(); });
  // keys something else takes: the palette (typing "auto" there), an input method composing, the window coming back
  block(async () => { const [ctx, p] = await ctxOf({});
    await step(p, "d-asks-palette", async () => {
      await open(p, "Bump the TLS library"); await p.waitForTimeout(700);
      await p.locator("body").click({ position: { x: 640, y: 120 } }); await p.waitForTimeout(900);
      await p.keyboard.press("Control+k"); await p.waitForTimeout(900);
      for (const k of "auto") { await p.keyboard.press(k); await p.waitForTimeout(900); }
      must(!(await answersOf(p)).length, `typing in the palette answered: ${await answersOf(p)}`);
    });
    await esc(p); await p.locator("body").click({ position: { x: 640, y: 120 } });
    // a key on a dialog (the shortcuts) or on a menu's item (the permission mode's, a .tz-pop too) is theirs (the model
    // picker cannot open while a question waits: a reply runs)
    await step(p, "d-asks-dialog-button", async () => {
      await p.keyboard.press("Control+/"); await p.getByRole("dialog", { name: "Keyboard shortcuts" }).waitFor(); await p.waitForTimeout(900); await p.keyboard.press("n");
      await esc(p); await p.getByTitle(/^Permission mode/).click(); await p.waitForTimeout(900);
      must(await p.evaluate(() => !!document.activeElement?.closest("[role=menu]") && document.activeElement.tagName === "BUTTON"), "the menu's item has no focus");
      await p.keyboard.press("n"); await esc(p);
      must(!(await answersOf(p)).length, `a key in a dialog or a menu answered: ${await answersOf(p)}`);
    });
    await p.locator("body").click({ position: { x: 640, y: 120 } });
    await step(p, "d-asks-ime", async () => {
      await p.waitForTimeout(900);
      await p.evaluate(() => { document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "y", isComposing: true, bubbles: true, cancelable: true })); });
      await p.waitForTimeout(900);
      await p.evaluate(() => { const e = new KeyboardEvent("keydown", { key: "y", bubbles: true, cancelable: true }); Object.defineProperty(e, "keyCode", { get: () => 229 }); document.body.dispatchEvent(e); });
      must(!(await answersOf(p)).length, `a composing key answered: ${await answersOf(p)}`);
    });
    await step(p, "d-asks-focus-back", async () => {
      await p.waitForTimeout(900); await p.evaluate(() => window.dispatchEvent(new Event("focus"))); await p.keyboard.press("y");
      must(!(await answersOf(p)).length, `a key as the window came back answered: ${await answersOf(p)}`);
      await p.waitForTimeout(900); await p.keyboard.press("y"); await p.waitForTimeout(200);
      must((await answersOf(p)).join() === "allow", `y after a pause, outside the box: ${await answersOf(p)} (one allow wanted)`);
      must(await p.evaluate(() => document.activeElement?.matches("[data-composer] textarea:not([aria-hidden])")), "a key's answer left the focus on the page");
    });
    await ctx.close(); });
  // Shift+Tab onto the card, then n at once: a key on its own buttons needs no pause (it did nothing for 800 ms)
  block(async () => { const [ctx, p] = await ctxOf({});
    await step(p, "d-asks-on-card", async () => {
      await open(p, "Bump the TLS library"); await p.waitForTimeout(700);
      await p.getByRole("textbox", { name: "Message" }).focus(); await p.keyboard.press("Shift+Tab"); await p.keyboard.press("n"); await p.waitForTimeout(200);
      must((await answersOf(p)).join() === "deny", `n on the card right after Shift+Tab: ${await answersOf(p)} (one deny wanted)`);
    });
    await ctx.close(); });
  // the narrow window's sidebar (a native dialog): Escape in it shuts it and answers nothing
  block(async () => { const [ctx, p] = await ctxOf({ w: 900, h: 700 });
    await step(p, "d-asks-drawer", async () => {
      await open(p, "Bump the TLS library").catch(() => {});
      if (!(await p.getByText("Allow a shell command?").count())) { await p.getByRole("button", { name: "Conversations" }).first().click(); await p.locator("dialog[open]").locator('a[title^="Bump the TLS"]').first().click(); await p.waitForTimeout(900); }
      await p.waitForTimeout(700); await p.getByRole("button", { name: "Conversations" }).first().click(); await p.locator("dialog[open]").waitFor(); await p.waitForTimeout(900);
      await p.keyboard.press("Escape"); await p.waitForTimeout(300);
      must(!(await answersOf(p)).length, `Escape in the sidebar answered: ${await answersOf(p)}`);
      must(!(await p.locator("dialog[open]").count()), "the sidebar stayed open");
    });
    await ctx.close(); });
  // what makes a question destructive: the core's `risky` (with its `risky_why`), an older core's note with "always =",
  // risky with a note that is no reason (a chat's hand-off): never Always, `a` allows nothing, the reason or else the note
  for (const [name, asking, reason] of [
    ["d-asks-risky-field", { risky: true, risky_why: "git reset --hard: drops uncommitted changes", once: true, note: "once only" }, "git reset --hard: drops uncommitted changes"],
    ["d-asks-risky-old-note", { once: false, note: "auto asks: git push --force: rewrites the remote's history · always = this command" }, "git push --force: rewrites the remote's history"],
    ["d-asks-risky-handoff", { risky: true, once: true, note: "once only: the agent is answering a chat's question" }, "once only: the agent is answering a chat's question"],
  ]) block(async () => {
    const [ctx, p] = await ctxOf({ extra: `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { const m = p?.msg; if (m?.type === "view" && m.session_id === "p2" && m.asking) m.asking = { ...m.asking, what: "git push --force origin main", ...${JSON.stringify(asking)} }; return emit(e, p); }; })();` });
    await step(p, name, async () => {
      await open(p, "Bump the TLS library"); await p.getByText("Allow a shell command?").waitFor(); await p.waitForTimeout(700);
      must(!!(await p.getByText(reason, { exact: true }).count()), `"${reason}" not on the card`);
      must(!(await p.getByRole("button", { name: /^Always/ }).count()), "a destructive question offers Always");
      must(!/bg-accent/.test(await p.getByRole("button", { name: /^Allow/ }).getAttribute("class")), "Allow is the filled accent button");
      await p.locator("body").click({ position: { x: 640, y: 120 } }); await p.waitForTimeout(900); await p.keyboard.press("a"); await p.waitForTimeout(200);
      must(!(await answersOf(p)).length, `a answered a destructive question: ${await answersOf(p)}`);
    });
    await ctx.close();
  });
  // a failed step said folded too, in the result colour ("1 failed"); a stopped, declined or running one is no failure
  block(async () => { const fail = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { const m = p?.msg; if (m?.type === "view" && m.session_id === "p1") m.blocks = m.blocks.map((b) => b.id === "t3" ? { ...b, error: true, result: "cat: nope.txt: No such file or directory" } : b.id === "t2" ? { ...b, error: true, stopped: true } : b.id === "t4" ? { ...b, error: true, declined: true } : b.id === "t7" ? { ...b, error: true } : b); return emit(e, p); }; })();`;
    const [ctx, p] = await ctxOf({ extra: fail });
    await step(p, "d-workfold-failed", async () => {
      await open(p, "The upload e2e test fails"); await p.getByText(/^Worked \d+ (min|s)/).first().waitFor({ timeout: 4000 });
      const folds = await p.locator("main button[aria-expanded]").filter({ hasText: /^(Worked|Working)/ }).allInnerTexts();
      const said = folds.map((f) => f.replace(/\s+/g, " ").trim());
      must(said.filter((f) => /\b1 failed$/.test(f)).length === 1 && /^Worked 2 min 48 s/.test(said.find((f) => /failed/.test(f)) ?? ""), `the folds: ${JSON.stringify(said)} (one … 1 failed wanted)`);
    });
    await ctx.close(); });
  // a name the user gave stands while its reply runs: the working row and the header showed the first message instead,
  // and the name only once the reply ended (the user, 2026-11-25)
  block(async () => { const named = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { const m = p?.msg; if (m?.type === "sessions") m.dirs = m.dirs.map((d) => ({ ...d, list: d.list.map((r) => r.id === "p1" ? { ...r, first: "Office lunch app", named: true } : r) })); return emit(e, p); }; })();`;
    const [ctx, p] = await ctxOf({ extra: named });
    await step(p, "d-renamed-while-working", async () => {
      await open(p, "Office lunch app"); await p.waitForTimeout(500);
      const head = await p.locator("main > header h1").innerText(), rows = await side(p).innerText();
      must(head === "Office lunch app", `the header: "${head}" (the name wanted)`);
      must(!/Fix the flaky retry test/.test(rows), "a sidebar row still shows the first message");
    });
    await ctx.close(); });
  // the model picker from the keyboard: the arrows through the rows and back up, Home and End, never a disabled row, the
  // row reached never under the sticky heads; Enter takes the one match, a "no key" row opens Settings on its key, an
  // empty search only shuts it, an input method's Enter picks nothing (the mock keeps a pick to itself: it is caught)
  block(async () => { const [ctx, p] = await ctxOf({ extra: `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T); T.invoke = async (c, a) => { if (c === "op" && a?.msg?.op === "model") window.__picked = a.msg.model; return inv(c, a); }; })();` });
    const search = p.getByLabel("Search models and providers");
    const row = () => p.evaluate(() => [...document.querySelectorAll("button[data-row]:not(:disabled)")].indexOf(document.activeElement));
    // (the pill by its role: a title is the tooltip's once the pointer has been on it)
    const pick = async () => { await p.locator("[data-composer] button[aria-haspopup=dialog]").first().click(); await search.waitFor(); };
    await step(p, "d-picker-arrows", async () => {
      await pick(); await p.keyboard.press("ArrowDown"); await p.keyboard.press("ArrowDown");
      must((await row()) === 1, `down twice: row ${await row()} (1 wanted)`);
      await p.keyboard.press("End"); const n = await p.evaluate(() => document.querySelectorAll("button[data-row]:not(:disabled)").length);
      must((await row()) === n - 1, `End: row ${await row()} of ${n}`);
      await p.keyboard.press("Home"); must((await row()) === 0, `Home: row ${await row()}`);
      await p.keyboard.press("ArrowUp");
      must((await p.evaluate(() => document.activeElement?.getAttribute("aria-label"))) === "Search models and providers", "ArrowUp from the first row left the search");
    });
    // a long list down row by row, End, then up row by row: each row reached shows whole, below the sticky heads and
    // above the bottom fade (22 px)
    await step(p, "d-picker-scroll", async () => {
      const hidden = () => p.evaluate(() => { const r = document.activeElement.getBoundingClientRect(), list = document.activeElement.closest(".tz-scrollfade").getBoundingClientRect(), head = document.querySelector(".tz-pop .sticky")?.getBoundingClientRect();
        return [head ? Math.round(head.bottom - r.top) : 0, Math.round(r.bottom - (list.bottom - 22))]; });
      await search.fill("a"); await p.waitForTimeout(200); await search.focus();
      // (as many steps as there are rows: one more up is the search's)
      const all = await p.locator("button[data-row]:not(:disabled)").count(); must(all > 8, `a list of ${all} rows`);
      for (const [key, n] of [["ArrowDown", all], ["End", 1], ["ArrowUp", all - 1]]) for (let i = 0; i < n; i++) {
        await p.keyboard.press(key); const [top, bottom] = await hidden();
        must(top <= 0 && bottom <= 0, `after ${key}: a row ${top > 0 ? `${top} px under the sticky heads` : `${bottom} px into the bottom fade`}`);
      }
      await search.focus();
    });
    await step(p, "d-picker-disabled", async () => {
      await search.fill("glm 5.3"); await p.waitForTimeout(200);
      const [all, on] = await p.evaluate(() => [document.querySelectorAll("button[data-row]").length, document.querySelectorAll("button[data-row]:not(:disabled)").length]);
      must(all > on, `no disabled row to skip (${all} rows, ${on} enabled)`);
      const seen = [];
      for (let i = 0; i < on + 1; i++) { await p.keyboard.press("ArrowDown"); seen.push(await p.evaluate(() => document.activeElement?.disabled ? "disabled" : document.activeElement?.hasAttribute("data-row") ? "row" : "other")); }
      must(seen.every((x) => x === "row"), `the arrows reached: ${seen}`);
    });
    await step(p, "d-picker-ime", async () => {
      await search.focus(); await search.fill("mock coder");
      await p.evaluate(() => document.querySelector('[aria-label="Search models and providers"]').dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", isComposing: true, bubbles: true, cancelable: true })));
      await p.waitForTimeout(300);
      must(!!(await search.count()) && !(await p.evaluate(() => window.__picked)), "an input method's Enter picked");
    });
    await step(p, "d-picker-enter", async () => {
      await p.keyboard.press("Enter"); await p.waitForTimeout(300);
      must(!(await search.count()), "Enter left the picker open");
      must((await p.evaluate(() => window.__picked)) === "mock-coder-7b", `Enter picked ${await p.evaluate(() => window.__picked)}`);
    });
    await step(p, "d-picker-enter-empty", async () => {
      await p.evaluate(() => { window.__picked = undefined; }); await pick(); await p.keyboard.press("Enter"); await p.waitForTimeout(300);
      must(!(await search.count()) && !(await p.evaluate(() => window.__picked)), `an empty search's Enter: open ${await search.count()}, picked ${await p.evaluate(() => window.__picked)}`);
    });
    await step(p, "d-picker-enter-no-key", async () => {
      await pick(); await search.fill("cerebras"); await p.keyboard.press("Enter"); await p.waitForTimeout(700);
      const at = await p.evaluate(() => document.activeElement?.getAttribute("aria-label"));
      must(at === "Cerebras key", `Enter on a no-key row: focus on ${at} (Cerebras key wanted)`);
    });
    await ctx.close(); });
  // a message claude cannot take, in a conversation: back in the box, the error beside it, no row; a mode's notice leaves
  // it; after a message that goes, nothing of it at the top either; an error of the core's that is no refused send (a
  // command's reply) stays a row, as before
  block(async () => { const [ctx, p] = await ctxOf({ extra: "window.__NO_CLAUDE__ = true;" + LAST });
    const box = p.getByRole("textbox", { name: "Message" }), alert = () => p.getByRole("alert").filter({ hasText: "Claude Code isn't installed." });
    await step(p, "d-send-refused-conversation", async () => {
      await open(p, "Names for a grey cat"); await box.fill("write me a haiku about rain"); await p.getByTitle("Send (Enter)").click();
      await alert().waitFor({ state: "visible", timeout: 4000 });
      await p.waitForFunction(() => document.querySelector('textarea[aria-label="Message"]')?.value === "write me a haiku about rain", null, { timeout: 4000 });
      must(!(await p.locator("[data-msg]").getByText(/starting claude/).count()), "the error is a row of the conversation");
      await p.evaluate(() => window.__again((v) => ({ ...v, mode: "plan", blocks: [...v.blocks, { kind: "notice", text: "mode: plan", error: false }] })));
      await p.waitForTimeout(200); must(!!(await alert().count()), "a mode's notice took the error away");
      // ...and another model does (design review 14: it stood after another model was picked)
      await p.evaluate(() => window.__again((v) => ({ ...v, model: "mock-coder-7b" })));
      await p.waitForTimeout(200); must(!(await alert().count()), "another model left the refusal standing");
    });
    await step(p, "d-send-after-refused", async () => {
      await p.evaluate(() => { window.__NO_CLAUDE__ = false; window.__DRAFT_SEND_SUCCESS__ = true; });
      await p.getByTitle("Send (Enter)").click();
      await p.locator("[data-msg]").getByText("write me a haiku about rain", { exact: true }).waitFor({ state: "visible", timeout: 4000 });
      must(!(await p.locator("[data-msg]").getByText(/starting claude/).count()) && !(await alert().count()), "the refused send's error is still on screen");
    });
    await step(p, "d-command-error-row", async () => {
      await p.evaluate(() => window.__again((v) => ({ ...v, activity: "Done", blocks: [...v.blocks, { kind: "done", ok: true, secs: 1, turns: 1, cost: 0, usage: v.usage, stopped: false }, { kind: "notice", text: "github: removed", error: true }] })));
      await p.locator("[data-msg]").getByText("github: removed").waitFor({ state: "visible", timeout: 4000 });
      must(!(await p.getByRole("alert").count()), "a command's error stood over the box");
    });
    // a refusal that brought no notice (a model being restored, /create): an error more than a second later is not its own
    await step(p, "d-refused-without-notice", async () => {
      await p.evaluate(() => { const { tid } = window.__lastView; window.__TAURI_INTERNALS__.emit("tazuna-view", { tid, msg: { type: "send_rejected", text: "kept" } }); });
      await p.waitForTimeout(1300);
      await p.evaluate(() => window.__again((v) => ({ ...v, blocks: [...v.blocks, { kind: "notice", text: "linear: added, connecting…", error: true }] })));
      await p.locator("[data-msg]").getByText("linear: added, connecting…").waitFor({ state: "visible", timeout: 4000 });
      must(!(await p.getByRole("alert").count()), "a later error was taken for the refusal");
    });
    await ctx.close(); });
  // the core's word for it (`rejected` on the notice) where the message showed first (the router's check, then the
  // refusal): message and error leave the conversation, the words are back in the box once, the error over it
  block(async () => { const routed = `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T); T.invoke = async (c, a) => { if (c === "send" && window.__lastView) { const { tid, msg } = window.__lastView;
      T.view(tid, { ...msg, from: 0, blocks: [...msg.blocks, { kind: "prompt", text: a.text }, ...(window.__modeBetween ? [{ kind: "notice", text: "mode: plan", error: false }] : [])] });
      setTimeout(() => { T.emit("tazuna-view", { tid, msg: { type: "send_rejected", ...a.draft } }); T.view(tid, { ...window.__lastView.msg, from: 0, blocks: [...window.__lastView.msg.blocks, { kind: "notice", text: "starting claude (is it installed and on PATH?): No such file or directory (os error 2)", error: true, ended: true, rejected: true }] }); }, 60); return null; } return inv(c, a); }; })();`;
    const [ctx, p] = await ctxOf({ extra: LAST + routed });
    const box = p.getByRole("textbox", { name: "Message" });
    // a new chat: the start page stays, its title and the sidebar do not take the refused words
    await step(p, "d-send-refused-fresh", async () => {
      await box.fill("write me a haiku about rain"); await p.getByTitle("Send (Enter)").click();
      await p.getByRole("alert").filter({ hasText: "Claude Code isn't installed." }).waitFor({ state: "visible", timeout: 4000 }); await p.waitForTimeout(300);
      must((await box.inputValue()) === "write me a haiku about rain", `the box holds "${await box.inputValue()}"`);
      must(!!(await p.getByText("What are we working on?").count()), "the start page went");
      must((await p.locator("main > header").innerText()).includes("New chat"), `the header reads "${await p.locator("main > header").innerText()}"`);
      must(!(await side(p).getByText(/haiku about rain/i).count()), "the sidebar took the refused words");
    });
    // with attachments: its prompt holds the paths after the text (as the box sends it), and still leaves with its refusal
    await step(p, "d-send-refused-attachments", async () => {
      await box.fill("look at this"); await p.getByTitle("Attach files or images (or drop them on the window)").click();
      await p.getByRole("button", { name: /Remove Screenshot/ }).waitFor({ state: "visible" }); await p.getByTitle("Send (Enter)").click(); await p.waitForTimeout(600);
      must(await p.getByRole("button", { name: /Remove Screenshot/ }).isVisible(), "the attachments did not come back");
      must(!(await p.locator("[data-msg]").count()), `the refused message is a row: ${JSON.stringify(await p.locator("[data-msg]").allInnerTexts())}`);
      const chip = p.getByRole("button", { name: /^Remove (Screenshot|retry-policy)/ });
      await box.fill(""); while (await chip.count()) await chip.first().click();
    });
    // a mode picked during the router's check: its notice between the message and the refusal; the message still leaves
    await step(p, "d-send-refused-mode-between", async () => {
      await p.evaluate(() => { window.__modeBetween = true; });
      await box.fill("draw a cat"); await p.getByTitle("Send (Enter)").click(); await p.waitForTimeout(600);
      must((await box.inputValue()) === "draw a cat", `the box holds "${await box.inputValue()}"`);
      must(!(await p.locator("[data-msg]").getByText("draw a cat", { exact: true }).count()), "the refused message stayed a row past the mode's notice");
      await box.fill(""); await p.evaluate(() => { window.__modeBetween = false; });
    });
    await step(p, "d-send-refused-routed", async () => {
      await open(p, "Names for a grey cat"); await box.fill("write me a haiku about rain"); await p.getByTitle("Send (Enter)").click();
      await p.getByRole("alert").filter({ hasText: "Claude Code isn't installed." }).waitFor({ state: "visible", timeout: 4000 });
      await p.waitForTimeout(300);
      must((await box.inputValue()) === "write me a haiku about rain", `the box holds "${await box.inputValue()}"`);
      must(!(await p.locator("[data-msg]").getByText("write me a haiku about rain", { exact: true }).count()), "the refused message is still a row");
      must(!(await p.locator("[data-msg]").getByText(/starting claude/).count()), "the error is a row");
    });
    await ctx.close(); });
  // design review 13, D1-D4 of mockups/v10.html
  // D1: the mark writes on the running reply's Working row and pulses in the sidebar;
  // mark at work; with reduced motion all of it still. Its tokens are the output of the calls after the last finished turn,
  // from the view alone: a reply begun out of sight counts its calls at once, a message queued during it does not start the
  // count again, and a subagent's tokens (its whole context) are not added
  block(async () => { const live = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { const m = p?.msg; if (m?.type === "view" && m.session_id === "p1" && !m.calls.some((c) => c.block === 10)) m.calls.push({ block: 10, fresh: 3000, cached: 9000, out: 1234, cost: 0.01, first_ms: 800, tps: 60, total_ms: 4000 }); return emit(e, p); }; })();`;
    const task = { id: "bg1", kind: "local_agent", agent: "explorer", description: "Find the flaky tests", status: "running", running: true, doing: "", tokens: 47000, tools: 2, calls: [], secs: null };
    for (const [motion, R] of [["no-preference", ""], ["reduce", "-still"]]) for (const theme of ["dark", "light"]) {
      const [ctx, p] = await ctxOf({ theme, extra: live + LAST, scale: 2, motion }), N = `${theme[0]}-d1-working${R}`;
      const fold = p.locator("main button[aria-expanded]").filter({ hasText: /^Working/ });
      const brand = side(p).locator(".tz-mark");
      const text = () => fold.evaluate((b) => b.innerText.replace(/\s+/g, " ").trim());
      await step(p, N, async () => {
        const ready = await p.locator("main .tz-mark").evaluate((mark) => [mark.querySelectorAll("path").length, mark.getAnimations({ subtree: true }).length]);
        must(ready.join() === "4,0", `new chat's mark: ${ready} (four still strokes wanted)`);
        await open(p, "Fix the flaky retry test"); await fold.waitFor({ timeout: 4000 }); await p.mouse.move(5, 400); await p.waitForTimeout(300);
        const seen = await fold.evaluate((b) => {
          const mark = b.querySelector(".tz-mark"), guide = mark.querySelector(".tz-mark-guide"), word = b.querySelector(".tz-shimmer");
          const paths = [...mark.querySelectorAll(".tz-mark-strokes > path")];
          const frames = (ms) => paths.map((path) => {
            const [anim] = path.getAnimations();
            if (anim) { anim.pause(); anim.currentTime = ms; }
            return getComputedStyle(path).clipPath;
          });
          const start = frames(0), drawing = frames(200), complete = frames(1100), holding = frames(2500);
          const anim = paths.map((path) => getComputedStyle(path).animationName);
          for (const path of paths) for (const a of path.getAnimations()) a.play();
          return { size: mark.getBoundingClientRect().width, anim, start, drawing, complete, holding, guide: getComputedStyle(guide).display,
            shimmer: word ? getComputedStyle(word).backgroundImage.slice(0, 15) : "", text: b.innerText.replace(/\s+/g, " ").trim() };
        });
        log.push(`${N}: ${JSON.stringify(seen)}`);
        // 16 px, a CSS pixel per cell of its grid (design review 14: at 10 px a grey smudge)
        must(seen.size === 16 && seen.anim.length === 4, `no 16 px, four-stroke mark at work on the row: ${JSON.stringify(seen)}`);
        if (R) {
          must(seen.anim.every((a) => a === "none") && seen.start.every((c) => c === "none") && seen.guide === "none" && seen.shimmer === "none", "reduced motion did not show the still mark and plain text");
        } else {
          must(seen.anim.join() === "tz-mark-crown,tz-mark-first,tz-mark-second,tz-mark-hook" && seen.guide !== "none" && seen.shimmer.startsWith("linear-gradient"), "the Working row did not write the mark");
          must(seen.start[0] !== seen.drawing[0] && seen.drawing[0] !== seen.complete[0] && seen.start.slice(1).join() === seen.drawing.slice(1).join(), "the crown did not draw smoothly ahead of the other strokes");
          must(seen.start.every((c, i) => c !== seen.complete[i]) && seen.complete.join() === seen.holding.join(), "the completed hand was not held");
        }
        const pulse = await brand.evaluate((mark) => {
          const svg = mark.querySelector("svg"), [anim] = svg.getAnimations();
          if (!anim) return { opacity: +getComputedStyle(svg).opacity };
          anim.pause(); anim.currentTime = 0;
          const dim = +getComputedStyle(svg).opacity;
          anim.currentTime = 1200;
          const bright = +getComputedStyle(svg).opacity;
          anim.play();
          return { dim, bright, duration: anim.effect.getTiming().duration, strokes: mark.querySelectorAll("path").length };
        });
        must(R ? pulse.opacity === 1 : pulse.dim === .67 && pulse.bright === 1 && pulse.duration === 2400 && pulse.strokes === 4, `sidebar mark: ${JSON.stringify(pulse)}`);
        await fold.screenshot({ path: `${OUT}/${N}-row.png` });
        await brand.screenshot({ path: `${OUT}/${N}-brand.png` });
      });
      if (!R && theme === "dark") {
        // the reply was running when the window first saw it: its call is counted at once (the call before it, a finished
        // turn's, is not)
        await step(p, "d-d1-tokens-off-screen", async () => { must(/^Working \S+ s\s*↓ 1\.2k tokens/.test(await text()), `the row reads "${await text()}" (↓ 1.2k tokens wanted)`); });
        await step(p, "d-d1-tokens-queued", async () => {
          await p.evaluate(() => window.__again((m) => ({ ...m, blocks: [...m.blocks, { kind: "prompt", text: "and update the docs" }], calls: [...m.calls, { block: m.blocks.length + 1, fresh: 900, cached: 9000, out: 800, cost: 0.004, first_ms: 600, tps: 60, total_ms: 3000 }] })));
          await p.waitForTimeout(300);
          must(/↓ 2\.0k tokens/.test(await p.locator("main").innerText()), `after a queued message and a call: "${await text().catch(() => "no row")}" (↓ 2.0k tokens wanted)`);
        });
        await step(p, "d-d1-tokens-subagent", async () => {
          await p.evaluate((t) => window.__again((m) => ({ ...m, tasks: [t] })), task); await p.waitForTimeout(300);
          const all = await p.locator("main").innerText();
          must(/↓ 2\.0k tokens/.test(all) && !/↓ 4\d\.\dk/.test(all), `a subagent's 47k tokens counted as output: "${await text().catch(() => "no row")}"`);
        });
      }
      // a conversation at rest beside it: the sidebar's mark still works, for the reply running in the other
      if (!R) await step(p, `${N}-other`, async () => {
        await open(p, "Why is the CI build");
        must(await brand.locator("svg").evaluate((svg) => getComputedStyle(svg).animationName) === "tz-mark-pulse", "the sidebar's mark stopped while p1 runs");
        await p.getByTitle(/^The receipt:/).last().click();
        const receipt = await p.locator("main .tz-slip .tz-mark").evaluate((mark) => [mark.querySelectorAll("path").length, mark.getAnimations({ subtree: true }).length]);
        must(receipt.join() === "4,0", `receipt's mark: ${receipt} (four still strokes wanted)`);
      });
      await ctx.close();
    } });
  // a side chat drawn again (away to another conversation and back; its own is working, so it stays open) still counts its
  // running reply's tokens
  block(async () => { const sideBusy = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { const m = p?.msg; if (m?.type === "view" && m.session_id === "f1") { m.activity = "Thinking"; if (!m.blocks.some((b) => b.text === "why the fake clock?")) m.blocks.push({ kind: "prompt", text: "why the fake clock?" }); m.calls = [{ block: m.blocks.length, fresh: 900, cached: 8000, out: 1234, cost: 0.002, first_ms: 500, tps: 60, total_ms: 2000 }]; } return emit(e, p); }; })();`;
    const [ctx, p] = await ctxOf({ extra: sideBusy }), st = p.locator('aside[aria-label="Side chat"] [role=status]').first();
    await step(p, "d1-side-chat-remount", async () => {
      await open(p, "Fix the flaky retry test"); await p.getByRole("button", { name: "Side chat", exact: true }).click(); await st.waitFor({ timeout: 4000 });
      must(/↓ 1\.2k tokens/.test(await st.innerText()), `the side chat: "${await st.innerText()}"`);
      must((await st.locator(".tz-mark-write .tz-mark-strokes > path").count()) === 4, "the standalone Working row does not write the mark");
      await open(p, "Why is the CI build"); must(!(await st.count()), "the side chat shows beside another conversation");
      // back by its working row, titled by its first message
      await open(p, "The retry test fails on CI"); await st.waitFor({ timeout: 4000 });
      must(/↓ 1\.2k tokens/.test(await st.innerText()), `the side chat drawn again: "${await st.innerText()}"`);
    });
    await ctx.close(); });
  // a conversation out of sight that finishes is notified by the name the user gave it, found through every session it has
  // been (here an earlier one, not the one it was opened by)
  block(async () => { const named = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { const m = p?.msg;
      if (m?.type === "sessions") m.dirs = m.dirs.map((d) => d.list.some((r) => r.id === "p1") ? { ...d, list: [...d.list.filter((r) => r.id !== "p0"), { id: "p0", first: "Office lunch app", named: true, last_at: 1, messages: 2, model: "claude-opus-5-5" }] } : d);
      if (m?.type === "view" && m.session_id === "p1") { m.earlier_sessions = ["p0"]; window.__p1 = { tid: p.tid, msg: m }; }
      return emit(e, p); }; })();`;
    const [ctx, p] = await ctxOf({ extra: named });
    await step(p, "d-notify-name", async () => {
      await open(p, "Fix the flaky retry test"); await open(p, "Why is the CI build");
      await p.evaluate(() => { const { tid, msg } = window.__p1; window.__TAURI_INTERNALS__.view(tid, { ...msg, from: 0, activity: "Done" }); }); await p.waitForTimeout(400);
      const told = await p.evaluate(() => window.__SENT__.filter(([c]) => c === "notify").map(([, a]) => `${a.title}: ${a.body}`));
      must(told.includes("tazuna is done: Office lunch app"), `notified: ${JSON.stringify(told)} ("tazuna is done: Office lunch app" wanted)`);
    });
    await ctx.close(); });
  // D2: each accent, chosen in Settings, in both themes: its tokens set and kept, on-accent text, the selected row and the
  // accent-soft tag read 4.5:1 or more; the swatches by keyboard; the accents in the command palette
  block(async () => { const ACC = { Ai: ["#1d5f86", "#86b9db"], Indigo: ["#3d4aa8", "#8f9bf0"], Jade: ["#2f7a5e", "#6cc3a0"], Amber: ["#9a5f12", "#e3b25f"], Rose: ["#a8425f", "#ec8fae"], Graphite: ["#45433e", "#c9c4b9"] };
    const contrast = (p) => p.evaluate(() => {
      const rgb = (v) => { const d = document.createElement("i"); d.style.color = v; document.body.append(d); const c = getComputedStyle(d).color; d.remove(); const n = c.replace(/^[^(]*\(/, "").match(/[\d.]+/g).map(Number); return c.startsWith("color(") ? n.slice(0, 3).map((x) => x * 255) : n.slice(0, 3); };
      const L = (c) => { const [r, g, b] = c.map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
      const cr = (a, b) => { const [x, y] = [L(rgb(a)), L(rgb(b))]; return +((Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)).toFixed(2); };
      return { "on-accent": cr("var(--on-accent)", "var(--accent)"), "faint on selected": cr("var(--faint)", "var(--selected)"), "ink-2 on selected": cr("var(--ink-2)", "var(--selected)"),
        "muted on accent-soft": cr("var(--muted)", "var(--accent-soft)"), "accent-ink on accent-soft": cr("var(--accent-ink)", "var(--accent-soft)"), "accent-ink on field": cr("var(--accent-ink)", "var(--field)") };
    });
    for (const theme of ["dark", "light"]) {
      const [ctx, p] = await ctxOf({ theme }), T = theme[0];
      await open(p, "Why is the CI build"); await p.getByRole("textbox", { name: "Message" }).fill("Make the cache key include the lockfile");
      for (const [n, [l, d]] of Object.entries(ACC)) { await step(p, `${T}-d2-accent-${n.toLowerCase()}`, async () => {
        await p.keyboard.press("Control+,"); await p.getByRole("radio", { name: n, exact: true }).click(); await p.waitForTimeout(200);
        const got = await p.evaluate(() => ({ accent: getComputedStyle(document.documentElement).getPropertyValue("--accent").trim(), kept: localStorage.getItem("tazuna.accent") }));
        must(got.accent === (theme === "dark" ? d : l) && got.kept === n, `${n}: ${JSON.stringify(got)}`);
        const c = await contrast(p);
        log.push(`${T}-d2 ${n}: ${JSON.stringify(c)}`);
        must(Object.values(c).every((x) => x >= 4.5), `${n} under 4.5:1: ${JSON.stringify(c)}`);
        await p.screenshot({ path: `${OUT}/${T}-d2-accent-${n.toLowerCase()}-settings.png` });
        await esc(p);
      });
      // the selected row has a bar in the accent at its left, so it never reads as a hovered one (Graphite's fill is a hover's grey)
      await step(p, `${T}-d2-selected-${n.toLowerCase()}`, async () => {
        await side(p).locator("a:not(.bg-selected)").nth(2).hover(); await p.waitForTimeout(200);
        const sel = await p.evaluate(() => {
          const rgb = (v) => { const d = document.createElement("i"); d.style.color = v; document.body.append(d); const c = getComputedStyle(d).color; d.remove(); const n = c.replace(/^[^(]*\(/, "").match(/[\d.]+/g).map(Number); return c.startsWith("color(") ? n.slice(0, 3).map((x) => x * 255) : n.slice(0, 3); };
          const L = (c) => { const [r, g, b] = c.map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
          const cr = (a, b) => { const [x, y] = [L(rgb(a)), L(rgb(b))]; return +((Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)).toFixed(2); };
          const row = document.querySelector("aside[aria-label=Conversations] .bg-selected"), bar = row && getComputedStyle(row, "::before");
          return { bar: bar ? `${bar.width} × ${parseFloat(bar.height)}` : "no selected row", wide: parseFloat(bar?.width) >= 2 && parseFloat(bar?.height) >= 12, told: bar ? cr(bar.backgroundColor, "var(--selected)") : 0, fill: cr("var(--selected)", "var(--hover)") };
        });
        log.push(`${T}-d2 ${n} selected: ${JSON.stringify(sel)}`);
        must(sel.wide && sel.told >= 3, `${n}: the selected row is not told from a hovered one: ${JSON.stringify(sel)}`);
      }); }
      // kept: a new window comes up in it
      await step(p, `${T}-d2-accent-kept`, async () => { await p.reload(); await p.waitForTimeout(900); must(await p.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--accent").trim()) === (theme === "dark" ? ACC.Graphite[1] : ACC.Graphite[0]), "the accent did not last a reload"); });
      await step(p, `${T}-d2-swatch-keys`, async () => {
        await p.keyboard.press("Control+,"); await p.getByRole("radio", { name: "Graphite" }).focus(); await p.keyboard.press("ArrowRight");
        const at = await p.evaluate(() => `${document.activeElement?.getAttribute("aria-label")} ${document.activeElement?.getAttribute("aria-checked")} ${localStorage.getItem("tazuna.accent")} ${document.querySelectorAll('[role=radiogroup][aria-label=Accent] [tabindex="0"]').length}`);
        must(at === "Ai true Ai 1", `ArrowRight from Graphite: ${at} (Ai true Ai 1 wanted)`);
      });
      await p.keyboard.press("ArrowRight"); await p.keyboard.press("ArrowRight"); await esc(p);
      await step(p, `${T}-d2-accent-jade-window`, async () => { await p.getByRole("textbox", { name: "Message" }).focus(); });
      await step(p, `${T}-d2-palette`, async () => {
        await p.keyboard.press("Control+k"); await p.keyboard.type("accent"); await p.waitForTimeout(250);
        const rows = await p.locator("[role=dialog] button[data-i]").allInnerTexts();
        must(rows.length === 6 && rows.some((r) => /Accent: Jade\s*now/.test(r)), `the palette: ${JSON.stringify(rows)}`);
        await p.screenshot({ path: `${OUT}/${T}-d2-palette-rows.png` });
        await p.keyboard.press("ArrowDown"); await p.keyboard.press("ArrowDown"); await p.keyboard.press("ArrowDown"); await p.keyboard.press("Enter"); await p.waitForTimeout(200);
        must(await p.evaluate(() => localStorage.getItem("tazuna.accent")) === "Amber", "the palette's Accent: Amber did not take");
      });
      await p.evaluate(() => { localStorage.removeItem("tazuna.accent"); });
      log.push(`${theme} D2 page errors: ${JSON.stringify(p.errs.slice(0, 5))}`);
      await ctx.close();
    } });
  // the accent is an attribute, not the root's inline style: a plugin's theme.set (that style) outlives a flip of the theme
  // and a change in Settings, and wins over the chosen accent; Ai (the default) takes the attribute off
  block(async () => { const [ctx, p] = await ctxOf({ theme: "dark" });
    const now = () => p.evaluate(() => `${getComputedStyle(document.documentElement).getPropertyValue("--accent").trim()} ${document.documentElement.dataset.accent ?? "-"}`);
    await step(p, "d2-plugin-accent-kept", async () => {
      await p.evaluate(() => document.documentElement.style.setProperty("--accent", "#b4473a"));
      await p.keyboard.press("Control+Shift+L"); await p.waitForTimeout(200);
      must((await now()) === "#b4473a -", `after a flip: ${await now()}`);
      await p.keyboard.press("Control+,"); await p.getByRole("radio", { name: "Jade" }).click(); await p.waitForTimeout(200);
      must((await now()) === "#b4473a jade", `after Jade in Settings: ${await now()}`);
      await esc(p); await p.keyboard.press("Control+Shift+L"); await p.waitForTimeout(200);
      must((await now()) === "#b4473a jade", `after a second flip: ${await now()}`);
      // the plugin off: the chosen accent, in the theme of now (dark again)
      await p.evaluate(() => document.documentElement.style.removeProperty("--accent")); await p.waitForTimeout(100);
      must((await now()) === "#6cc3a0 jade", `the plugin gone: ${await now()}`);
      await p.keyboard.press("Control+,"); await p.getByRole("radio", { name: "Indigo" }).click(); await p.waitForTimeout(200);
      must((await now()) === "#8f9bf0 indigo", `Indigo: ${await now()}`);
      await p.getByRole("radio", { name: "Ai", exact: true }).click(); await p.waitForTimeout(200);
      must((await now()) === "#86b9db -", `Ai: ${await now()}`);
    });
    await esc(p); await ctx.close(); });
  // what means a state keeps the live indigo under any accent: the status bar's meters, the sidebar's working row, a
  // running step's spinner (an amber or rose accent read as a warning or an error)
  for (const theme of ["dark", "light"]) for (const accent of ["Amber", "Rose"]) block(async () => {
    const [ctx, p] = await ctxOf({ theme, extra: `localStorage.setItem("tazuna.accent", "${accent}");` }), N = `${theme[0]}-d2-state-${accent.toLowerCase()}`;
    await step(p, N, async () => {
      await open(p, "Fix the flaky retry test"); await p.waitForTimeout(300);
      const seen = await p.evaluate(() => {
        const live = getComputedStyle(document.documentElement).getPropertyValue("--live").trim(), want = (h) => `rgb(${[1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)).join(", ")})`;
        const fills = [...document.querySelectorAll(".bg-live")].map((e) => getComputedStyle(e).backgroundColor), marks = [...document.querySelectorAll(".text-live")].map((e) => getComputedStyle(e).color);
        return { accent: getComputedStyle(document.documentElement).getPropertyValue("--accent").trim(), live, fills: fills.length, marks: marks.length, off: [...fills, ...marks].filter((c) => c !== want(live)) };
      });
      log.push(`${N}: ${JSON.stringify(seen)}`);
      must(seen.live === (theme === "dark" ? "#86b9db" : "#1d5f86") && seen.accent !== seen.live, `the tokens: ${JSON.stringify(seen)}`);
      must(seen.fills >= 2 && seen.marks >= 2 && !seen.off.length, `the state marks: ${JSON.stringify(seen)}`);
    });
    await ctx.close();
  });
  // D3: in a plain chat the last answer keeps its numbers and the older ones show theirs on hover and focus, their actions
  // too; an agent's run (and a chat's answers by the agent) keep every line
  block(async () => { const [ctx, p] = await ctxOf({}), shown = () => p.evaluate(() => [...document.querySelectorAll("[data-msg] div.scroll-mb-3")].map((e) => getComputedStyle(e).opacity));
    const answers = p.locator("[data-msg]").filter({ has: p.locator("div.scroll-mb-3") });
    await step(p, "d3-chat-numbers", async () => {
      await open(p, "Question 1"); await p.mouse.move(5, 400); await p.waitForTimeout(300);
      const o = await shown();
      must(o.length > 2 && o.slice(0, -1).every((x) => x === "0") && o.at(-1) === "1", `the chat's lines: ${o} (the last alone wanted)`);
    });
    await step(p, "d3-chat-hover", async () => {
      await answers.nth(-2).hover(); await p.waitForTimeout(300);
      must((await answers.nth(-2).locator("div.scroll-mb-3").evaluate((e) => getComputedStyle(e).opacity)) === "1", "an older answer's line did not show on hover");
    });
    // by keyboard: its line shows on the receipt's focus, and its actions (the next Tab stops: WebKit's Tab skips buttons,
    // so focused here) while one of them has it
    await step(p, "d3-chat-focus", async () => {
      const older = answers.nth(-3), seen = () => older.evaluate((m) => [m.querySelector("div.scroll-mb-3"), m.querySelector("div.scroll-mb-3 span.inline-flex")].map((e) => getComputedStyle(e).opacity).join() + ` ${document.activeElement?.textContent}`);
      await p.mouse.move(5, 400); await older.locator("div.scroll-mb-3 button").first().focus(); await p.waitForTimeout(300);
      must((await seen()).startsWith("1,0"), `the receipt focused: ${await seen()} (its line alone wanted)`);
      await older.locator("div.scroll-mb-3 span.inline-flex button").last().focus(); await p.waitForTimeout(300);
      must(/^1,1 Copy/.test(await seen()), `Copy focused: ${await seen()} (its line and actions wanted)`);
    });
    await step(p, "d3-agent-numbers", async () => { await open(p, "Why is the CI build"); await p.mouse.move(5, 400); await p.waitForTimeout(300); const o = await shown(); must(o.length > 1 && o.every((x) => x === "1"), `an agent's run: ${o}`); });
    await step(p, "d3-handoff-numbers", async () => { await open(p, "Will it rain in Berlin"); await p.mouse.move(5, 400); await p.waitForTimeout(300); const o = await shown(); must(o.length === 3 && o.every((x) => x === "1"), `a chat's answers by the agent: ${o}`); });
    await ctx.close(); });
  // a chat whose last reply failed at once (no answer, nothing spent, so no receipt): the answer before it keeps its line
  block(async () => { const failed = `(() => { const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T); T.emit = (e, p) => { const m = p?.msg; if (m?.type === "view" && m.session_id === "c5" && !m.blocks.some((b) => b.text === "And edge case 9?"))
      m.blocks.push({ kind: "prompt", text: "And edge case 9?" }, { kind: "notice", text: "[500]: the provider could not answer", error: true }, { kind: "done", ok: false, secs: 0, turns: 0, cost: 0, usage: { input: 0, cache_write: 0, cache_read: 0, output: 0 }, stopped: false });
      return emit(e, p); }; })();`;
    const [ctx, p] = await ctxOf({ extra: failed }), shown = () => p.evaluate(() => [...document.querySelectorAll("[data-msg] div.scroll-mb-3")].map((e) => getComputedStyle(e).opacity));
    await step(p, "d3-chat-failed-last", async () => {
      await open(p, "Question 1"); await p.getByText("the provider could not answer").first().waitFor({ timeout: 4000 }); await p.mouse.move(5, 400); await p.waitForTimeout(300);
      const o = await shown();
      must(o.length > 2 && o.slice(0, -1).every((x) => x === "0") && o.at(-1) === "1", `after a failed last reply: ${o} (the last answer's line alone wanted)`);
    });
    await ctx.close(); });
  // D4: the mode pill's tints: full warn-tinted with a filled shield and its words, plan in the accent, the rest grey; the
  // menu keeps its descriptions (the mock answers a mode with the view in it)
  block(async () => { const modes = `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T); T.invoke = async (c, a) => { if (c === "op" && a?.msg?.op === "mode") { setTimeout(() => window.__again((m) => ({ ...m, mode: a.msg.mode })), 10); return null; } return inv(c, a); }; })();`;
    for (const [theme, w, h] of [["dark", 1280, 800], ["light", 1280, 800], ["dark", 760, 640]]) {
      const [ctx, p] = await ctxOf({ theme, w, h, extra: LAST + modes }), N = `${theme[0]}-d4${w === 1280 ? "" : `-w${w}`}`;
      const pill = p.locator("[data-composer] button[aria-haspopup=menu]").filter({ hasText: /^(Auto|Ask|Edits|Review|Plan|Full)/ });
      if (w < 1000) { await p.getByRole("button", { name: "Conversations", exact: true }).click(); await p.waitForTimeout(250); }
      await open(p, "Why is the CI build");
      for (const m of ["full", "plan", "ask"]) await step(p, `${N}-mode-${m}`, async () => {
        await pill.click(); await p.getByRole("menuitemradio").filter({ hasText: new RegExp(`^${m}`, "i") }).click(); await p.mouse.move(5, 400); await p.waitForTimeout(300);
        const s = await pill.evaluate((b) => ({ tint: (b.className.match(/tz-mode-\w+/) ?? [""])[0], text: b.innerText.trim(), fill: b.querySelector("svg").getAttribute("fill"), color: getComputedStyle(b).color }));
        log.push(`${N} ${m}: ${JSON.stringify(s)}`);
        const want = { full: ["tz-mode-full", "Full, never asks", "currentColor"], plan: ["tz-mode-plan", "Plan", "none"], ask: ["", "Ask", "none"] }[m];
        must(s.tint === want[0] && s.text === want[1] && s.fill === want[2], `${m}: ${JSON.stringify(s)}, wanted ${want}`);
        await p.locator("[data-composer]").screenshot({ path: `${OUT}/${N}-mode-${m}-box.png` });
      });
      await step(p, `${N}-mode-menu`, async () => { await pill.click(); must((await p.getByRole("menuitemradio").count()) === 6 && (await p.getByText("a second model approves commands").isVisible()), "the mode menu lost its descriptions"); });
      await esc(p);
      // plan keeps the live indigo under every accent, never the accent (under Amber it looked like full)
      if (w === 1280) for (const accent of ["ai", "indigo", "jade", "amber", "rose", "graphite"]) await step(p, `${N}-plan-vs-full-${accent}`, async () => {
        await p.evaluate((a) => { if (a === "ai") delete document.documentElement.dataset.accent; else document.documentElement.dataset.accent = a; }, accent);
        const read = async (m) => { await pill.click(); await p.getByRole("menuitemradio").filter({ hasText: new RegExp(`^${m}`, "i") }).click(); await p.mouse.move(5, 400); await p.waitForTimeout(250);
          return pill.evaluate((b) => { const cs = getComputedStyle(b), root = getComputedStyle(document.documentElement), hex = (v) => `rgb(${[1, 3, 5].map((i) => parseInt(root.getPropertyValue(v).trim().slice(i, i + 2), 16)).join(", ")})`;
            return { color: cs.color, border: cs.borderColor, liveInk: hex("--live-ink"), warn: hex("--warn") }; }); };
        const plan = await read("plan");
        if (accent === "amber") await p.locator("[data-composer]").screenshot({ path: `${OUT}/${N}-plan-amber-box.png` });
        const full = await read("full");
        log.push(`${N} ${accent}: plan ${plan.color} ${plan.border}, full ${full.color} ${full.border}`);
        must(plan.color === plan.liveInk && full.color === full.warn && plan.border !== full.border, `${accent}: plan ${JSON.stringify(plan)}, full ${JSON.stringify(full)}`);
      });
      await ctx.close();
    } });
  block(async () => { const [ctx, p] = await ctxOf({ setup: false }); await step(p, "first-run-setup", async () => { await p.waitForTimeout(600); }); await ctx.close(); });
  await Promise.all(Array.from({ length: Number(process.env.AT_ONCE) || 4 }, async () => { for (let f; (f = blocks.shift()); ) await f(); }));
  fs.writeFileSync(`${OUT}/log.txt`, log.join("\n"));
  console.log(log.filter((l) => !l.startsWith("ok")).join("\n") || "every step ok", `· ${log.length} steps in ${OUT}`);
  await browser.close();
  // a failed step fails the run (design review 13: failures were only lines in the log)
  if (log.some((l) => l.startsWith("FAIL"))) process.exitCode = 1;
})();
