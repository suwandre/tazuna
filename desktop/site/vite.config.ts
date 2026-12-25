// The website (`npm run site`): the public page is HTML and a few kilobytes of script, what is behind the sign-in is Preact.
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { defineConfig, type Plugin } from "vite";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url)), out = here("../dist-site");
/** While it is worked on, the weight shown is the last build's. */
const last = () => { try { return readFileSync(`${out}/index.html`, "utf8").match(/This page is (\d+) KB/)?.[1] ?? "?"; } catch { return "?"; } };
/** The mark, square by square in the order it is drawn, for the headline. */
const cells = [[5.5, 5], [6.5, 5], [7.5, 5], [8.5, 4], [9.5, 4], [10.5, 4], [5.5, 7], [6.5, 7], [7.5, 7], [4.5, 9], [5.5, 9], [6.5, 9], [7.5, 9], [9.5, 6], [9.5, 7], [9.5, 8], [9.5, 9], [9.5, 10], [9.5, 11], [8.5, 11], [7.5, 11], [6.5, 11]].map(([x, y], i) => `<rect x="${x}" y="${y}" width="1.02" height="1.02" style="--i:${i}"/>`).join("");
const parts: Plugin = { name: "parts", transformIndexHtml: { order: "pre", handler: (html, c) => { const h = html.replace("<!--terminal-->", () => readFileSync(here("terminal.html"), "utf8").trimEnd()).replace(/<!--(cockpit|place)-->/g, (_, n) => readFileSync(here(`${n}.html`), "utf8").trimEnd()).replace("<!--cells-->", cells); return c.server ? h.replace("<!--weight-->", last) : h; } } };
/** The page says what it weighs, measured from what was built: its HTML, style and script packed, its fonts and one look's pictures. */
const weight: Plugin = { name: "weight", apply: "build", closeBundle() {
  const page = readFileSync(`${out}/index.html`, "utf8"), used = [...page.matchAll(/(?:src|href)="(?:\.\/|\/)(assets\/[^"]+)"/g)].map((m) => m[1]);
  const css = used.filter((f) => f.endsWith(".css")).map((f) => readFileSync(`${out}/${f}`, "utf8")).join(""), fonts = [...css.matchAll(/url\((?:\.\/|\/assets\/)?([^)]+\.woff2)\)/g)].map((m) => `assets/${m[1].split("/").at(-1)}`);
  const js = readdirSync(`${out}/assets`).filter((f) => f.endsWith(".js") && !/^you/.test(f));
  const size = (f: string) => (/\.(css|js|html)$/.test(f) ? gzipSync(readFileSync(`${out}/${f}`), { level: 9 }).length : statSync(`${out}/${f}`).size);
  const all = [...new Set(["index.html", ...used, ...fonts, ...js.map((f) => `assets/${f}`)])].filter((f) => !/-light-|silk.*avif/.test(f) && !/\/you/.test(f));
  const kb = Math.round(all.reduce((n, f) => n + size(f), 0) / 1000);
  writeFileSync(`${out}/index.html`, page.replaceAll("<!--weight-->", String(kb)));
  console.log(`the page: ${kb} KB`, Object.fromEntries(all.map((f) => [f.split("/").at(-1), size(f)])));
} };

export default defineConfig({
  root: here("."), base: "./",
  plugins: [parts, weight],
  resolve: { alias: [{ find: /^react-dom\/client$/, replacement: "preact/compat/client" }, { find: /^react(-dom)?$/, replacement: "preact/compat" }, { find: /^react\/jsx-(dev-)?runtime$/, replacement: "preact/jsx-runtime" }] },
  esbuild: { jsx: "automatic", jsxImportSource: "preact" },
  server: { port: 1422, strictPort: true, fs: { allow: ["../.."] } },
  build: { target: "es2022", outDir: out, emptyOutDir: true, assetsInlineLimit: 0, modulePreload: { polyfill: false }, rollupOptions: { input: { index: here("index.html"), you: here("you/index.html") } } },
});
