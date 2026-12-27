// The clickable preview: OUT=DIR vite build -c site/browser/vite.config.ts, then serve.mjs puts the page around it.
import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
export default defineConfig({
  root: here("."), base: "./", plugins: [react(), tailwindcss()], publicDir: false, clearScreen: false, define: { VERSION: JSON.stringify("0.19.0") },
  resolve: { alias: [{ find: /^\.\.\/lib\/mermaid$/, replacement: here("../window/none.ts") }, { find: /^\.\/styles\.css$/, replacement: here("./window.css") }] },
  build: { target: "es2022", outDir: process.env.OUT!, emptyOutDir: true, modulePreload: { polyfill: false }, chunkSizeWarningLimit: 1400 },
});
