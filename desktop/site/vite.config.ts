// The website (`npm run site`): the public page is HTML and a few kilobytes of script, what is behind the sign-in is Preact.
import { createHash } from "node:crypto";
import { cpSync, existsSync, readFileSync, readdirSync, renameSync, statSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { defineConfig, type Plugin } from "vite";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url)), app = here("../dist-window");
/** What is built, each for an address of its own (docs/SYNC.md): `public`, the page for everybody (tazuna.fyi); `closed`, one line in its place while
 *  nobody is told of it; `app`, what is behind the sign-in (app.tazuna.fyi). While it is worked on, one server has them all. */
const part = process.env.PART ?? "public", out = here(part === "app" ? "../dist-app" : "../dist-site"), APP = "https://app.tazuna.fyi/";
/** While it is worked on, the weights shown are the last build's. */
const last = (html: string) => { let was: string[] = []; try { was = readFileSync(`${out}/index.html`, "utf8").match(/class="with(?:out)?">\d+/g)!.map((m) => m.split(">")[1]); } catch { /* never built */ } return html.replace("<!--with-->", was[0] ?? "?").replace("<!--without-->", was[1] ?? "?"); };
/** The mark, square by square in the order it is drawn, for the first and the last headline. */
const cells = [[5.5, 5], [6.5, 5], [7.5, 5], [8.5, 4], [9.5, 4], [10.5, 4], [5.5, 7], [6.5, 7], [7.5, 7], [4.5, 9], [5.5, 9], [6.5, 9], [7.5, 9], [9.5, 6], [9.5, 7], [9.5, 8], [9.5, 9], [9.5, 10], [9.5, 11], [8.5, 11], [7.5, 11], [6.5, 11]].map(([x, y], i) => `<rect x="${x}" y="${y}" width="1.02" height="1.02" style="--i:${i}"/>`).join("");
/** Who runs this copy of the website, for the Impressum: `owner.json` ({ "name", "address": [lines], "email" }), which stays out of the repo. What goes online needs it. */
const owner = () => {
  type Owner = { name: string; address: string[]; email: string }; const o = existsSync(here("owner.json")) ? (JSON.parse(readFileSync(here("owner.json"), "utf8")) as Owner) : null;
  if (!o && process.env.ONLINE) throw new Error("who runs this website? desktop/site/owner.json: { \"name\": \"…\", \"address\": [\"street and number\", \"code and city\", \"country\"], \"email\": \"…\" }");
  const text = (t: string) => t.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
  return o ? `${[o.name, ...o.address].map(text).join("<br>")}<br><br><a href="mailto:${text(o.email)}">${text(o.email)}</a>` : '<span class="open">Not filled in yet: name, address and email of whoever runs this website (desktop/site/owner.json).</span>';
};
const parts: Plugin = { name: "parts", transformIndexHtml: { order: "pre", handler: (html, c) => { const h = html.replace("<!--terminal-->", () => readFileSync(here("terminal.html"), "utf8").trimEnd()).replace(/<!--(cockpit|place)-->/g, (_, n) => readFileSync(here(`${n}.html`), "utf8").trimEnd()).replaceAll("<!--cells-->", cells).replace("<!--mug-->", () => readFileSync(here("scenes/mug.svg"), "utf8").trimEnd()).replace("<!--foxes-->", () => readFileSync(here("scenes/foxes.html"), "utf8").trimEnd()).replace("<!--owner-->", owner); return c.server ? last(h) : h.replaceAll('href="./you/index.html"', `href="${APP}"`); } } };
/** The desktop app's window (`npm run site:window` builds it) stands under /window/, here and in what is put online. */
const KIND: Record<string, string> = { html: "text/html", js: "text/javascript", css: "text/css", woff2: "font/woff2", svg: "image/svg+xml" };
const live: Plugin = { name: "live", configureServer: (s) => void s.middlewares.use("/window", (q, a, next) => { const f = `${app}${q.url!.split("?")[0]}`; if (f.includes("..") || !existsSync(f) || !statSync(f).isFile()) return next(); a.setHeader("content-type", KIND[f.split(".").at(-1)!] ?? "application/octet-stream"); a.end(readFileSync(f)); }) };
/** The page says what it weighs, measured from what was built: its HTML, style and script packed, its fonts and one look's pictures; on a large screen
 *  with the window and without the pictures that stand in for it, on a phone the other way round. */
