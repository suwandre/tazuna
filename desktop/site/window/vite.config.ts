// The desktop app's window for the website's page (`npm run site:window`): the app's own code, with core.ts in place of the program.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
export default defineConfig({
  root: here("."), base: "./", plugins: [react(), tailwindcss()], clearScreen: false,
  define: { VERSION: JSON.stringify(JSON.parse(readFileSync(here("../../package.json"), "utf8")).version) },
  // (no conversation here has a diagram: a megabyte of files that nothing would ask for)
  resolve: { alias: [{ find: /^\.\.\/lib\/mermaid$/, replacement: here("./none.ts") }, { find: /^\.\/styles\.css$/, replacement: here("./window.css") }] },
  build: { target: "es2022", outDir: here("../../dist-window"), emptyOutDir: true, modulePreload: { polyfill: false }, chunkSizeWarningLimit: 1200 },
});
