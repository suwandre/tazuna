// The phone's page (`npm run phone`): the window's own reading of a conversation on Preact, without anything of the window.
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
/** The shared files' way into the window's core (lib/tazuna.ts) leads nowhere on a phone. */
const noCore: Plugin = { name: "no-core", enforce: "pre", resolveId: (id, from) => (from && /\/src\/(lib|components)\//.test(from) && /^\.\.?\/(lib\/)?tazuna$/.test(id) ? here("./core.ts") : null) };

export default defineConfig({
  root: here("."),
  plugins: [noCore],
  resolve: { alias: [{ find: /^react-dom\/client$/, replacement: "preact/compat/client" }, { find: /^react(-dom)?$/, replacement: "preact/compat" }, { find: /^react\/jsx-(dev-)?runtime$/, replacement: "preact/jsx-runtime" }] },
  esbuild: { jsx: "automatic", jsxImportSource: "preact" },
  server: { port: 1421, strictPort: true, fs: { allow: ["../.."] } },
  build: { target: "es2022", outDir: here("../dist-phone"), emptyOutDir: true, assetsInlineLimit: 0, modulePreload: { polyfill: false } },
});
