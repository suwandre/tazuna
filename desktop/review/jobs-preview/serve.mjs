// The preview's page: node review/jobs-preview/serve.mjs PORT BUILT MEDIA (BUILT: `vite build --outDir`, MEDIA: its sample files)
import http from "node:http"; import fs from "node:fs"; import path from "node:path";
const [, , port, built, media] = process.argv, D = import.meta.dirname, T = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".jpg": "image/jpeg", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".wav": "audio/wav", ".mp4": "video/mp4", ".json": "application/json" };
const mac = (x) => x.replace("Mozilla/5.0 (X11; Linux x86_64) Chrome/140", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605");
http.createServer((q, a) => {
  const u = path.posix.normalize(decodeURIComponent(q.url.split("?")[0])), send = (type, body) => { a.setHeader("content-type", type); a.setHeader("cache-control", "no-store"); a.end(body); };
  if (u === "/") return send(T[".html"], fs.readFileSync(`${D}/shell.html`));
  if (u === "/window.html") return send(T[".html"], fs.readFileSync(`${built}/index.html`, "utf8").replace("<head>", `<head><script>localStorage.setItem("tazuna.setup","1");window.__CALL__=${fs.readFileSync(`${media}/call.json`, "utf8")}</script><script src="/mock.js"></script><script>localStorage.setItem("tazuna.projects",'["/Users/x/foldfox"]')</script><script src="/models.js"></script><script src="/scene.js"></script>`));
  if (u === "/mock.js") return send(T[".js"], mac(fs.readFileSync(`${D}/../mock.js`, "utf8"))); if (u === "/models.js") return send(T[".js"], fs.readFileSync(`${D}/models.js`)); if (u === "/scene.js") return send(T[".js"], fs.readFileSync(`${D}/scene.js`));
  const root = u.startsWith("/media/") ? media : built, f = path.join(root, u.replace(/^\/media\//, "/"));
  if (!f.startsWith(path.resolve(root)) || !fs.existsSync(f) || !fs.statSync(f).isFile()) { a.writeHead(404); return a.end(); }
  const all = fs.statSync(f).size, r = /^bytes=(\d+)-(\d*)$/.exec(q.headers.range ?? ""); a.setHeader("content-type", T[path.extname(f)] ?? "application/octet-stream"); a.setHeader("cache-control", "no-store"); a.setHeader("accept-ranges", "bytes");
  if (r) { const from = +r[1], to = r[2] ? Math.min(+r[2], all - 1) : all - 1; if (from > to) { a.writeHead(416); return a.end(); } a.writeHead(206, { "content-range": `bytes ${from}-${to}/${all}`, "content-length": to - from + 1 }); return fs.createReadStream(f, { start: from, end: to }).pipe(a); }
  a.setHeader("content-length", all); fs.createReadStream(f).pipe(a);
}).listen(+port, "127.0.0.1");