const weight: Plugin = { name: "weight", apply: "build", closeBundle() {
  if (part === "app") return;
  if (part === "closed") return renameSync(`${out}/closed.html`, `${out}/index.html`);
  if (!existsSync(app)) throw new Error("the desktop window comes first: npm run site:window"); cpSync(app, `${out}/window`, { recursive: true });
  const page = readFileSync(`${out}/index.html`, "utf8"), used = [...page.matchAll(/(?:src|href)="(?:\.\/|\/)(assets\/[^"]+)"/g)].map((m) => m[1]);
  const css = used.filter((f) => f.endsWith(".css")).map((f) => readFileSync(`${out}/${f}`, "utf8")).join(""), fonts = [...css.matchAll(/url\((?:\.\/|\/assets\/)?([^)]+\.woff2)\)/g)].map((m) => `assets/${m[1].split("/").at(-1)}`);
  const js = readdirSync(`${out}/assets`).filter((f) => f.endsWith(".js") && !/^numbers-/.test(f));
  const size = (f: string) => (/\.(css|js|html)$/.test(f) ? gzipSync(readFileSync(`${out}/${f}`), { level: 9 }).length : statSync(`${out}/${f}`).size), sum = (all: string[]) => Math.round(all.reduce((n, f) => n + size(f), 0) / 1000);
  const every = [...new Set(["index.html", ...used, ...fonts, ...js.map((f) => `assets/${f}`)])].filter((f) => !/-light-|silk.*avif/.test(f)), large = every.filter((f) => !/(side|automations|models)-dark/.test(f));
  // (what the window asks for when it opens: its page, its script and style, and the fonts it writes in)
  const door = readFileSync(`${app}/index.html`, "utf8"), window = ["window/index.html", ...[...door.matchAll(/(?:src|href)="\.\/(assets\/[^"]+)"/g)].map((m) => `window/${m[1]}`), ...readdirSync(`${app}/assets`).filter((f) => /^(geist|source-serif-4-latin-wght-normal).*woff2$/i.test(f)).map((f) => `window/assets/${f}`)];
  writeFileSync(`${out}/index.html`, page.replace("<!--with-->", String(sum([...large, ...window]))).replace("<!--without-->", String(sum(every))));
  console.log(`the page: ${sum(large)} KB and the window's ${sum(window)}, on a phone ${sum(every)}`, Object.fromEntries([...every, ...window].map((f) => [f.split("/").at(-1), size(f)])));
} };

/** The ground comes first and each page's own style after it, as the pages say it: the build turns that around. */
const order: Plugin = { name: "order", apply: "build", transformIndexHtml: { order: "post", handler: (html) => { const base = /\n?[ \t]*<link rel="stylesheet"[^>]*\/base-[^>]*>/.exec(html)?.[0]; return base ? html.replace(base, "").replace(/\n?[ \t]*<link rel="stylesheet"/, (l) => base + l) : html; } } };
/** 404.html stands in for any address there is no page at, `/a/b/c` too: what it asks for is named from the top. */
const top: Plugin = { name: "top", apply: "build", transformIndexHtml: { order: "post", handler: (html, c) => (c.path === "/404.html" ? html.replace(/(href|src)="\.\/(index\.html(?="))?/g, '$1="/') : html) } };
/** What the browser may do on these pages, as `_headers` (Cloudflare reads it): our own files and nothing else, no script in the page but the one that
 *  sets the look (by its hash). Behind the sign-in it is stricter: nothing may be written into the page as HTML, and no other page may hold it. */
const rules: Plugin = { name: "rules", apply: "build", closeBundle() {
  const hashes = ["index.html", "numbers/index.html", "legal/index.html", "404.html"].filter((f) => existsSync(`${out}/${f}`)).flatMap((f) => [...readFileSync(`${out}/${f}`, "utf8").matchAll(/<script>([^]*?)<\/script>/g)].map((m) => `'sha256-${createHash("sha256").update(m[1]).digest("base64")}'`));
  const own = (more: string) => `default-src 'none'; script-src 'self' ${[...new Set(hashes)].join(" ")}; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; ${more}`;
  writeFileSync(`${out}/_headers`, `/*\n  Content-Security-Policy: ${own(part === "app" ? "frame-ancestors 'none'; require-trusted-types-for 'script'" : "frame-src 'self'; frame-ancestors 'self'")}\n  X-Content-Type-Options: nosniff\n${part === "public" ? "" : "  X-Robots-Tag: noindex\n"}  Referrer-Policy: no-referrer\n  Strict-Transport-Security: max-age=31536000\n  Permissions-Policy: camera=(), microphone=(), geolocation=(), payment=(), usb=()\n  Cross-Origin-Opener-Policy: same-origin\n`
    + `/assets/*\n  Cache-Control: public, max-age=31536000, immutable\n/window/assets/*\n  Cache-Control: public, max-age=31536000, immutable\n`
    // (which APIs there are, for programs, public/.well-known/api-catalog: RFC 9727 wants this type, and the link in answer to HEAD; the first page names it too)
    + (part === "public" ? `/\n  Link: </.well-known/api-catalog>; rel="api-catalog"\n/.well-known/api-catalog\n  Content-Type: application/linkset+json; profile="https://www.rfc-editor.org/info/rfc9727"\n  Link: </.well-known/api-catalog>; rel="api-catalog"\n` : ""));
} };

