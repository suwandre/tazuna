// The terminal: along the foot of the conversation, as wide as it is (review 55: at the work panel's 300 px every line of a
// test run or of `ls -la` broke), or in the work panel as its Terminal tab (design review 14, S2-a of mockups/v14.html),
// whichever you choose. Loaded only when it first opens (xterm.js in a chunk of its own). Sessions per folder (lib/terms.ts) as tabs with + and ×, each a real PTY running the user's login
// shell (src-tauri/src/pty.rs). A session starts only when asked for (the Terminal tab or "Open terminal here" pressed, +),
// and only then does the keyboard go to it. Stop interrupts what runs in front of the shell; what takes no notice can then be
// killed (Force stop). A shell that was killed, or was over as it started, stays with its output and says so. Drawn in the
// app's tokens: on paper in light, a step under the sheet in dark, the app's mono.
import "@xterm/xterm/css/xterm.css";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal as XTerm, type ITheme } from "@xterm/xterm";
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { FoldHorizontal, UnfoldHorizontal, ChevronDown, ChevronUp, ClipboardPaste, Copy, LoaderCircle, Monitor, PanelBottom, PanelRight, Plus, Search, SquareTerminal, SquareX, X } from "lucide-react";
import { useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { bare } from "../lib/computers";
import { FarPagesCtx, type Pc } from "../lib/farpages";
import { core } from "../lib/tazuna";
import { endSaid, keyOf, label, takeAsk, terms, useAsk, useElsewhere, useTerms } from "../lib/terms";
import { toast } from "../lib/toast";
import { keysOf } from "../lib/types";
import { accentButton, PopMenu, menuItem, quietButton, rovingKeys } from "./Controls";
import { THIS } from "./Computers";

type Live = { term: XTerm; fit: FitAddon; host: HTMLDivElement; opened: boolean; /** something was typed or pasted into it */ typed: boolean };
/** Each session's terminal, kept while its tab is not on screen (its scrollback stays); dropped with its session. */
const live = new Map<number, Live>();
/** The keyboard was in a terminal that has just gone (`exit`): it goes to the one shown in its place, not to the page. */
let handOn = false;
terms.subscribe(() => {
  const ids = terms.ids();
  for (const [id, l] of live) if (!ids.has(id)) { handOn ||= l.host.contains(document.activeElement); l.term.dispose(); live.delete(id); }
});

const mac = navigator.userAgent.includes("Mac"), windows = navigator.userAgent.includes("Windows");
// (the window's own ground, where it has one: lib/chrome.ts GROUND)
const css = (name: string) => getComputedStyle(document.querySelector("[data-quiet]") ?? document.documentElement).getPropertyValue(name).trim();
/** The ANSI colours from the app's palette, each 4.5:1 or more on the terminal's ground in both themes (the lowest: faint,
 * 5.8:1 on paper), but black in dark: a step over the ground, as dark terminals draw it (mostly a background there). White
 * is a text level, so it does not vanish on paper. A program's own colours (256, 24 bits, words on a coloured ground) are
 * taken to 4.5:1 as they are drawn (`minimumContrastRatio`): pale yellow on paper was 1.1:1. */
function theme(): ITheme {
  const dark = document.documentElement.classList.contains("dark");
  const ink = css("--ink"), faint = css("--faint"), accent = css("--accent");
  return {
    background: css("--term"), foreground: ink, cursor: ink, cursorAccent: css("--term"),
    // selected text is the accent at 30% (DESIGN.md, Motion), as elsewhere in the window
    selectionBackground: /^#[0-9a-f]{6}$/i.test(accent) ? `${accent}4d` : undefined,
    black: dark ? css("--line-strong") : ink, brightBlack: faint,
    red: css("--bad"), brightRed: css("--bad"), green: css("--ok"), brightGreen: css("--ok"), yellow: css("--warn"), brightYellow: css("--warn"),
    blue: css("--live"), brightBlue: css("--live-ink"), magenta: css("--code-number"), brightMagenta: css("--code-number"),
    cyan: css("--term-cyan"), brightCyan: css("--term-cyan"),
    white: dark ? css("--ink-2") : css("--muted"), brightWhite: dark ? ink : css("--ink-2"),
  };
}
// light and dark, the accent or the background change: every terminal follows
const follow = () => { const t = theme(); for (const l of live.values()) l.term.options.theme = t; };
new MutationObserver(follow).observe(document.documentElement, { attributes: true, attributeFilter: ["class", "data-accent"] });
addEventListener("tz-looks", () => { setTimeout(follow); });

// the shells' news: what runs in front of each (Unix), and one that ended by itself (exit, ctrl-d, a kill)
type End = { id: number; code: number; signal: string | null; why?: string };
/** Ends told before their session was here (a shell over at once, before `pty_open` had answered). */
const early = new Map<number, End>();
function ended(e: End) {
  const l = live.get(e.id), why = l && endSaid(e, l.typed);
  if (!l && starting.size) early.set(e.id, e);
  if (!why) { terms.remove(e.id); return; }
  l.term.options.disableStdin = true;
  l.term.write("\x1b[?25l");
  terms.end(e.id, why);
}
listen<{ id: number; name: string }>("pty-busy", (e) => terms.running(e.payload.id, e.payload.name)).catch(() => {});
listen<End>("pty-exit", (e) => ended(e.payload)).catch(() => {});

type Buf = XTerm["buffer"]["active"];
/** The line that starts at row `top`, whole: the rows the terminal broke it into at its width, joined, and how many. */
function lineFrom(buf: Buf, top: number, most = Infinity): { text: string; rows: number } {
  let text = "", rows = 0;
  for (;;) {
    const l = buf.getLine(top + rows);
    if (!l) break;
    const more = rows + 1 < most && !!buf.getLine(top + rows + 1)?.isWrapped;
    text += l.translateToString(!more); rows++;
    if (!more) break;
  }
  return { text, rows };
}
/** The cell each of that line's characters is in, counted from its first: the character's place, but where a wide or a
 * joined one comes before it. */
function cells(buf: Buf, top: number, rows: number, cols: number, text: string): (i: number) => { at: number; width: number } {
  if (!/[^\x20-\x7e]/.test(text)) return (i) => ({ at: i, width: 1 });
  const at: number[] = [], width: number[] = [];
  for (let y = 0; y < rows; y++) {
    const line = buf.getLine(top + y);
    for (let x = 0; line && x < cols; x++) {
      const c = line.getCell(x), w = c?.getWidth();
      if (!w) continue;
      for (let n = (c!.getChars() || " ").length; n > 0; n--) { at.push(y * cols + x); width.push(w); }
    }
  }
  return (i) => ({ at: at[i] ?? i, width: width[i] ?? 1 });
}

/** Plain `http(s)://…` URL regex for clickable terminal links (e.g. `http://localhost:1420`; review 25, S2). */
const PLAIN_URL = /https?:\/\/[^\s<>'"()[\]{}]+/g;
/** Rows of one line looked at for a link under the pointer, each way. */
const LINK_ROWS = 24;

/** Where a link in a terminal leads: the user's own browser, or, in another computer's terminal, what TerminalPane says. */
let far: ((url: string, outside: boolean) => void) | null = null;
const followLink = (e: MouseEvent, url: string) => { if (far) far(url, e.metaKey || e.ctrlKey); else core.openLink(url).catch(() => {}); };

/** Registers a zero-dependency clickable plain-URL provider on `term` (opens via `followLink`). A link longer than the
 * panel is wide is one link over its rows: the first row's part of it opened another page. */
function wireWebLinks(term: XTerm) {
  term.registerLinkProvider({
    provideLinks(lineNum, cb) {
      const buf = term.buffer.active, cols = term.cols, y = lineNum - 1;
      let top = y;
      while (top > 0 && y - top < LINK_ROWS && buf.getLine(top)?.isWrapped) top--;
      const { text, rows } = lineFrom(buf, top, 2 * LINK_ROWS);
      const cell = cells(buf, top, rows, cols, text);
      const links: { range: { start: { x: number; y: number }; end: { x: number; y: number } }; text: string; activate: (e: MouseEvent) => void }[] = [];
      for (const m of text.matchAll(PLAIN_URL)) {
        const clean = m[0].replace(/[.,;:!?]+$/, "");
        if (!clean) continue;
        const from = cell(m.index).at, to = cell(m.index + clean.length - 1).at, row = (at: number) => top + Math.floor(at / cols) + 1;
        if (row(from) > lineNum || row(to) < lineNum) continue;
        links.push({
          range: { start: { x: (from % cols) + 1, y: row(from) }, end: { x: (to % cols) + 1, y: row(to) } },
          text: clean,
          activate: (e) => followLink(e, clean),
        });
      }
      cb(links.length ? links : undefined);
    },
  });
}

/** Searches `term`'s active buffer for case-insensitive matches of `q`, over the ends of rows the terminal broke;
 * returns `{ line, col, len }[]`, `len` in cells. */
function findInTerm(term: XTerm, q: string): { line: number; col: number; len: number }[] {
  const needle = q.trim().toLowerCase();
  if (!needle) return [];
  const buf = term.buffer.active, cols = term.cols, out: { line: number; col: number; len: number }[] = [];
  for (let y = 0; y < buf.length && out.length < 500;) {
    const { text, rows } = lineFrom(buf, y), low = text.toLowerCase();
    if (low.includes(needle)) {
      const cell = cells(buf, y, rows, cols, text);
      for (let i = low.indexOf(needle); i >= 0 && out.length < 500; i = low.indexOf(needle, i + needle.length)) {
        const a = cell(i).at, b = cell(i + needle.length - 1);
        out.push({ line: y + Math.floor(a / cols), col: a % cols, len: b.at + b.width - a });
      }
    }
    y += Math.max(1, rows);
  }
  return out;
}

const pasteKey = mac ? "⌘V" : windows ? "Ctrl+V" : "Ctrl+Shift+V";
function copyFrom(term: XTerm) {
  const text = term.getSelection();
  if (text) navigator.clipboard?.writeText(text).catch(() => toast("Couldn't copy to the clipboard", { kind: "error", key: "term-clip" }));
}
/** What a paste may hold: text, tabs and line ends. An escape in it could end the paste early, and the lines behind it would
 * run at once (xterm sends it as it is): a page can put one into what is copied from it. */
const CONTROLS = /[\x00-\x08\x0b\x0c\x0e-\x1f\x7f-\x9f]/g;
const pasted = (l: Live, text: string) => { l.typed = true; l.term.paste(text.replace(CONTROLS, "")); };
/** The clipboard's text as a paste (`paste`: a shell that knows them takes several lines as text and waits for Enter; sent
 * raw, the first ran at once). */
function pasteTo(l: Live, byKey: boolean) {
  const no = () => toast(byKey ? "Couldn't read the clipboard" : `Couldn't read the clipboard. ${pasteKey} pastes here`, { kind: "error", key: "term-clip" });
  const text = navigator.clipboard?.readText();
  if (!text) { no(); return; }
  text.then((t) => { if (t) pasted(l, t); }).catch(no);
}
/** A paste key where the webview pastes by itself (no question from it): its own paste comes just after the key; where it
 * has none for it, the clipboard is read. */
function pasteAfter(l: Live) {
  let came = false;
  const on = () => { came = true; };
  l.host.addEventListener("paste", on, { capture: true, once: true });
  setTimeout(() => { l.host.removeEventListener("paste", on, true); if (!came) pasteTo(l, true); }, 80);
}

/** What goes past the terminal: F6, which leaves it for its session tab, on a Mac the window's ⌘ shortcuts, and two no shell
 * has a use for: Ctrl+Tab (the next conversation) and Ctrl+` (the terminal away). Every other key is the shell's, as in a
 * terminal (Tab, Esc, and elsewhere Ctrl+K, N, O and \ too): out of it by F6, the window's Ctrl shortcuts work again. */
const appKey = (e: KeyboardEvent) => e.key === "F6" || (mac && e.metaKey) || (e.ctrlKey && !e.altKey && (e.key === "Tab" || e.key === "`" || e.code === "Backquote"));

/** The terminal's keys that are the app's: true passes one to the shell. Copy and paste are each platform's own: ⌘C and ⌘V on a
 * Mac; Ctrl+Shift+C and V elsewhere, and on Windows, as its own terminal has them, Ctrl+V, and Ctrl+C where text is selected
 * (it stops what runs where none is). Tab close (Ctrl+Shift+W) and search (Ctrl+Shift+F / ⌘F): review 25, X2 + S2. */
function keys(l: Live, e: KeyboardEvent): boolean {
  if (e.type === "keydown") {
    const k = e.key.toLowerCase(), ctrl = !mac && e.ctrlKey && !e.altKey && !e.metaKey, own = () => { e.preventDefault(); return false; };
    if (ctrl && k === "c" && (e.shiftKey || (windows && l.term.hasSelection()))) { copyFrom(l.term); if (!e.shiftKey) l.term.clearSelection(); return own(); }
    if (ctrl && k === "v" && (e.shiftKey || windows)) { if (!l.term.options.disableStdin) pasteAfter(l); return false; }
    if (ctrl && e.shiftKey && k === "w") { window.dispatchEvent(new Event("tazuna-term-close")); return own(); }
    if ((ctrl && e.shiftKey && k === "f") || (mac && e.metaKey && !e.shiftKey && k === "f")) { window.dispatchEvent(new Event("tazuna-term-find")); return own(); }
  }
  if (!appKey(e)) return true;
  // (found at the moment: the pane that opened this terminal may have gone since)
  if (e.type === "keydown" && e.key === "F6") { e.preventDefault(); document.querySelector<HTMLElement>("[role=tablist][aria-label=Terminals] [role=tab][aria-selected=true]")?.focus(); }
  return false;
}
/** Draws `l` into its host, which is on the page by now, once. */
function draw(l: Live) {
  if (l.opened) return;
  l.opened = true;
  l.term.open(l.host);
  l.term.attachCustomKeyEventHandler((e) => keys(l, e));
  l.term.onKey(() => { l.typed = true; });
  // (the webview's own paste, before xterm has it)
  l.host.addEventListener("paste", (e) => {
    const t = e.clipboardData?.getData("text/plain") ?? "";
    if (t.search(CONTROLS) >= 0) { e.preventDefault(); e.stopPropagation(); pasted(l, t); }
  }, true);
  for (const ev of ["paste", "compositionend"]) l.host.addEventListener(ev, () => { l.typed = true; }, true);
}

/** Lines kept above the screen. At 38 columns a test run's thousand were some three hundred of its own. */
const SCROLLBACK = 5000;
/** A folder's new session starting: one at a time per folder (a second press waits for the same one). `box`: where it will
 * show, to start at that size. Rejects with why it could not start (a folder deleted since). */
const starting = new Map<string, Promise<void>>();
function start(folder: string | null, box: HTMLElement | null): Promise<void> {
  const key = keyOf(folder), was = starting.get(key);
  if (was) return was;
  const now = (async () => {
    // measured in the app's mono, so it has to be there first
    await document.fonts.load('12px "Geist Mono"').catch(() => {});
    const term = new XTerm({ fontFamily: '"Geist Mono", ui-monospace, monospace', fontSize: 12, lineHeight: 1.45, theme: theme(),
      minimumContrastRatio: 4.5, scrollback: SCROLLBACK,
      cursorBlink: !matchMedia("(prefers-reduced-motion: reduce)").matches,
      // a link a program marks (OSC 8) opens in the browser, http and https only (main.rs open_link)
      linkHandler: { activate: followLink } });
    wireWebLinks(term);
    const fit = new FitAddon();
    term.loadAddon(fit);
    const host = document.createElement("div"), l: Live = { term, fit, host, opened: false, typed: false };
    // drawn unseen at the size it will have, and the shell started at that: at 80 columns and narrowed after, its first
    // prompt was broken and left a stray "%" and blank lines
    if (box?.isConnected && box.clientWidth) {
      host.style.cssText = `position:absolute;visibility:hidden;width:${box.clientWidth}px;height:${box.clientHeight}px`;
      box.append(host);
      draw(l);
      fit.fit();
    }
    // each batch acknowledged once drawn: the shell's side holds back past a megabyte not yet drawn (a flood waits)
    let id = 0, owed = 0;
    const ack = (n: number) => { if (id) invoke("pty_ack", { id, n }).catch(() => {}); else owed += n; };
    const out = new Channel<ArrayBuffer>((data) => { const b = new Uint8Array(data); term.write(b, () => ack(b.length)); });
    try {
      id = await invoke<number>("pty_open", { cwd: folder ?? undefined, cols: term.cols, rows: term.rows, onData: out });
    } catch (e) {
      term.dispose(); host.remove();
      throw e;
    }
    host.style.cssText = "width:100%;height:100%";
    if (owed) { ack(owed); owed = 0; }
    term.onData((data) => {
      invoke("pty_write", { id, data }).catch(refused);
      // Unix can miss a short job between samples; Windows does not report jobs. Recheck the branch after Enter as well.
      if (folder && data.includes("\r")) setTimeout(() => terms.nudge(key), 1500);
    });
    // mouse reports past 127 and the like, byte for byte
    term.onBinary((data) => { invoke("pty_write", { id, bytes: Array.from(data, (c) => c.charCodeAt(0) & 255) }).catch(refused); });
    term.onResize(({ cols, rows }) => { invoke("pty_resize", { id, cols, rows }).catch(() => {}); });
    live.set(id, l);
    terms.add(key, id);
    const over = early.get(id);
    if (over) { early.delete(id); ended(over); }
  })().finally(() => starting.delete(key));
  starting.set(key, now);
  return now;
}
const close = (id: number) => { invoke("pty_kill", { id }).catch(() => {}); terms.remove(id); };
/** Input the shell's side refused (its program reads nothing and a lot waits already): said, never dropped silently. */
const refused = (e: unknown) => { if (/not reading/.test(String(e))) toast("Input dropped: the program in this terminal isn't reading it", { key: "term-refused" }); };
/** Why one could not start, said plainly: a folder moved or deleted since, a computer out of reach ("off"), else the system's own
 * words. */
const cannot = (why: string, pc?: Pc) => { if (pc && why === "off") return <>{pc.name} does not answer right now.</>; const gone = why.match(/^no such folder: (.*)$/s); return gone ? <>This folder is not there any more: <span className="[overflow-wrap:anywhere]">{gone[1]}</span></> : <>Could not start a terminal: {why}</>; };
const name = (folder: string | null) => (folder ? bare(folder).split(/[\\/]/).filter(Boolean).pop() ?? folder : "~");

/** `pc`: the conversation runs on another computer, and so do its shells, once that computer allowed it (`onAsk`). */
export default function TerminalPane({ folder, pc, onAsk, onLeave, at = "side", onMove, onHide, wide, onWide }: { folder: string | null; pc?: Pc; onAsk?: () => void; onLeave?: () => void;
  /** at the conversation's foot, on a ground of its own, or in the work panel; its button moves it to the other */
  at?: "side" | "bottom"; onMove?: (to: "side" | "bottom") => void;
  /** put away (what runs in it goes on) */
  onHide?: () => void; /** under the conversation: as wide as the window, or as the message box */ wide?: boolean; onWide?: () => void }) {
  // (a console on Windows does not say what runs in it: there every close asks, and Stop is always there)
  const foot = at === "bottom", allowed = !pc || pc.term === "yes", blind = pc ? pc.windows : windows, home = pc ? `Home folder on ${pc.name}` : "Home folder";
  const key = keyOf(folder), t = useTerms(key), asks = useAsk(), box = useRef<HTMLDivElement>(null);
  const links = useContext(FarPagesCtx)?.link ?? null;
  useLayoutEffect(() => { far = links; return () => { far = null; }; }, [links]);
  const on = t.list.find((s) => s.id === t.on), elsewhere = useElsewhere(key);
  // a session running a command is closed on a second ask (×, Delete or ⌘W again within a few seconds): the first one says
  // what it would end. On Windows, whose console does not say what runs, every close asks
  const [sure, setSure] = useState<number | null>(null);
  const [ctxMenu, setCtxMenu] = useState<{ x: number; y: number } | null>(null);
  // Lightweight terminal buffer search (⌘F on Mac / Ctrl+Shift+F on Win/Linux; review 25, S2).
  const [findOpen, setFindOpen] = useState(false);
  const [findQ, setFindQ] = useState("");
  const [findHits, setFindHits] = useState<{ line: number; col: number; len: number }[]>([]);
  const [findAt, setFindAt] = useState(0);
  const findInput = useRef<HTMLInputElement>(null);
  const activeLive = t.on != null ? live.get(t.on) : undefined;
  const jumpHit = (hits: { line: number; col: number; len: number }[], idx: number) => {
    if (!hits.length || !activeLive) return;
    const i = ((idx % hits.length) + hits.length) % hits.length;
    setFindAt(i);
    const h = hits[i];
    activeLive.term.scrollToLine(Math.max(0, h.line - 3));
    activeLive.term.select(h.col, h.line, h.len);
  };
  useEffect(() => {
    if (!findOpen || !activeLive) { setFindHits([]); return; }
    const hits = findInTerm(activeLive.term, findQ);
    setFindHits(hits);
    if (hits.length) jumpHit(hits, hits.length - 1);
    else activeLive.term.clearSelection();
  }, [findOpen, findQ, t.on]);
  const openFind = () => {
    setFindOpen(true);
    requestAnimationFrame(() => { findInput.current?.focus(); findInput.current?.select(); });
  };
  useEffect(() => { if (sure == null) return; const t = setTimeout(() => setSure(null), 4000); return () => clearTimeout(t); }, [sure]);
  const shut = (id: number, byKey?: boolean) => {
    const s = t.list.find((x) => x.id === id);
    if ((blind || s?.running) && !s?.ended && sure !== id) { setSure(id); return; }
    setSure(null); close(id);
    // the keyboard stays where it closed it from: on the tabs, else in the terminal that is shown now
    if (byKey) requestAnimationFrame(() => (tabs.current?.querySelector<HTMLElement>("[aria-selected=true]") ?? empty.current)?.focus());
    else if (id === t.on) handOn = true;
  };
  // the keyboard goes to the terminal only when it was asked for (the tab or Open terminal here pressed, a session picked or
  // added), never because another conversation came on screen or the panel moved over the conversation
  const focusNext = useRef(false), tabs = useRef<HTMLDivElement>(null), more = useRef<HTMLButtonElement>(null), empty = useRef<HTMLButtonElement>(null);
  const [opening, setOpening] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const begin = (focus: boolean) => {
    focusNext.current = focus; setOpening(true); setFailed(null);
    start(folder, box.current).catch((e) => setFailed(String(e).replace(/^Error: /, ""))).finally(() => setOpening(false));
  };
  useEffect(() => setFailed(null), [key]);
  // Stop was pressed and what runs took no notice for three seconds: Stop is Force stop for a while (a kill)
  const [stop, setStop] = useState<"asked" | "stuck" | null>(null), running = on?.running;
  useEffect(() => setStop(null), [t.on, running]);
  useEffect(() => { if (!stop) return; const next = setTimeout(() => setStop(stop === "asked" ? "stuck" : null), stop === "asked" ? 3000 : 15000); return () => clearTimeout(next); }, [stop]);
  const interrupt = (id: number) => {
    const force = stop === "stuck";
    invoke("pty_interrupt", { id, force }).catch(() => {});
    if (!blind) setStop(force ? null : "asked");
    live.get(id)?.term.focus();
  };
  // asked for: a session if the folder has none, and the keyboard
  useEffect(() => {
    if (!allowed) return;
    const focus = takeAsk(key);
    if (focus == null) return;
    if (!t.list.length) begin(focus);
    else if (focus) { focusNext.current = true; const l = t.on != null ? live.get(t.on) : undefined; if (l?.opened) { l.term.focus(); focusNext.current = false; } }
  }, [asks, key, allowed]);
  // out of reach: what is typed meanwhile would arrive all at once, much later
  const off = !!pc?.off;
  useEffect(() => { for (const s of t.list) { const l = live.get(s.id); if (l && !s.ended) l.term.options.disableStdin = off; } }, [off, t.list]);
  useLayoutEffect(() => {
    const l = t.on != null ? live.get(t.on) : undefined, el = box.current;
    if (!el) return;
    el.replaceChildren(...(l ? [l.host] : []));
    const focus = focusNext.current || handOn;
    handOn = false;
    if (!l) { if (focus) { (empty.current ?? more.current)?.focus(); focusNext.current = false; } return; }
    draw(l);
    l.fit.fit();
    if (focus) { l.term.focus(); focusNext.current = false; }
  }, [t.on]);
  // the panel's width or the window's height: the PTY's size follows, once a frame
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    let frame = 0;
    const ro = new ResizeObserver(() => { cancelAnimationFrame(frame); frame = requestAnimationFrame(() => { edges(); for (const l of live.values()) if (l.host.isConnected) l.fit.fit(); }); });
    ro.observe(el);
    return () => { ro.disconnect(); cancelAnimationFrame(frame); };
  }, []);
  // ⌘W (Mac) or Ctrl+Shift+W (Win/Linux) with keyboard in terminal closes session; ⌘F / Ctrl+Shift+F opens buffer search.
  useEffect(() => {
    const onClose = () => { if (t.on != null) shut(t.on); };
    const onFind = () => openFind();
    const onMenuFind = () => { if (document.activeElement?.closest("#tz-term-panel, .xterm")) openFind(); };
    window.addEventListener("tazuna-term-close", onClose);
    window.addEventListener("tazuna-term-find", onFind);
    window.addEventListener("tazuna-find", onMenuFind);
    return () => {
      window.removeEventListener("tazuna-term-close", onClose);
      window.removeEventListener("tazuna-term-find", onFind);
      window.removeEventListener("tazuna-find", onMenuFind);
    };
  }, [t.on, t.list, sure]);
  const pick = (id: number) => { focusNext.current = true; terms.choose(key, id); };
  const nth = t.list.findIndex((s) => s.id === t.on), many = t.list.length > (foot ? 5 : 2);
  // more tabs than fit: the row fades where it goes on (cut clean, the rest looked closed)
  const [cut, setCut] = useState("");
  const edges = () => {
    const r = tabs.current;
    if (!r) return;
    const left = r.scrollLeft > 1, right = r.scrollLeft + r.clientWidth < r.scrollWidth - 1;
    setCut(left && right ? "[mask-image:linear-gradient(to_right,transparent,#000_16px,#000_calc(100%-16px),transparent)]" : right ? "[mask-image:linear-gradient(to_right,#000_calc(100%-16px),transparent)]" : left ? "[mask-image:linear-gradient(to_right,transparent,#000_16px)]" : "");
  };
  useLayoutEffect(() => {
    // the chosen one in view, also when another's name grows (a command began there)
    tabs.current?.querySelector("[aria-selected=true]")?.parentElement?.scrollIntoView({ block: "nearest", inline: "nearest" });
    edges();
  }, [t.list, t.on, sure]);
  return (
    <div className={`flex min-h-0 flex-1 flex-col ${foot ? "gap-1 px-3 pb-2 pt-[7px]" : "gap-2 pb-4"}`}>
      <div className="flex h-7 min-w-0 flex-none items-center gap-1">
        {pc && <span title={off ? `On ${pc.full}, which is offline` : `Commands here run on ${pc.full}`} className={`mr-1 inline-flex h-[22px] flex-none items-center gap-1 rounded-[5px] border px-1.5 text-[11px] font-medium ${off ? "border-dashed border-line-strong text-faint" : "border-line-strong text-muted"}`}><Monitor size={11} strokeWidth={1.75} aria-hidden="true" />{pc.name}</span>}
        {/* the arrows, Home and End move between sessions, Delete (⌘⌫ on a Mac) closes the chosen one (Esc takes back its
            question) */}
        <div ref={tabs} role="tablist" aria-label="Terminals" onScroll={edges} data-esc-own={sure != null || undefined} className={`flex min-w-0 items-center gap-1 overflow-x-auto p-px [scrollbar-width:none] ${cut}`}
          onKeyDown={(e) => {
            if (e.key === "Delete" || (e.key === "Backspace" && e.metaKey)) { e.preventDefault(); if (t.on != null) shut(t.on, true); }
            else if (e.key === "Escape" && sure != null) { e.preventDefault(); e.stopPropagation(); setSure(null); }
            else rovingKeys(e, t.list.map((s) => s.id), nth, (id) => { setSure(null); terms.choose(key, id); });
          }}>
          {t.list.map((s) => {
            const chosen = s.id === t.on, whole = label(s, name(folder)), name_ = label(s, name(folder), many && !chosen), asking = sure === s.id;
            return (
              // the chosen one keeps its name whole (up to the row's width); the other of two is cut first, and three or
              // more are their numbers, the row scrolling where even those do not fit
              <span key={s.id} className={`flex h-[26px] items-center rounded-md text-[12.5px] ${chosen ? "min-w-0 max-w-full flex-none bg-card font-medium text-ink shadow-[0_0_0_1px_var(--line-strong)]" : many ? "max-w-[96px] flex-none text-muted hover:text-ink" : "min-w-0 flex-[0_1_auto] text-muted hover:text-ink"}`}>
                <button role="tab" id={`tz-term-tab-${s.id}`} aria-selected={chosen} aria-controls="tz-term-panel" tabIndex={chosen ? 0 : -1} onClick={() => { setSure(null); pick(s.id); }}
                  aria-label={asking || whole === name_ ? undefined : whole} title={asking ? "× or Delete again to close" : s.ended ? `${whole}: ended` : s.running ? `${label({ ...s, running: "" }, name(folder))}: running ${s.running}` : many ? whole : folder && !/\|~$/.test(folder) ? bare(folder) : home}
                  className={`flex h-full min-w-0 items-center gap-1.5 rounded-md bg-transparent! pl-2 outline-offset-[-2px] ${chosen ? "pr-1" : "pr-2"} ${many && !chosen ? "min-w-[26px] justify-center tabular-nums" : ""}`}>
                  {s.running ? <LoaderCircle size={13} strokeWidth={1.75} className="flex-none animate-spin text-live" aria-hidden="true" />
                    : s.ended ? <SquareX size={13} strokeWidth={1.5} className="flex-none text-warn" aria-hidden="true" />
                    : (!many || chosen) && <SquareTerminal size={13} strokeWidth={1.5} className="flex-none text-faint" aria-hidden="true" />}
                  <span className={`truncate ${asking ? "text-bad" : ""}`}>{asking ? (s.running ? "Stop and close?" : "Close this terminal?") : name_}</span></button>
                {/* the pointer's way to close it; the keyboard's is Delete on the tab */}
                {chosen && <button tabIndex={-1} aria-hidden="true" onClick={() => shut(s.id)} title="Close"
                  className="mr-0.5 grid size-6 flex-none place-items-center rounded text-faint hover:text-ink"><X size={12} strokeWidth={1.75} /></button>}
              </span>
            );
          })}
        </div>
        <button ref={more} onClick={() => begin(true)} disabled={!allowed || off} aria-label="New terminal" title="New terminal"
          className={`grid size-[26px] flex-none place-items-center rounded-md text-muted hover:text-ink disabled:opacity-40 ${allowed ? "" : "hidden"}`}><Plus size={14} strokeWidth={1.5} /></button>
        {/* (in the row, never a line of its own: the terminal would be drawn anew at another height, there too) */}
        {off && t.list.length > 0 ? <span role="status" className="tz-fade min-w-0 flex-1 truncate pl-1 text-[12px] text-muted" title="You can type again once it is back">Offline. What runs there goes on.</span> : <span className="flex-1" />}
        {/* while something runs (Windows' console does not say, so there always) */}
        {on && !on.ended && !off && (on.running || blind) && <button onClick={() => interrupt(on.id)} title={stop === "stuck" ? `${on.running} did not stop. This ends it at once: what it has not saved is lost` : "Stop (Ctrl+C)"}
          className={`${quietButton} flex flex-none items-center gap-1.5 whitespace-nowrap py-0.5 text-[12px] ${stop === "stuck" ? "!text-bad" : ""}`}><span aria-hidden="true" className="size-[9px] rounded-[1.5px] bg-current" />{stop === "stuck" ? "Force stop" : "Stop"}</button>}
        {onWide && <button onClick={onWide} aria-pressed={wide} aria-label="As wide as the window" title={wide ? "As wide as the message box" : "As wide as the window"}
          className="grid size-[26px] flex-none place-items-center rounded-md text-faint hover:text-ink">{wide ? <FoldHorizontal size={14} strokeWidth={1.5} /> : <UnfoldHorizontal size={14} strokeWidth={1.5} />}</button>}
        {onMove && <button onClick={() => { handOn = true; onMove(foot ? "side" : "bottom"); }} aria-label={foot ? "Move it to the work panel" : "Move it under the conversation"} title={foot ? "Move it to the work panel" : "Move it under the conversation"}
          className="grid size-[26px] flex-none place-items-center rounded-md text-faint hover:text-ink">{foot ? <PanelRight size={14} strokeWidth={1.5} /> : <PanelBottom size={14} strokeWidth={1.5} />}</button>}
        {onHide && <button onClick={onHide} aria-label="Hide the terminal" title={`Hide the terminal (${keysOf("⌘J")}). What runs in it goes on`}
          className="grid size-[26px] flex-none place-items-center rounded-md text-faint hover:text-ink"><ChevronDown size={15} strokeWidth={1.5} /></button>}
      </div>
      {/* by the tabs, never over the terminal's lines: why the shell shown is gone (its output stays), or why another one could
          not start beside it */}
      {(on?.ended || (failed && t.list.length > 0)) && (
        <div role="status" className="flex flex-none flex-wrap items-center gap-x-2 gap-y-1.5 rounded-[10px] border border-line-strong bg-card py-1.5 pl-3 pr-1.5 text-[12.5px] text-ink-2">
          <span className="min-w-[150px] flex-1">{failed ? cannot(failed, pc) : allowed ? on!.ended : `${pc!.name} took this terminal back. What ran in it has ended.`}</span>
          <span className="ml-auto flex flex-none gap-1.5">
            {allowed && <button onClick={() => { if (!failed) close(on!.id); begin(true); }} className={quietButton}>{failed ? "Try again" : "New terminal"}</button>}
            <button onClick={() => { if (failed) { setFailed(null); activeLive?.term.focus(); } else shut(on!.id); }} className={quietButton}>{failed ? "Dismiss" : "Close"}</button></span>
        </div>
      )}
      <div role="tabpanel" id="tz-term-panel" aria-labelledby={on ? `tz-term-tab-${on.id}` : undefined} aria-description="F6 leaves the terminal"
        onContextMenu={(e) => { if (!t.list.length) return; e.preventDefault(); setCtxMenu({ x: e.clientX, y: e.clientY }); }}
        className={`relative min-h-0 flex-1 overflow-hidden ${foot ? "pl-1" : "rounded-[10px] border border-line bg-term py-2.5 pl-3 pr-1"}`}>
        {findOpen && (
          <div role="search" data-esc-own onKeyDown={(e) => {
            if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); setFindOpen(false); activeLive?.term.clearSelection(); activeLive?.term.focus(); }
          }} className="tz-pop absolute inset-x-2 top-2 z-20 ml-auto flex max-w-[330px] items-center gap-1 rounded-lg border border-line-strong bg-card py-1 pl-2 pr-1 shadow-[var(--shadow-pop)]">
            <Search size={13} strokeWidth={1.5} className="flex-none text-faint" aria-hidden="true" />
            <input ref={findInput} value={findQ} onChange={(e) => setFindQ(e.target.value)} placeholder="Find in terminal" aria-label="Find in terminal"
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.nativeEvent.isComposing) { e.preventDefault(); jumpHit(findHits, e.shiftKey ? findAt - 1 : findAt + 1); }
              }}
              className="min-w-0 flex-1 bg-transparent text-[12px] text-ink outline-none placeholder:text-faint" />
            <span role="status" className="flex-none text-right text-[11px] tabular-nums text-faint">{findQ.trim() ? (findHits.length ? `${findAt + 1}/${findHits.length}${findHits.length === 500 ? "+" : ""}` : "No matches") : ""}</span>
            <button type="button" disabled={!findHits.length} onClick={() => jumpHit(findHits, findAt - 1)} aria-label="Previous match" className="grid size-6 place-items-center rounded text-muted hover:bg-hover disabled:opacity-40"><ChevronUp size={13} /></button>
            <button type="button" disabled={!findHits.length} onClick={() => jumpHit(findHits, findAt + 1)} aria-label="Next match" className="grid size-6 place-items-center rounded text-muted hover:bg-hover disabled:opacity-40"><ChevronDown size={13} /></button>
            <button type="button" onClick={() => { setFindOpen(false); activeLive?.term.clearSelection(); activeLive?.term.focus(); }} aria-label="Close terminal find" className="grid size-6 place-items-center rounded text-muted hover:bg-hover"><X size={13} /></button>
          </div>
        )}
        <div ref={box} className={`h-full w-full transition-opacity duration-200 ${off ? "opacity-55" : ""}`} />
        {!allowed && !t.list.length && <FarTerm pc={pc!} foot={foot} onAsk={onAsk} onLeave={onLeave} />}
        {ctxMenu && <PopMenu at={ctxMenu} label="Terminal actions" onClose={() => setCtxMenu(null)}>
          <button role="menuitem" disabled={!activeLive?.term.hasSelection()} onClick={() => { if (activeLive) copyFrom(activeLive.term); setCtxMenu(null); activeLive?.term.focus(); }} className={menuItem}><Copy size={14} strokeWidth={1.5} className="text-muted" />Copy</button>
          <button role="menuitem" disabled={!!on?.ended} onClick={() => { if (activeLive) pasteTo(activeLive, false); setCtxMenu(null); activeLive?.term.focus(); }} className={menuItem}><ClipboardPaste size={14} strokeWidth={1.5} className="text-muted" />Paste</button>
          <button role="menuitem" onClick={() => { setCtxMenu(null); openFind(); }} className={menuItem}><Search size={14} strokeWidth={1.5} className="text-muted" />Find in terminal</button>
        </PopMenu>}
        {allowed && !t.list.length && !opening && <div className={`absolute inset-0 flex flex-col items-start gap-2 py-2.5 text-[12.5px] text-muted ${foot ? "px-1" : "px-3"}`}>
          <span role="status">{failed && !(off && failed === "off") ? cannot(failed, pc) : off ? `${pc!.name} is offline. A terminal opens there once it is back.` : "No terminal open"}
            {/* terminals left open in other folders: they come back with a conversation there */}
            {elsewhere > 0 && <span className="block text-faint">{elsewhere === 1 ? "1 open in another folder" : `${elsewhere} open in other folders`}</span>}</span>
          <button ref={empty} disabled={off} onClick={() => begin(true)} className={quietButton}>{failed && !off ? "Try again" : "New terminal"}</button></div>}
      </div>
    </div>
  );
}

