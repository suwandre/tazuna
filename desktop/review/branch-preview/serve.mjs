// The preview's page: node review/branch-preview/serve.mjs PORT BUILT REPO (BUILT: `vite build --outDir`; REPO: the repository
// whose branches it shows, only ever read: a switch happens in the page alone)
import http from "node:http"; import fs from "node:fs"; import os from "node:os"; import path from "node:path"; import { execFile } from "node:child_process"; import { promisify } from "node:util";
const [, , port, built, repo] = process.argv, D = import.meta.dirname, T = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".json": "application/json" };
const mac = (x) => x.replace("Mozilla/5.0 (X11; Linux x86_64) Chrome/140", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605"), own = { "/mock.js": "../mock.js", "/scene.js": "scene.js" };
const run = promisify(execFile), git = async (...a) => (await run("git", ["--no-optional-locks", "-C", repo, ...a], { maxBuffer: 64e6 })).stdout, lines = (s) => s.split("\n").filter(Boolean);
const said = (p) => (p ? p.replace(os.homedir(), "/Users/x") : null);
async function branches() {
  const [refs, on, head, dirty] = await Promise.all([git("for-each-ref", "--sort=-committerdate", "--format=%(refname)%09%(committerdate:unix)%09%(worktreepath)", "refs/heads", "refs/remotes"), git("branch", "--show-current"),
    git("symbolic-ref", "refs/remotes/origin/HEAD").catch(() => ""), git("diff", "--name-only", "HEAD")]), list = [], here = new Set();
  for (const l of lines(refs)) { const [ref, at, tree] = l.split("\t"); if (ref.startsWith("refs/heads/")) { const name = ref.slice(11); here.add(name); list.push({ name, at: +at, folder: name === on.trim() ? null : said(tree) }); } }
  for (const l of lines(refs)) { const [ref, at] = l.split("\t"), m = /^refs\/remotes\/[^/]+\/(.+)$/.exec(ref); if (m && m[1] !== "HEAD" && !here.has(m[1])) { here.add(m[1]); list.push({ name: m[1], at: +at, far: true }); } }
  return { dir: said(repo), on: on.trim() || null, main: head.trim().replace(/^refs\/remotes\/[^/]+\//, "") || null, changed: lines(dirty).length, list };
}
/** The files changed here that another branch has otherwise: what git would refuse a switch for. */
async function clash(to) {
  const b = (await branches()).list.find((x) => x.name === to); if (!b) return [];
  const [dirty, other] = await Promise.all([git("diff", "--name-only", "HEAD"), git("diff", "--name-only", "HEAD", b.far ? `refs/remotes/origin/${to}` : `refs/heads/${to}`)]), o = new Set(lines(other));
  return lines(dirty).filter((f) => o.has(f));
}
http.createServer(async (q, a) => {
  const at = new URL(q.url, "http://x"), u = path.posix.normalize(decodeURIComponent(at.pathname)), send = (type, body) => { a.setHeader("content-type", type); a.setHeader("cache-control", "no-store"); a.end(body); };
  try {
    if (u === "/") return send(T[".html"], fs.readFileSync(`${D}/shell.html`));
    if (u === "/window.html") return send(T[".html"], fs.readFileSync(`${built}/index.html`, "utf8").replace("<head>", `<head><script>localStorage.setItem("tazuna.setup","1");window.__REPO__=${JSON.stringify(await branches()).replace(/</g, "\\u003c")}</script>${["mock", "scene"].map((n) => `<script src="/${n}.js"></script>`).join("")}`));
    if (u === "/clash") return send(T[".json"], JSON.stringify(await clash(at.searchParams.get("to") ?? "")));
    if (own[u]) return send(T[".js"], mac(fs.readFileSync(`${D}/${own[u]}`, "utf8")));
  } catch (e) { a.writeHead(500); return a.end(String(e)); }
  const f = path.join(built, u);
  if (!f.startsWith(path.resolve(built)) || !fs.existsSync(f) || !fs.statSync(f).isFile()) { a.writeHead(404); return a.end(); }
  a.setHeader("content-type", T[path.extname(f)] ?? "application/octet-stream"); a.setHeader("cache-control", "no-store"); fs.createReadStream(f).pipe(a);
}).listen(+port, "127.0.0.1");
