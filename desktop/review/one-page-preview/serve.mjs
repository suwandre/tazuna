// The preview's page: node review/one-page-preview/serve.mjs PORT BUILT (BUILT: `vite build --outDir`)
import http from "node:http"; import fs from "node:fs"; import path from "node:path";
const [, , port, built] = process.argv, D = import.meta.dirname, T = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".json": "application/json" };
const mac = (x) => x.replace("Mozilla/5.0 (X11; Linux x86_64) Chrome/140", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605"), own = { "/mock.js": "../mock.js", "/models.js": "../jobs-preview/models.js", "/sees.js": "sees.js", "/scene.js": "scene.js" };
http.createServer((q, a) => {
  const u = path.posix.normalize(decodeURIComponent(q.url.split("?")[0])), send = (type, body) => { a.setHeader("content-type", type); a.setHeader("cache-control", "no-store"); a.end(body); };
  if (u === "/") return send(T[".html"], fs.readFileSync(`${D}/shell.html`));
  if (u === "/window.html") return send(T[".html"], fs.readFileSync(`${built}/index.html`, "utf8").replace("<head>", `<head><script>localStorage.setItem("tazuna.setup","1")</script>${["mock", "models", "sees", "scene"].map((n) => `<script src="/${n}.js"></script>`).join("")}`));
  if (own[u]) return send(T[".js"], mac(fs.readFileSync(`${D}/${own[u]}`, "utf8")));
  const root = u.startsWith("/media/") ? `${D}/media` : built, f = path.join(root, u.replace(/^\/media\//, "/"));
  if (!f.startsWith(path.resolve(root)) || !fs.existsSync(f) || !fs.statSync(f).isFile()) { a.writeHead(404); return a.end(); }
  a.setHeader("content-type", T[path.extname(f)] ?? "application/octet-stream"); a.setHeader("cache-control", "no-store"); fs.createReadStream(f).pipe(a);
}).listen(+port, "127.0.0.1");
