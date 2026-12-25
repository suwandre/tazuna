// The window's pictures, for screens too small for the live one and for a page without script: the built window (`npm run site:window`) opened at each
// of its six ways, in both looks. It writes desk-NAME-LOOK.png (cut.py makes the page's files of them).
//   PW=playwright node desktop/site/window.mjs OUT
import fs from "node:fs"; import http from "node:http"; import path from "node:path"; import { createRequire } from "node:module"; import { fileURLToPath } from "node:url";
const pw = createRequire(import.meta.url)(process.env.PW ?? "playwright"), OUT = path.resolve(process.argv[2] ?? "out/site"), WIN = fileURLToPath(new URL("../dist-window", import.meta.url)), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const at = await new Promise((r) => { const h = http.createServer((q, a) => { const f = path.join(WIN, q.url.split("?")[0]); if (!fs.existsSync(f)) { a.writeHead(404); return a.end(); } a.setHeader("content-type", types[path.extname(f)] ?? "application/octet-stream"); a.end(fs.readFileSync(f)); }).listen(0, "127.0.0.1", () => r(`http://127.0.0.1:${h.address().port}`)); });
fs.mkdirSync(OUT, { recursive: true }); const b = await pw.chromium.launch(); let bad = 0;
await Promise.all(["light", "dark"].map(async (look) => {
  const c = await b.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, reducedMotion: "reduce", userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36" }), p = await c.newPage(); p.on("pageerror", (e) => { bad++; console.log(look, e.message); });
  await p.goto(`${at}/index.html?look=${look}`); await p.evaluate(() => window.tazuna.ready);
  for (const way of ["talk", "side", "review", "automations", "models", "usage"]) { await p.evaluate((w) => window.tazuna.go(w), way); await sleep(way === "side" ? 6500 : 1200); await p.mouse.move(700, 899); await p.evaluate(() => document.activeElement?.blur()); await sleep(200); await p.screenshot({ path: path.join(OUT, `desk-${way}-${look}.png`) }); }
})); await b.close(); console.log(bad ? `${bad} wrong` : "all right"); process.exit(0);
