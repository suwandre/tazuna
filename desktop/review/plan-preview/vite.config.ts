// the clickable preview of the plan and the helpers (2026-12-29): `npx vite -c review/plan-preview/vite.config.ts`, then
// http://localhost:1504/preview. The real window on made-up data: review/mock.js, then scene.js, before the app
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const at = (f: string) => resolve(import.meta.dirname, f);
const preview: Plugin = {
  name: "plan-preview",
  configureServer(s) {
    s.middlewares.use((req, res, next) => {
      const path = (req.url ?? "").split("?")[0];
      const file = path === "/preview" ? "shell.html" : path === "/preview/mock.js" ? "../mock.js" : path === "/preview/scene.js" ? "scene.js" : path === "/preview/terminal" ? "terminal.html" : null;
      if (!file) return next();
      res.setHeader("content-type", file.endsWith(".js") ? "text/javascript" : "text/html; charset=utf-8");
      res.end(readFileSync(at(file)));
    });
  },
  transformIndexHtml: () => [{ tag: "script", attrs: { src: "/preview/mock.js" }, injectTo: "head-prepend" as const }, { tag: "script", attrs: { src: "/preview/scene.js" }, injectTo: "head" as const }],
};
export default defineConfig({ root: at("../.."), plugins: [preview, react(), tailwindcss()], clearScreen: false, cacheDir: "/tmp/tz-plan-preview-vite",
  server: { port: 1504, strictPort: true, fs: { strict: false } } });