/** `sitemap.xml`, for whoever searches (public/robots.txt names it): the address each built page gives as its own (`canonical`), so a page that comes or
 *  goes is in it or out of it with the next build. A page that says `noindex` stays out; one that says neither stops the build. */
const map: Plugin = { name: "map", apply: "build", closeBundle() {
  if (part !== "public") return;
  const pages = readdirSync(out, { recursive: true, encoding: "utf8" }).filter((f) => f.endsWith(".html")).sort().flatMap((f) => {
    const html = readFileSync(`${out}/${f}`, "utf8"); if (/<meta name="robots" content="[^"]*noindex/.test(html)) return [];
    const at = /<link rel="canonical" href="(https:[^"]+)"/.exec(html)?.[1]; if (!at) throw new Error(`${f}: a page for searches says its address (<link rel="canonical" href="https://…">), any other says noindex`);
    return [at];
  });
  if (!pages.length) throw new Error("no page for sitemap.xml");
  writeFileSync(`${out}/sitemap.xml`, `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${[...new Set(pages)].map((at) => `  <url><loc>${at}</loc></url>\n`).join("")}</urlset>\n`);
} };

/** What another agent can learn here (public/.well-known/agent-skills/NAME/SKILL.md), listed in `index.json` with each file's hash, as the build finds
 *  them (github.com/cloudflare/agent-skills-discovery-rfc). An agent drops a file whose hash is wrong, so nobody writes one by hand. */
const skills: Plugin = { name: "skills", apply: "build", closeBundle() {
  if (part !== "public") return;
  const at = "/.well-known/agent-skills", all = readdirSync(`${out}${at}`).filter((dir) => existsSync(`${out}${at}/${dir}/SKILL.md`)).sort().map((dir) => {
    const file = readFileSync(`${out}${at}/${dir}/SKILL.md`), head = /^---\n([^]*?)\n---\n/.exec(file.toString())?.[1] ?? "", says = (k: string) => new RegExp(`^${k}: (.+)$`, "m").exec(head)?.[1] ?? "", description = says("description");
    if (says("name") !== dir || !/^[a-z0-9]+(-[a-z0-9]+)*$/.test(dir) || dir.length > 64 || !description || description.length > 1024) throw new Error(`${dir}/SKILL.md begins with its folder's name (small letters, digits, single hyphens) and a description of at most 1024 letters`);
    return { name: dir, type: "skill-md", description, url: `${at}/${dir}/SKILL.md`, digest: `sha256:${createHash("sha256").update(file).digest("hex")}` };
  });
  writeFileSync(`${out}${at}/index.json`, `${JSON.stringify({ $schema: "https://schemas.agentskills.io/discovery/0.2.0/schema.json", skills: all }, null, 2)}\n`);
} };

/** Whether everybody may make an account, as the server has it (`OPEN` in accounts/wrangler.jsonc): the door says so at once, and asks nobody. */
const open = process.env.OPEN === "yes" || !process.argv.includes("build") || /^\s*"OPEN": "yes"/m.test(readFileSync(here("../../accounts/wrangler.jsonc"), "utf8"));
export default defineConfig({
  define: { __OPEN__: open },
  root: here(part === "app" ? "you" : "."), base: "./",
  // (what a shared link shows and what crawlers read: only the page for everybody has it)
  publicDir: part === "public" ? "public" : false,
  plugins: [parts, live, order, top, weight, rules, map, skills],
  resolve: { alias: [{ find: /^react-dom\/client$/, replacement: "preact/compat/client" }, { find: /^react(-dom)?$/, replacement: "preact/compat" }, { find: /^react\/jsx-(dev-)?runtime$/, replacement: "preact/jsx-runtime" }] },
  esbuild: { jsx: "automatic", jsxImportSource: "preact" },
  // (the accounts: `npm run dev` in accounts/)
  server: { port: 1422, strictPort: true, fs: { allow: ["../.."] }, proxy: { "/api": { target: "http://localhost:8788", ws: true }, "/.well-known": "http://localhost:8788" } },
  build: { target: "es2022", outDir: out, emptyOutDir: true, assetsInlineLimit: 0, modulePreload: { polyfill: false }, rollupOptions: { input: part === "app" ? { you: here("you/index.html") } : part === "closed" ? { closed: here("closed.html") } : { index: here("index.html"), numbers: here("numbers/index.html"), legal: here("legal/index.html"), gone: here("404.html") } } },
});
