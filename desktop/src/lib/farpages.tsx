// What a conversation on another computer made, and what runs there, opened here: a page in the Browser tab, a shell in the
// Terminal tab. Nothing is copied or put online: the core on this computer listens on an address only this window knows
// (`far_page`), and brings each request to the other one over the sealed line the conversations use (src/phone/tunnel.rs).
// Here is how such a page is called (by its name there, not by its address here), and where one can be opened from.
import { createContext, useContext, type ReactNode } from "react";
import type { ViewBlock } from "./tazuna";
import { keysOf } from "./types";

/** The computer the conversation in front runs on, as the two tabs need it. */
export type Pc = { id: string; /** short, as beside the conversation */ name: string; full: string; windows: boolean; off: boolean;
  /** what may be done there: read (files alone), write (and what runs there) */ may: "off" | "read" | "write";
  /** a terminal there; "old": its tazuna has none to give yet */ term: Term; /** why asking for one came to nothing */ note?: string };
export type Term = "old" | "no" | "asks" | "yes";
/** An address here that is a page there: a folder's files (`root`), or a server (`server`: "localhost:5173"). */
export type FarPage = { pc: string; origin: string; root?: string; server?: string };

const pages = new Map<string, FarPage>();
export const farPageIs = (p: FarPage) => { pages.set(p.origin, p); };
const originOf = (url: string) => { try { return new URL(url).origin; } catch { return ""; } };
export const farPage = (url: string): FarPage | undefined => pages.get(originOf(url));

/** How a page of another computer's is written: `before` and `after` in grey, `name` in ink; `whole`: to type over, and to copy
 * (a file's whole path there, a server's address there). */
export type FarSaid = { page: FarPage; before: string; name: string; after: string; typed: string; whole: string };
export function farSaid(url: string): FarSaid | null {
  const page = farPage(url);
  if (!page) return null;
  const u = new URL(url), after = `${u.search}${u.hash}`;
  if (page.server) { const path = u.pathname === "/" ? "" : u.pathname; return { page, before: "", name: page.server, after: path + after, typed: page.server + path + after, whole: `http://${page.server}${u.pathname}${after}` }; }
  let path = u.pathname.slice(1); try { path = decodeURIComponent(path); } catch { /* as it is written */ }
  const cut = path.lastIndexOf("/") + 1, sep = page.root?.includes("\\") ? "\\" : "/";
  return { page, before: path.slice(0, cut), name: path.slice(cut) || path || "/", after, typed: path + after, whole: `${(page.root ?? "").replace(/[\\/]$/, "")}${sep}${path.replaceAll("/", sep)}` };
}

