// The quiet window's preview: node review/quiet-preview/serve.mjs PORT BUILT [BEFORE] (`vite build --outDir`; BEFORE: the build to compare with, `?b=1`). Made-up chats only.
import http from "node:http"; import fs from "node:fs"; import path from "node:path";
const [, , port, built, before] = process.argv, D = import.meta.dirname, T = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const mac = (x) => x.replace("Mozilla/5.0 (X11; Linux x86_64) Chrome/140", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605"), own = { "/mock.js": "../mock.js", "/scene.js": "scene.js", "/many.js": "many.js" };
// (the app's own content policy: what it forbids must not show here either; the scripts of the preview itself are let through)
const csp = JSON.parse(fs.readFileSync(`${D}/../../src-tauri/tauri.conf.json`, "utf8")).app.security.csp.replace("script-src 'self'", "script-src 'self' 'unsafe-inline'");
http.createServer((q, a) => {
  const at = new URL(q.url, "http://x"), u = path.posix.normalize(decodeURIComponent(at.pathname)), send = (type, body) => { a.setHeader("content-type", type); a.setHeader("cache-control", "no-store"); a.end(body); };
  if (u === "/") return send(T[".html"], fs.readFileSync(`${D}/shell.html`));
  if (u === "/window.html") { const v = at.searchParams.get("v"), k = { today: "sheet", quiet: "plain", own: "own" }[v] ?? "dots", bar = at.searchParams.get("bar") === "full" ? "full" : "slim", sides = at.searchParams.get("sides") === "open", side = sides || at.searchParams.get("side") === "1" ? "1" : "0", look = at.searchParams.get("look") === "light" ? "light" : "dark";
    a.setHeader("content-security-policy", csp); return send(T[".html"], fs.readFileSync(`${before && at.searchParams.get("b") === "1" ? before : built}/index.html`, "utf8").replace("<head>", `<head><script>localStorage.setItem("tazuna.setup","1");localStorage.setItem("tazuna.theme","${look}");localStorage.setItem("tazuna.ground","${k}");localStorage.setItem("tazuna.sidebar-open","1");localStorage.setItem("tazuna.sidebar","${bar}");for(const k of["panel-open","terminal-wide","terminal-at"])localStorage.removeItem("tazuna."+k);window.__SIDE__=${side === "1" || k === "sheet"};window.__PANEL__=${sides}</script><script src="/mock.js"></script><script src="/scene.js"></script><script src="/many.js"></script>`)); }
  if (own[u]) return send(T[".js"], mac(fs.readFileSync(`${D}/${own[u]}`, "utf8")));
  const f = [built, before].filter(Boolean).map((d) => [path.resolve(d), path.join(path.resolve(d), u)]).find(([d, f]) => f.startsWith(`${d}/`) && fs.existsSync(f) && fs.statSync(f).isFile())?.[1]; if (!f) { a.writeHead(404); return a.end(); }
  a.setHeader("content-type", T[path.extname(f)] ?? "application/octet-stream"); a.setHeader("cache-control", "no-store"); fs.createReadStream(f).pipe(a);
}).listen(+port, "127.0.0.1");
