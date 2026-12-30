// the clickable preview of the own loop's cache hints (2026-12-30): `npx vite -c review/cache-preview/vite.config.ts`, then
// http://localhost:1505/preview. The real window on made-up data: review/mock.js, then scene.js, before the app
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const at = (f: string) => resolve(import.meta.dirname, f);
const files: Record<string, string> = { "/preview": "shell.html", "/preview/mock.js": "../mock.js", "/preview/scene.js": "scene.js", "/preview/terminal": "terminal.html" };
const preview: Plugin = {
  name: "cache-preview",
  configureServer(s) {
    s.middlewares.use((req, res, next) => {
      const file = files[(req.url ?? "").split("?")[0]];
      if (!file) return next();
      res.setHeader("content-type", file.endsWith(".js") ? "text/javascript" : "text/html; charset=utf-8");
      res.end(readFileSync(at(file)));
    });
  },
  transformIndexHtml: () => [{ tag: "script", attrs: { src: "/preview/mock.js" }, injectTo: "head-prepend" as const }, { tag: "script", attrs: { src: "/preview/scene.js" }, injectTo: "head" as const }],
};
export default defineConfig({ root: at("../.."), plugins: [preview, react(), tailwindcss()], clearScreen: false, cacheDir: "/tmp/tz-cache-preview-vite",
  server: { port: 1505, strictPort: true, fs: { strict: false } } });
