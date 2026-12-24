// The phone's page (`npm run phone`): the window's own reading of a conversation on Preact, without anything of the window.
import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { defineConfig, type Plugin } from "vite";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
/** What the shared files take from the window a phone has its own of: the way into the core (which leads nowhere here), the
 * pictures of an answer and their viewer, the switch between two looks. */
const OWN: Record<string, string> = { tazuna: "./core.ts", Pictures: "./pictures.tsx", Controls: "./controls.tsx" };
const own: Plugin = { name: "own", enforce: "pre", resolveId: (id, from) => {
  const to = from && /\/src\/(lib|components)\//.test(from) ? OWN[/^\.\.?\/(?:(?:lib|components)\/)?(\w+)$/.exec(id)?.[1] ?? ""] : null;
  return to ? here(to) : null;
} };

/** The service worker, after the page: it keeps the files the page itself needs, under a name that changes when one of them does.
 * What only a diagram takes (a megabyte of Mermaid, in pieces) comes and is kept with the first one that is shown. */
const worker: Plugin = { name: "service-worker", apply: "build", async closeBundle() {
  const out = here("../dist-phone"), page = readFileSync(`${out}/index.html`, "utf8"), files = readdirSync(out, { recursive: true, withFileTypes: true }).filter((f) => f.isFile() && !/^(sw\.js|_headers|(icon-180|icon-512|mask-512)\.png)$|\.(map|webmanifest)$/.test(f.name)).map((f) => `${f.parentPath}/${f.name}`.slice(out.length)).filter((f) => !f.endsWith(".js") || page.includes(f)).sort();
  const hash = createHash("sha256");
  for (const f of files) hash.update(f).update(readFileSync(out + f));
  await build({ entryPoints: [here("./sw.ts")], outfile: `${out}/sw.js`, bundle: true, minify: true, target: "es2022", define: { FILES: JSON.stringify(files.map((f) => (f === "/index.html" ? "/" : f))), BUILD: JSON.stringify(hash.digest("hex").slice(0, 12)) } });
} };

export default defineConfig({
  root: here("."),
  plugins: [own, worker],
  resolve: { alias: [{ find: /^react-dom\/client$/, replacement: "preact/compat/client" }, { find: /^react(-dom)?$/, replacement: "preact/compat" }, { find: /^react\/jsx-(dev-)?runtime$/, replacement: "preact/jsx-runtime" }] },
  esbuild: { jsx: "automatic", jsxImportSource: "preact" },
  server: { port: 1421, strictPort: true, fs: { allow: ["../.."] } },
  build: { target: "es2022", outDir: here("../dist-phone"), emptyOutDir: true, assetsInlineLimit: 0, modulePreload: { polyfill: false } },
});
