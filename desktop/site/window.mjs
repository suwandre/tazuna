// The window's pictures, for screens too small for the live one and for a page without script: the built window (`npm run site:window`) opened at each
// of its six ways, in both looks. It writes desk-NAME-LOOK.png (cut.py makes the page's files of them).
//   PW=playwright node desktop/site/window.mjs OUT
// With `readme` it takes the README's picture instead: one conversation with nothing open beside it, at half past twelve, as a window with its edge and
// its shadow on nothing (app-LOOK.png; `cwebp -q 86` makes docs/img/app-LOOK.webp of it).
import fs from "node:fs"; import http from "node:http"; import path from "node:path"; import { createRequire } from "node:module"; import { fileURLToPath } from "node:url";
const pw = createRequire(import.meta.url)(process.env.PW ?? "playwright"), OUT = path.resolve(process.argv[2] ?? "out/site"), WIN = fileURLToPath(new URL("../dist-window", import.meta.url)), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const at = await new Promise((r) => { const h = http.createServer((q, a) => { const f = path.join(WIN, q.url.split("?")[0]); if (!fs.existsSync(f)) { a.writeHead(404); return a.end(); } a.setHeader("content-type", types[path.extname(f)] ?? "application/octet-stream"); a.end(fs.readFileSync(f)); }).listen(0, "127.0.0.1", () => r(`http://127.0.0.1:${h.address().port}`)); });
fs.mkdirSync(OUT, { recursive: true });
// (half past twelve, whenever they are taken)
const HALF = () => { const D = Date, half = new D(); half.setHours(12, 30, 0, 0); const by = half - D.now(); globalThis.Date = class extends D { constructor(...a) { a.length ? super(...a) : super(D.now() + by); } static now() { return D.now() + by; } }; };
const b = await pw.chromium.launch(); let bad = 0; const README = process.argv[3] === "readme";
if (README) await Promise.all(["light", "dark"].map(async (look) => {
  const c = await b.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, reducedMotion: "reduce", userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36" }), p = await c.newPage(); p.on("pageerror", (e) => { bad++; console.log(look, e.message); });
  await p.addInitScript(HALF);
  await p.goto(`${at}/index.html?look=${look}`); await p.evaluate(() => window.tazuna.ready); await p.evaluate(() => window.tazuna.go("talk")); await sleep(1200); await p.setViewportSize({ width: 1240, height: 800 }); await sleep(600);
  const shut = p.locator(".tz-dock .tz-dockhead button").last(); if (await shut.count()) await shut.click(); await p.mouse.move(620, 799); await p.evaluate(() => document.activeElement?.blur()); await sleep(900); const shot = (await p.screenshot()).toString("base64");
  const f = await (await b.newContext({ viewport: { width: 1290, height: 850 }, deviceScaleFactor: 2 })).newPage(); await f.setContent(`<body style="margin:0;background:none"><img src="data:image/png;base64,${shot}" style="display:block;width:1240px;margin:8px 25px 42px;border-radius:12px;box-shadow:0 0 0 1px ${look === "dark" ? "#ffffff38" : "#00000024"}, 0 14px 26px -8px #0000004d">`); await sleep(300);
  await f.screenshot({ path: path.join(OUT, `app-${look}.png`), omitBackground: true });
}));
else await Promise.all(["light", "dark"].map(async (look) => {
  const c = await b.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, reducedMotion: "reduce", userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36" }), p = await c.newPage(); p.on("pageerror", (e) => { bad++; console.log(look, e.message); });
  await p.addInitScript(HALF); await p.goto(`${at}/index.html?look=${look}`); await p.evaluate(() => window.tazuna.ready);
  for (const way of ["talk", "side", "review", "automations", "models", "usage"]) { await p.evaluate((w) => window.tazuna.go(w), way); await sleep(way === "side" ? 6500 : 1200); await p.mouse.move(700, 899); await p.evaluate(() => document.activeElement?.blur()); await sleep(200); await p.screenshot({ path: path.join(OUT, `desk-${way}-${look}.png`) }); }
})); await b.close(); console.log(bad ? `${bad} wrong` : "all right"); process.exit(0);