/** What opens as a page: a web page, a PDF, a drawing. (A picture has a place of its own in the answer.) */
export const PAGE = /\.(?:html?|xhtml|svg|pdf)$/i;
/** What was typed or clicked, if it is something of the other computer's: a port or an address of its own there, or a file. */
export function thereOf(typed: string): { server: string; path: string } | { file: string } | null {
  const t = typed.trim(), port = /^\d{2,5}$/.exec(t), m = /^(?:https?:\/\/)?(localhost|127\.0\.0\.1|\[::1\]|0\.0\.0\.0)(:\d+)?([/?#].*)?$/i.exec(t);
  if (port) return { server: `localhost:${t}`, path: "/" };
  if (m) return { server: `localhost${m[2] ?? ":80"}`, path: (m[3] ?? "/").replace(/^(?=[?#])/, "/") };
  if (/^[a-z][a-z0-9+.-]+:\/\//i.test(t)) return null;
  return PAGE.test(t.replace(/[?#].*$/, "")) ? { file: t } : null;
}

/** An address of this computer's own in a conversation on another one: a page there led to it, and meant its own "localhost". */
export const strays = (url: string) => { const what = farPage(url) ? null : thereOf(url); return what && "server" in what ? what : null; };

const last = (path: string) => path.split(/[\\/]/).pop() ?? path;
/** The pages this conversation wrote, the newest first, each once. */
export function pagesMade(blocks: ViewBlock[] | undefined): string[] {
  const out: string[] = [];
  for (const b of blocks ?? []) {
    if (b.kind !== "tool" || b.error || b.running || !/^(?:mcp__\w+?__)?(?:write|edit|multi_?edit)$/i.test(b.name)) continue;
    const path = b.input?.file_path ?? b.input?.path;
    if (typeof path !== "string" || !PAGE.test(path)) continue;
    const i = out.indexOf(path); if (i >= 0) out.splice(i, 1);
    out.unshift(path);
  }
  return out;
}

/** In a conversation on another computer: what opens a file of its as a page, and what opens a link (`outside`: in the user's
 * own browser). Null: the conversation is on this one. */
export const FarPagesCtx = createContext<{ name: string; made: string[]; open: (path: string) => void; link: (url: string, outside: boolean) => void } | null>(null);
/** Where a link of that computer's leads, said at the pointer: its "localhost" is not this computer's. */
export const linkSaid = (url: string, name: string) => `${url}\n${thereOf(url) ? `Opens in the Browser tab, live from ${name}` : "Opens in the Browser tab"}. ${keysOf("⌘") === "⌘" ? "⌘-click" : "Ctrl+click"}: in your own browser`;
/** The file a name in an answer means: a path as it stands, or the page of that name this conversation made. */
const meant = (path: string, made: string[]) => (!PAGE.test(path) ? null : made.find((p) => p === path || p.replaceAll("\\", "/").endsWith(`/${path.replaceAll("\\", "/").replace(/^\.\//, "")}`)) ?? (/[\\/]/.test(path) ? path : null));

/** A page named in an answer: its words open it (`code`: written as code). Where it is none that can be opened, as it was. */
export function PageName({ path, code, children, or }: { path: string; code?: boolean; children?: ReactNode; or: ReactNode }) {
  const far = useContext(FarPagesCtx), file = far && meant(path, far.made);
  if (!far || !file) return <>{or}</>;
  const go = () => far.open(file), title = `Open ${last(file)} from ${far.name}`;
  return code ? <code role="button" tabIndex={0} title={title} onClick={go} onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); go(); } }}
    className="cursor-pointer underline decoration-line-strong underline-offset-2 hover:text-accent-ink hover:decoration-accent">{path}</code>
    : <button type="button" className="file-link" title={title} onClick={go}>{children}</button>;
}
/** The button beside a page's file (its step, the turn's changed files). */
export function OpenPage({ path, className = "" }: { path?: string | null; className?: string }) {
  const far = useContext(FarPagesCtx);
  return far && path && PAGE.test(path) ? <button type="button" onClick={() => far.open(path)} title={`See it here, live from ${far.name}`} className={`flex-none rounded px-1.5 py-px text-[12px] text-accent-ink hover:bg-hover ${className}`}>Open</button> : null;
}

export function demo() {
  const is = (a: unknown, b: unknown) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`farpages: ${JSON.stringify(a)}, wanted ${JSON.stringify(b)}`); };
  farPageIs({ pc: "pc1", origin: "http://localhost:5001", root: "C:\\Users\\s\\shop" }); farPageIs({ pc: "pc1", origin: "http://localhost:5173", server: "localhost:5173" });
  const f = farSaid("http://localhost:5001/docs/my%20report.html?x=1")!, s = farSaid("http://localhost:5173/cart")!;
  is([f.before, f.name, f.after, f.typed, f.whole], ["docs/", "my report.html", "?x=1", "docs/my report.html?x=1", "C:\\Users\\s\\shop\\docs\\my report.html"]);
  is([s.before, s.name, s.after, s.typed, s.whole], ["", "localhost:5173", "/cart", "localhost:5173/cart", "http://localhost:5173/cart"]);
  is(farSaid("https://example.com/"), null);
  is(["5173", "localhost:3000/a?b=1", "http://127.0.0.1:8080", "docs/report.html", "report.pdf#page=2", "example.com", "https://x.org/a.html", "how to centre a div", "http://localhost:3000?a=1", "http://[::1]:4000/#x", "https://localhost.example.com/"].map(thereOf),
    [{ server: "localhost:5173", path: "/" }, { server: "localhost:3000", path: "/a?b=1" }, { server: "localhost:8080", path: "/" }, { file: "docs/report.html" }, { file: "report.pdf#page=2" }, null, null, null, { server: "localhost:3000", path: "/?a=1" }, { server: "localhost:4000", path: "/#x" }, null]);
  is(["http://localhost:5173/x", "http://localhost:4000/a", "https://example.com/a.html", ""].map(strays), [null, { server: "localhost:4000", path: "/a" }, null, null]);
  const w = (name: string, file_path: string, more = {}) => ({ kind: "tool", id: file_path, name, input: { file_path }, error: false, running: false, ...more }) as ViewBlock;
  is(pagesMade([w("Write", "C:\\a\\one.html"), w("Write", "C:\\a\\two.svg"), w("Edit", "C:\\a\\one.html"), w("Write", "C:\\a\\b.ts"), w("Write", "C:\\a\\no.html", { error: true }), w("Read", "C:\\a\\r.html")]), ["C:\\a\\one.html", "C:\\a\\two.svg"]);
  is(["one.html", "./one.html", "a/one.html", "ne.html", "x/new.html", "b.ts"].map((p) => meant(p, ["C:\\a\\one.html"])), ["C:\\a\\one.html", "C:\\a\\one.html", "C:\\a\\one.html", null, "x/new.html", null]);
}
