// The work panel's Terminal tab (design review 14, S2-a of mockups/v14.html), loaded only when the tab first opens (xterm.js
// in a chunk of its own). Sessions per folder (lib/terms.ts) as tabs with + and ×, each a real PTY running the user's login
// shell (src-tauri/src/pty.rs). A session starts only when asked for (the Terminal tab or "Open terminal here" pressed, +),
// and only then does the keyboard go to it. Stop interrupts what runs in front of the shell. Drawn in the app's tokens: on
// paper in light, a step under the sheet in dark, the app's mono.
import "@xterm/xterm/css/xterm.css";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal as XTerm, type ITheme } from "@xterm/xterm";
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { LoaderCircle, Plus, SquareTerminal, X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { core } from "../lib/tazuna";
import { keyOf, label, takeAsk, terms, useAsk, useElsewhere, useTerms } from "../lib/terms";
import { toast } from "../lib/toast";
import { quietButton, rovingKeys } from "./Controls";

type Live = { term: XTerm; fit: FitAddon; host: HTMLDivElement; opened: boolean };
/** Each session's terminal, kept while its tab is not on screen (its scrollback stays); dropped with its session. */
const live = new Map<number, Live>();
terms.subscribe(() => {
  const ids = terms.ids();
  for (const [id, l] of live) if (!ids.has(id)) { l.term.dispose(); live.delete(id); }
});

const mac = navigator.userAgent.includes("Mac"), windows = navigator.userAgent.includes("Windows");
const css = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
/** The ANSI colours from the app's palette, each 4.5:1 or more on the terminal's ground in both themes (the lowest: faint,
 * 5.8:1 on paper), but black in dark: a step over the ground, as dark terminals draw it (mostly a background there). White
 * is a text level, so it does not vanish on paper. */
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
// light and dark (or the accent) change: every terminal follows
new MutationObserver(() => { const t = theme(); for (const l of live.values()) l.term.options.theme = t; })
  .observe(document.documentElement, { attributes: true, attributeFilter: ["class", "data-accent"] });

// the shells' news: what runs in front of each (Unix), and one that ended by itself (exit, ctrl-d)
listen<{ id: number; name: string }>("pty-busy", (e) => terms.running(e.payload.id, e.payload.name)).catch(() => {});
listen<number>("pty-exit", (e) => terms.remove(e.payload)).catch(() => {});

/** What goes past the terminal: F6, which leaves it for its session tab, and on a Mac the window's ⌘ shortcuts. Every other
 * key is the shell's, as in a terminal (Tab, Esc, and elsewhere Ctrl+K, N, O and \ too): out of it by F6, the window's
 * Ctrl shortcuts work again. */
const appKey = (e: KeyboardEvent) => e.key === "F6" || (mac && e.metaKey);

/** A folder's new session starting: one at a time per folder (a second press waits for the same one). Rejects with why it
 * could not start (a folder deleted since). */
const starting = new Map<string, Promise<void>>();
function start(folder: string | null): Promise<void> {
  const key = keyOf(folder), was = starting.get(key);
  if (was) return was;
  const now = (async () => {
    // measured in the app's mono, so it has to be there first
    await document.fonts.load('12px "Geist Mono"').catch(() => {});
    const term = new XTerm({ fontFamily: '"Geist Mono", ui-monospace, monospace', fontSize: 12, lineHeight: 1.45, theme: theme(),
      cursorBlink: !matchMedia("(prefers-reduced-motion: reduce)").matches,
      // a link a program marks (OSC 8) opens in the browser, http and https only (main.rs open_link)
      linkHandler: { activate: (_e, uri) => { core.openLink(uri).catch(() => {}); } } });
    const fit = new FitAddon();
    term.loadAddon(fit);
    const host = document.createElement("div");
    host.style.cssText = "width:100%;height:100%";
    // each batch acknowledged once drawn: the shell's side holds back past a megabyte not yet drawn (a flood waits)
    let id = 0, owed = 0;
    const ack = (n: number) => { if (id) invoke("pty_ack", { id, n }).catch(() => {}); else owed += n; };
    const out = new Channel<ArrayBuffer>((data) => { const b = new Uint8Array(data); term.write(b, () => ack(b.length)); });
    try {
      id = await invoke<number>("pty_open", { cwd: folder ?? undefined, cols: 80, rows: 24, onData: out });
    } catch (e) {
      term.dispose();
      throw e;
    }
    if (owed) { ack(owed); owed = 0; }
    term.onData((data) => {
      invoke("pty_write", { id, data }).catch(refused);
      // Windows' console does not say when a command ends: the header's branch is read again a moment after one is entered
      // (ponytail: a fixed 1.5 s, enough for a `git switch`; a longer checkout shows at the next reply or window focus)
      if (windows && data.includes("\r")) setTimeout(() => terms.nudge(key), 1500);
    });
    // mouse reports past 127 and the like, byte for byte
    term.onBinary((data) => { invoke("pty_write", { id, bytes: Array.from(data, (c) => c.charCodeAt(0) & 255) }).catch(refused); });
    term.onResize(({ cols, rows }) => { invoke("pty_resize", { id, cols, rows }).catch(() => {}); });
    live.set(id, { term, fit, host, opened: false });
    terms.add(key, id);
  })().finally(() => starting.delete(key));
  starting.set(key, now);
  return now;
}
const close = (id: number) => { invoke("pty_kill", { id }).catch(() => {}); terms.remove(id); };
/** Input the shell's side refused (its program reads nothing and a lot waits already): said, never dropped silently. */
const refused = (e: unknown) => { if (/not reading/.test(String(e))) toast("Input dropped: the program in this terminal isn't reading it", { key: "term-refused" }); };
const name = (folder: string | null) => (folder ? folder.split(/[\\/]/).filter(Boolean).pop() ?? folder : "~");

export default function TerminalPane({ folder }: { folder: string | null }) {
  const key = keyOf(folder), t = useTerms(key), asks = useAsk(), box = useRef<HTMLDivElement>(null);
  const on = t.list.find((s) => s.id === t.on), elsewhere = useElsewhere(key);
  // a session running a command is closed on a second ask (×, Delete or ⌘W again within a few seconds): the first one says
  // what it would end. On Windows, whose console does not say what runs, every close asks
  const [sure, setSure] = useState<number | null>(null);
  useEffect(() => { if (sure == null) return; const t = setTimeout(() => setSure(null), 4000); return () => clearTimeout(t); }, [sure]);
  const shut = (id: number) => {
    if ((windows || t.list.find((s) => s.id === id)?.running) && sure !== id) { setSure(id); return; }
    setSure(null); close(id);
  };
  // the keyboard goes to the terminal only when it was asked for (the tab or Open terminal here pressed, a session picked or
  // added), never because another conversation came on screen or the panel moved over the conversation
  const focusNext = useRef(false);
  const [opening, setOpening] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const begin = (focus: boolean) => {
    focusNext.current = focus; setOpening(true); setFailed(null);
    start(folder).catch((e) => setFailed(String(e).replace(/^Error: /, ""))).finally(() => setOpening(false));
  };
  useEffect(() => setFailed(null), [key]);
  // asked for: a session if the folder has none, and the keyboard
  useEffect(() => {
    const focus = takeAsk(key);
    if (focus == null) return;
    if (!t.list.length) begin(focus);
    else if (focus) { focusNext.current = true; const l = t.on != null ? live.get(t.on) : undefined; if (l?.opened) { l.term.focus(); focusNext.current = false; } }
  }, [asks, key]);
  useLayoutEffect(() => {
    const l = t.on != null ? live.get(t.on) : undefined, el = box.current;
    if (!el) return;
    el.replaceChildren(...(l ? [l.host] : []));
    if (!l) return;
    if (!l.opened) {
      l.term.open(l.host); l.opened = true;
      l.term.attachCustomKeyEventHandler((e) => {
        if (!appKey(e)) return true;
        // (found at the moment: the pane that opened this terminal may have gone since)
        if (e.type === "keydown" && e.key === "F6") { e.preventDefault(); document.querySelector<HTMLElement>("[role=tablist][aria-label=Terminals] [role=tab][aria-selected=true]")?.focus(); }
        return false;
      });
    }
    l.fit.fit();
    if (focusNext.current) { l.term.focus(); focusNext.current = false; }
  }, [t.on]);
  // the panel's width or the window's height: the PTY's size follows, once a frame
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    let frame = 0;
    const ro = new ResizeObserver(() => { cancelAnimationFrame(frame); frame = requestAnimationFrame(() => { for (const l of live.values()) if (l.host.isConnected) l.fit.fit(); }); });
    ro.observe(el);
    return () => { ro.disconnect(); cancelAnimationFrame(frame); };
  }, []);
  // ⌘W with the keyboard in the terminal (App.tsx): its session, not the window
  useEffect(() => {
    const onClose = () => { if (t.on != null) shut(t.on); };
    window.addEventListener("tazuna-term-close", onClose);
    return () => window.removeEventListener("tazuna-term-close", onClose);
  }, [t.on, t.list, sure]);
  const pick = (id: number) => { focusNext.current = true; terms.choose(key, id); };
  const at = t.list.findIndex((s) => s.id === t.on);
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2 pb-4">
      <div className="flex h-7 min-w-0 flex-none items-center gap-1">
        {/* the arrows, Home and End move between sessions, Delete (⌘⌫ on a Mac) closes the chosen one (Esc takes back its
            question) */}
        <div role="tablist" aria-label="Terminals" data-esc-own={sure != null || undefined} className="flex min-w-0 items-center gap-1"
          onKeyDown={(e) => {
            if (e.key === "Delete" || (e.key === "Backspace" && e.metaKey)) { e.preventDefault(); if (t.on != null) shut(t.on); }
            else if (e.key === "Escape" && sure != null) { e.preventDefault(); e.stopPropagation(); setSure(null); }
            else rovingKeys(e, t.list.map((s) => s.id), at, (id) => { setSure(null); terms.choose(key, id); });
          }}>
          {t.list.map((s) => {
            const chosen = s.id === t.on, name_ = label(s, name(folder)), asking = sure === s.id;
            return (
              // the chosen one keeps its name whole (up to the row's width); the others are cut first
              <span key={s.id} className={`flex h-[26px] min-w-0 items-center rounded-md text-[12.5px] ${chosen ? "max-w-full flex-none bg-card font-medium text-ink shadow-[0_0_0_1px_var(--line-strong)]" : "flex-[0_1_auto] text-muted hover:text-ink"}`}>
                <button role="tab" id={`tz-term-tab-${s.id}`} aria-selected={chosen} aria-controls="tz-term-panel" tabIndex={chosen ? 0 : -1} onClick={() => { setSure(null); pick(s.id); }}
                  title={asking ? "× or Delete again to close" : s.running ? `Running ${s.running}` : folder ?? "Home folder"}
                  className={`flex h-full min-w-0 items-center gap-1.5 rounded-md bg-transparent! pl-2 ${chosen ? "pr-1" : "pr-2"}`}>
                  {s.running ? <LoaderCircle size={13} strokeWidth={1.75} className="flex-none animate-spin text-live" aria-hidden="true" />
                    : <SquareTerminal size={13} strokeWidth={1.5} className="flex-none text-faint" aria-hidden="true" />}
                  <span className={`truncate ${asking ? "text-bad" : ""}`}>{asking ? (s.running ? "Stop and close?" : "Close this terminal?") : name_}</span></button>
                {/* the pointer's way to close it; the keyboard's is Delete on the tab */}
                {chosen && <button tabIndex={-1} aria-hidden="true" onClick={() => shut(s.id)} title="Close"
                  className="mr-1 grid size-[18px] flex-none place-items-center rounded text-faint hover:text-ink"><X size={12} strokeWidth={1.75} /></button>}
              </span>
            );
          })}
        </div>
        <button onClick={() => begin(true)} aria-label="New terminal" title="New terminal"
          className="grid size-[26px] flex-none place-items-center rounded-md text-muted hover:text-ink"><Plus size={14} strokeWidth={1.5} /></button>
        <span className="flex-1" />
        {/* while something runs (Windows' console does not say, so there always) */}
        {on && (on.running || windows) && <button onClick={() => { invoke("pty_interrupt", { id: on.id }).catch(() => {}); live.get(on.id)?.term.focus(); }} title="Stop (Ctrl+C)"
          className={`${quietButton} flex flex-none items-center gap-1.5 py-0.5 text-[12px]`}><span aria-hidden="true" className="size-[9px] rounded-[1.5px] bg-current" />Stop</button>}
      </div>
      <div role="tabpanel" id="tz-term-panel" aria-labelledby={on ? `tz-term-tab-${on.id}` : undefined} aria-description="F6 leaves the terminal"
        className="relative min-h-0 flex-1 overflow-hidden rounded-[10px] border border-line bg-term py-2.5 pl-3 pr-1">
        <div ref={box} className="h-full w-full" />
        {!t.list.length && !opening && <div className="absolute inset-0 flex flex-col items-start gap-2 px-3 py-2.5 text-[12.5px] text-muted">
          <span>{failed ? `Could not start a terminal: ${failed}` : "No terminal open"}
            {/* terminals left open in other folders: they come back with a conversation there */}
            {elsewhere > 0 && <span className="block text-faint">{elsewhere === 1 ? "1 open in another folder" : `${elsewhere} open in other folders`}</span>}</span>
          <button onClick={() => begin(true)} className={quietButton}>New terminal</button></div>}
      </div>
    </div>
  );
}