/** The other computer has not allowed a terminal yet: what it would be, and the way to ask. */
function FarTerm({ pc, foot, onAsk, onLeave }: { pc: Pc; foot: boolean; onAsk?: () => void; onLeave?: () => void }) {
  const n = pc.name, asks = pc.term === "asks", here = THIS.replace("This", "this"), [head, text, act]: [string, React.ReactNode, React.ReactNode?] =
    pc.term === "old" ? [`First update tazuna on ${n}`, "The one there has no terminal to give yet."]
    : pc.may === "read" ? [`${n} lets its chats only be read here`, "A terminal goes further than that. Choose “Read and answer” there first: Settings, Sync."]
    : asks ? [`Say yes on ${n}`, <span role="status">{pc.note || `tazuna there asks whether ${here} may have a terminal. It opens here as soon as you say yes.`}</span>, <button onClick={onLeave} className={quietButton}>Cancel</button>]
    : [`A terminal on ${n}`, <>What you type here runs there, as you. That goes further than its chats, so {n} has to allow it once.{pc.note && <span role="status" className="mt-1.5 block text-warn">{pc.note}</span>}</>,
      <button onClick={onAsk} disabled={pc.off} title={pc.off ? `${n} is offline` : undefined} className={accentButton}>Ask {n}</button>];
  return (
    <div className={`tz-fade absolute inset-0 grid overflow-y-auto p-4 ${foot ? "place-items-center" : "content-start pt-10 justify-items-center"} text-center`}>
      <div key={head} className="tz-fade max-w-[360px]">
        <SquareTerminal size={20} strokeWidth={1.5} className="mx-auto text-muted" aria-hidden="true" />
        <div className="mt-2 text-[13.5px] font-medium text-ink">{head}</div>
        <p className="mt-1 text-[12.5px] leading-relaxed text-muted">{text}</p>
        {act && <div className="mt-3">{act}</div>}
      </div>
    </div>
  );
}
