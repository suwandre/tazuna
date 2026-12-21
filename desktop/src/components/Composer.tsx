import { ArrowUp, Check, ChevronDown, FileText, FolderOpen, Gauge, GitBranch, LoaderCircle, MessageCircle, Paperclip, Plus, Shield, Square, Store, X, Zap } from "lucide-react";
import { Fragment, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { composed, quotePath, type Earlier, type ModelChoice, type Models, type Seller, type SendDraft, type View } from "../lib/tazuna";
import { short } from "../lib/fromView";
import { useCold } from "../lib/live";
import { useDialog } from "../lib/dialog";
import { IMAGE_FILE, capital, generated, keysOf, modelLabel, type Session } from "../lib/types";
import { Slot } from "../lib/slots";
import { toast } from "../lib/toast";
import { EffortMenu, Menu, ModelPicker, usePlace } from "./ModelPicker";
import { Parts, Sep } from "./Sep";
import { accentButton, quietButton } from "./Controls";

/** What the controls under the message box get (the `composer.pills` spot's props): the session, the catalog and the
 * calls they make, and `attach` to put file paths into the box. */
/** Where a new conversation runs, before its first message: a chat or a project's folder (the box's first pill). */
export type Where = { label: string; folder: boolean; choices: { label: string; hint: string; path: string | null }[];
  /** the folder it runs in (null: a chat): which choice is it, by path (two projects can have one name) */
  path?: string | null;
  pick: (path: string | null) => void; pickFolder: () => void;
  /** a new conversation in a worktree of the project chosen (the palette's action, under the project: design review 14) */
  worktree?: () => void };

export type ComposerBag = {
  readOnly?: boolean;
  where?: Where;
  /** a plain chat (no project): the model alone; its permission pill shows too (its hand-offs ask) */
  chat?: boolean;
  session: Session; busy?: boolean; sendBlocked?: boolean; models?: Models | null; onModels?: () => void; onPickModel?: (c: ModelChoice) => void;
  onRefreshModelList?: (provider: string) => void; onModelServers?: () => void;
  /** a model whose provider has no key: Settings on that provider */
  onAddKey?: (provider: string) => void;
  onPickEffort?: (e: string) => void; onMode?: (mode: string) => void; onPickFiles?: () => Promise<string[]>; attach: (paths: string[]) => void;
  /** counts the `/model` (or `/effort`) asks: the model picker opens at each new one */
  picker?: number;
  /** the palette's "Try on several models…", the model picker's last row in a project (design review 14) */
  onBestOf?: () => void;
};

type Props = {
  /** An editable preview draft, never submitted or cleared by Send/Enter. */
  readOnly?: boolean;
  /** a permission question waits over the box: Shift+Tab goes to its buttons, not to the next mode (keys typed in the box
   * never answer it, design review 13) */
  asking?: boolean;
  session: Session; threadCost: number; busy?: boolean;
  /** your Stop went and the reply has not ended yet: Stop says so (a click again stops it at once) */
  stopping?: boolean; sendBlocked?: boolean; onSend?: (text: string, draft: SendDraft) => void; onStop?: () => void;
  /** ⌘↩ during a reply: stop it and send this message at once, instead of after it */
  onSendNow?: (text: string, draft: SendDraft) => void;
  /** Claude's cache (the view's `cache`): once cold, the placeholder says what the next message re-reads, as the terminal's */
  cache?: View["cache"];
  /** a new conversation: where it runs (a chat or a project), changed from the box */
  where?: Where;
  /** a plain chat (no project) */
  chat?: boolean;
  /** the model catalog (null until asked for); onModels asks for it when the picker opens */
  models?: Models | null; onModels?: () => void; onPickModel?: (c: ModelChoice) => void; onPickEffort?: (e: string) => void;
  onRefreshModelList?: (provider: string) => void; onModelServers?: () => void;
  onAddKey?: (provider: string) => void; onMode?: (mode: string) => void;
  /** a pasted image saved as a file: its path (Cmd-V of a screenshot or of an image copied in Finder) */
  onPasteImage?: (f: File) => Promise<string>;
  onPasteClipboardImage?: () => Promise<string | null>;
  /** files to attach (the native picker); dropped files and native drag hover state come through onDrop */
  onPickFiles?: () => Promise<string[]>;
  onDrop?: (cb: (paths: string[]) => void, onHover?: (over: boolean) => void) => Promise<() => void>;
  /** text put in the box from outside ("edit from here"): set whenever `n` changes; `append`: after what is there (the
   * messages a Stop took back) */
  draft?: SendDraft & { n: number; append?: boolean };
  /** shown above the box (the edit banner) */
  above?: React.ReactNode;
  /** shown under the box (where a message goes and what it costs) */
  below?: React.ReactNode;
  /** the conversation's numbers (Stats.tsx ConvNumbers), the box's own strip along its lower edge, or its top (`numbersTop`) */
  numbers?: React.ReactNode; numbersTop?: boolean;
  /** what `/` and `@` complete to in this conversation (the core's "complete": its commands with what each does, the
   * project's files); null until it answers. onComplete asks for it. */
  complete?: Completions | null; onComplete?: () => void;
  /** an attached image as a data URL, for its chip's thumbnail */
  onImage?: (path: string) => Promise<string>;
  /** where the box's text is kept (the conversation's id, or "new" before it has one, wherever it is to go): it comes back after a
   * restart, and goes along when the conversation gets its id */
  draftKey?: string;
  /** the window's own commands (`/mcp`, `/model`…): what each does, and what runs when one is taken or sent alone */
  commands?: Record<string, [about: string, run: () => void]>;
  onBestOf?: () => void;
  /** the project's earlier conversations, newest first, for `@`: one picked goes with the message as a summary (core
   * recap.rs); `ago` says when it was last used */
  earlier?: (Earlier & { ago: string })[];
};

export const DRAFT = "tazuna.draft.";
// drafts kept per place before desktop 0.1.142 ("new:<folder>", "new:chat"): the first one left becomes the one draft
try {
  if (typeof localStorage !== "undefined" && !localStorage.getItem(`${DRAFT}new`)) {
    const old = Object.keys(localStorage).find((k) => k.startsWith(`${DRAFT}new:`) && localStorage.getItem(k));
    if (old) { localStorage.setItem(`${DRAFT}new`, localStorage.getItem(old)!); localStorage.removeItem(old); }
  }
} catch { /* storage unavailable */ }
/** The window event that opens the box's model picker (once no reply runs): `window.dispatchEvent(new Event(PICK_MODEL))`. */
export const PICK_MODEL = "tazuna-pick-model";
const DRAFT_FILES = "tazuna.draft-files.";
const DRAFT_FROM = "tazuna.draft-from.";
const PROMPT_HISTORY = "tazuna.prompt-history";
const readHistory = (): string[] => { try { const v = JSON.parse(localStorage.getItem(PROMPT_HISTORY) ?? "[]"); return Array.isArray(v) ? v.filter((x) => typeof x === "string") : []; } catch { return []; } };
const pushHistory = (prompt: string) => {
  const t = prompt.trim();
  if (!t) return;
  const old = readHistory().filter((x) => x !== t);
  try { localStorage.setItem(PROMPT_HISTORY, JSON.stringify([...old.slice(-99), t])); } catch { /* ignore */ }
};
export const draftFiles = (key: string): string[] => { try { return JSON.parse(localStorage.getItem(DRAFT_FILES + key) ?? "[]"); } catch { return []; } };
export const saveDraftFiles = (key: string, files: string[]) => {
  if (files.length) localStorage.setItem(DRAFT_FILES + key, JSON.stringify(files)); else localStorage.removeItem(DRAFT_FILES + key);
};
const draftFrom = (key: string): Earlier | null => { try { const v = JSON.parse(localStorage.getItem(DRAFT_FROM + key) ?? "null"); return v?.id && v?.title ? v : null; } catch { return null; } };
export const saveDraftFrom = (key: string, from: Earlier | null) => {
  if (from) localStorage.setItem(DRAFT_FROM + key, JSON.stringify(from)); else localStorage.removeItem(DRAFT_FROM + key);
};

export type Completions = { commands: [string, string][]; files: string[] };
// the window's own commands, there before (and without) the core's list
const OWN: [string, string][] = [["/create", "Make a command, skill, tool, panel or plugin"], ["/agent", "Send to the coding agent, past the chat router"]];
const IMAGE = IMAGE_FILE;
/** `earlier`: an earlier conversation, taken as the message's chip (its `@` word goes) */
type Pick = { text: string; label: string; about: string; earlier?: Earlier };
const CONVS = 5;

/** What the word at the caret completes to: commands when the box holds only `/…`, files for an `@…` word anywhere. As the
 * terminal ranks them (src/editor.rs): a name that starts with the typed text first, then one that holds it. */
export function completions(text: string, caret: number, c: Completions | null | undefined, extra: [string, string][] = [], convs: (Earlier & { ago: string })[] = []): { from: number; items: Pick[] } | null {
  const head = text.slice(0, caret);
  const slash = /^\/(\S*)$/.exec(head);
  if (slash) {
    const mine = [...OWN, ...extra], q = slash[1].toLowerCase(), all = [...mine, ...(c?.commands ?? []).filter(([n]) => !mine.some(([o]) => o === n))];
    const hit = (start: boolean) => all.filter(([n]) => { const i = n.slice(1).toLowerCase().indexOf(q); return start ? i === 0 : i > 0; });
    return { from: 0, items: [...hit(true), ...hit(false)].slice(0, 40).map(([n, about]) => ({ text: `${n} `, label: n, about })) };
  }
  const at = /(?:^|\s)@(\S*)$/.exec(head);
  if (!at || (!c?.files.length && !convs.length)) return null;
  const q = at[1].toLowerCase(), name = (f: string) => f.slice(f.lastIndexOf("/") + 1);
  // build output and caches only when the typed text names them (".pyc", "dist/"): a .pyc beside core.py is never the file meant
  const ranked = (c?.files ?? []).filter((f) => !generated(f) || generated(q)).map((f) => { const l = f.toLowerCase(); return [l.startsWith(q) || name(l).startsWith(q) ? 0 : l.includes(q) ? 1 : 2, f] as const; })
    .filter(([r]) => r < 2).sort((a, b) => a[0] - b[0] || a[1].length - b[1].length).slice(0, 8);
  // the project's earlier conversations after the files, by any word of their title (the latest first): `@login` finds "fix the login"
  const talks = convs.filter((e) => !q || e.title.toLowerCase().includes(q)).slice(0, CONVS);
  return { from: caret - at[1].length - 1, items: [...ranked.map(([, f]) => ({ text: `@${quotePath(f)} `, label: name(f), about: f.slice(0, f.length - name(f).length) })),
    ...talks.map((e) => ({ text: "", label: e.title, about: `conversation, ${e.ago}`, earlier: { id: e.id, title: e.title } }))] };
}

// the permission modes in tazuna's words, in the order shift-tab steps through them (as in the terminal); full last, a
// choice made on purpose. Six words at most each (design review 14)
export const MODES: [string, string][] = [
  ["auto", "asks before risky commands"],
  // what the core asks about in ask (engine.rs `asks`): reads run (review 17: "every step" promised more)
  ["ask", "asks before commands, edits, web"],
  ["edits", "edits freely, asks for commands"],
  ["review", "a second model approves commands"],
  ["plan", "reads only, no edits"],
  ["full", "never asks"],
];

// one line always (a narrow window wrapped "Opus 5.5" onto two), and readable while a reply runs (faded, they read as broken).
// No fill: a hairline on hover and focus (`tz-pill`, styles.css; design review 14, S2 of mockups/v12.html)
const pill = "tz-pill inline-flex flex-none items-center gap-1.5 whitespace-nowrap rounded-full border border-transparent px-2 py-[3px] text-[12px] text-ink-2 enabled:hover:bg-transparent enabled:hover:text-ink disabled:cursor-default disabled:text-muted";

export function Composer({ session, where, chat, busy, stopping, sendBlocked, onSend, onSendNow, onStop, cache, models, onModels, onRefreshModelList, onModelServers, onPickModel, onPickEffort, onAddKey, onMode, onPickFiles, onPasteImage, onPasteClipboardImage, onDrop, draft, above, below, numbers, numbersTop, draftKey, complete, onComplete, onImage, onBestOf, earlier, commands = {}, readOnly = false, asking = false }: Props) {
  const [text, setText] = useState(() => (draftKey && localStorage.getItem(DRAFT + draftKey)) || "");
  // attachments are chips over the text, with a thumbnail for an image (until desktop 0.1.87 their paths were typed into
  // the message, and a screenshot was a line of path)
  const [files, setFiles] = useState<string[]>(() => draftKey ? draftFiles(draftKey) : []);
  // the earlier conversation the message continues from (`@`, "Continue from…"): a chip over the text (persisted with draft)
  const [from, setFrom] = useState<Earlier | null>(() => draftKey ? draftFrom(draftKey) : null);
  // visual drag-over affordance when files are dragged over the composer
  const [dragging, setDragging] = useState(false);
  const dragDepth = useRef(0);
  // ↑/↓ prompt history recall (review 24, S2: matches CLI Editor's history browsing)
  const histIdx = useRef<number | null>(null), savedDraft = useRef("");
  // the menu over the box for the `/` or `@` word at the caret; Esc shuts it until the text changes
  const [caret, setCaret] = useState(text.length), [sel, setSel] = useState(0), [shut, setShut] = useState(false);
  // the box's own: `/model` and `/effort` open the model pill's picker (the effort levels are at its top)
  const [picker, setPicker] = useState(0);
  const ask = () => setPicker((n) => n + 1);
  // "Choose another model" from a refused send or a call being tried again (App, the transcript): the same picker
  useEffect(() => { window.addEventListener(PICK_MODEL, ask); return () => window.removeEventListener(PICK_MODEL, ask); }, []);
  const mine: Record<string, [string, () => void]> = onPickModel ? { model: ["Pick the model and its effort", ask], effort: ["The model's effort level", ask], ...commands } : commands;
  const extra = useMemo(() => Object.entries(mine).map(([n, [about]]) => [`/${n}`, about] as [string, string]), [commands, !!onPickModel]);
  const found = useMemo(() => (shut || readOnly ? null : completions(text, caret, complete, extra, earlier)), [text, caret, complete, shut, extra, readOnly, earlier]);
  // show explicit "No command/file matches" when a `/` or `@` token has zero matches (matching CLI)
  const tokenWord = useMemo(() => {
    const head = text.slice(0, caret);
    return /^(\/\S+)$/.exec(head)?.[1] ?? /(?:^|\s)(@\S+)$/.exec(head)?.[1] ?? null;
  }, [text, caret]);
  const menu = found?.items.length ? found : (!shut && !readOnly && found && tokenWord && tokenWord.length > 1 ? { from: found.from, items: [] as Pick[], empty: tokenWord } : null);
  useEffect(() => { setSel(0); }, [menu?.items.length, menu?.from]);
  const asked = useRef(false);
  // asked for at the first `/` or `@` of each message: a conversation's commands are known once its first turn ran
  useEffect(() => { if (!text) asked.current = false; else if (!asked.current && /(^\/|(^|\s)@)/.test(text)) { asked.current = true; onComplete?.(); } }, [text]);
  // a window command runs when taken: it opens a panel, and has nothing to type after it
  const run = (cmd: string) => { const name = cmd.startsWith("/") ? cmd.slice(1) : ""; if (!Object.hasOwn(mine, name)) return false; setText(""); mine[name][1](); return true; };
  // WebKit merges insertText with the preceding typing run, undoing the whole draft.
  // Treat a completion (including a conversation chip) as one reversible edit instead.
  const completion = useRef<{ before: string; after: string; caret: number; end: number; from: Earlier | null; next: Earlier | null; undone: boolean } | null>(null);
  const take = (p: Pick) => {
    const el = box.current;
    if (!el || !menu) return;
    const action = p.label.startsWith("/") && !p.earlier ? mine[p.label.slice(1)]?.[1] : undefined;
    const tail = text.slice(caret).match(/^\S+/)?.[0] ?? "";
    const end = !p.earlier && p.text.trimEnd().endsWith(tail) ? caret + tail.length : caret;
    const insert = action ? "" : /\s/.test(text[end] ?? "") ? p.text.trimEnd() : p.text;
    const after = text.slice(0, menu.from) + insert + text.slice(end), at = menu.from + insert.length;
    const next = p.earlier ?? from;
    completion.current = { before: text, after, caret, end: at, from, next, undone: false };
    setText(after); setCaret(at); setShut(true); setFrom(next);
    requestAnimationFrame(() => el.setSelectionRange(at, at));
    action?.();
  };
  const box = useRef<HTMLTextAreaElement>(null);
  // the box grows with what is typed, up to 40% of the window, then scrolls (it was one line, and earlier lines went out
  // of sight); at the window's bottom it grows upwards
  // measured on a copy out of the layout (`mirror`): setting the box itself to "auto" to measure it shrank it to one line
  // for a moment, the conversation above grew, the browser pulled its scroll back a line, and the next key pinned it to
  // the bottom again, so the text above jumped up and down with each key (the user's recording, 2026-11-24)
  const mirror = useRef<HTMLTextAreaElement>(null);
  const resize = useCallback(() => {
    const el = box.current, m = mirror.current;
    if (!el || !m) return;
    m.style.width = `${el.clientWidth}px`;
    m.value = el.value;
    const h = `${Math.min(m.scrollHeight, Math.round(window.innerHeight * 0.4))}px`;
    if (el.style.height !== h) el.style.height = h;
  }, []);
  useLayoutEffect(resize, [text, resize]);
  useEffect(() => {
    const container = box.current?.parentElement;
    if (!container) return;
    // Wrapping also changes without an edit: resizing the window or docking the work rail. Only react to width,
    // not height, so growing the textarea cannot trigger an observer loop.
    let width = 0;
    let frame = 0;
    const observer = new ResizeObserver(([entry]) => {
      if (entry.contentRect.width === width) return;
      width = entry.contentRect.width;
      // Measurement changes the container's height; defer it until after observer delivery.
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(resize);
    });
    observer.observe(container);
    window.addEventListener("resize", resize);
    return () => { observer.disconnect(); cancelAnimationFrame(frame); window.removeEventListener("resize", resize); };
  }, [resize]);
  // draft recovery: what is in the box is saved as it changes, under the conversation's key
  const savedAt = useRef(draftKey);
  useEffect(() => {
    if (!draftKey) return;
    if (savedAt.current && savedAt.current !== draftKey) {
      localStorage.removeItem(DRAFT + savedAt.current);
      saveDraftFiles(savedAt.current, []);
      saveDraftFrom(savedAt.current, null);
    }
    savedAt.current = draftKey;
    if (text) localStorage.setItem(DRAFT + draftKey, text); else localStorage.removeItem(DRAFT + draftKey);
    saveDraftFiles(draftKey, files);
    saveDraftFrom(draftKey, from);
  }, [text, files, from, draftKey]);
  // a draft from outside applies when it is new (not again when the box of another conversation mounts)
  const seen = useRef(draft?.n);
  useEffect(() => {
    if (draft && draft.n !== seen.current) {
      seen.current = draft.n;
      completion.current = null;
      // appended words the box already ends with (kept under its key for a box that mounts later) are not added again
      if (draft.text || !draft.append) setText((t) => (draft.append && t.trim() ? (t.trimEnd().endsWith(draft.text.trimEnd()) ? t : `${t.trimEnd()}\n\n${draft.text}`) : draft.text));
      if (draft.files) setFiles((f) => [...new Set([...f, ...draft.files!])]);
      if (draft.earlier) setFrom(draft.earlier);
      box.current?.focus();
    }
  }, [draft?.n]);
  const attach = (paths: string[]) => paths.length && setFiles((f) => [...new Set([...f, ...paths])]);
  const [pasting, setPasting] = useState(0);
  const paste = async (image: Promise<string | null>) => {
    setPasting((n) => n + 1);
    try { const path = await image; if (path) attach([path]); }
    catch { toast("Could not attach the image. Try choosing the file instead.", { kind: "error" }); }
    finally { setPasting((n) => n - 1); }
  };
  useEffect(() => {
    if (!onDrop) return;
    const off = onDrop(attach, setDragging);
    return () => { off.then((f) => f()); };
  }, [onDrop]);
  const nextMode = useCallback(() => { const i = MODES.findIndex(([m]) => m === session.mode); onMode?.(MODES[(i + 1) % MODES.length][0]); }, [session.mode, onMode]);
  // ⌘⇧M (Ctrl+Shift+M) cycles permission mode consistently regardless of where the numbers strip sits
  useEffect(() => {
    if (readOnly || !onMode || asking) return;
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.shiftKey && !e.altKey && e.key.toLowerCase() === "m") {
        if (document.querySelector("[role=dialog]:not(.tz-out), [role=alertdialog]:not(.tz-out)")) return;
        e.preventDefault(); nextMode();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [readOnly, onMode, asking, nextMode]);
  const bag: ComposerBag = { readOnly, where, chat, session, busy, sendBlocked, models, onModels, onRefreshModelList, onModelServers, onPickModel, onPickEffort, onAddKey, onMode, onPickFiles, attach: (p) => { attach(p); }, picker, onBestOf };
  // a message sent during a reply waits behind it (the core queues it, as the terminal does)
  // attachments go in the message as paths after its text (quoted when they hold a space): the core sends images as images
  // one that continues from an earlier conversation goes as it is sent, never held in the window behind a reply (the hold
  // keeps words alone)
  const send = (now = false) => {
    if (readOnly || pasting || (!files.length && !from && run(text.trim())) || sendBlocked || (from && busy)) return;
    const t = composed({ text, files });
    if (!t) return;
    if (text.trim()) pushHistory(text);
    completion.current = null;
    histIdx.current = null;
    (now && onSendNow && !from ? onSendNow : onSend)?.(t, { text, files, ...(from ? { earlier: from } : {}) }); setText(""); setFiles([]); setFrom(null);
  };
  const ready = !readOnly && !pasting && !sendBlocked && (!!text.trim() || files.length > 0) && !(from && busy);
  const cold = useCold(cache);
  return (
    <footer className="px-7 pb-[22px] pt-2.5">
      <div className="mx-auto max-w-[700px]"><Slot name="composer.dock" props={{}} /></div>
      {above}
      <div data-composer
        onDragEnter={(e) => { if (readOnly || !e.dataTransfer?.types.includes("Files")) return; dragDepth.current++; setDragging(true); }}
        onDragOver={(e) => { if (readOnly || !e.dataTransfer?.types.includes("Files")) return; e.preventDefault(); }}
        onDragLeave={() => { dragDepth.current = Math.max(0, dragDepth.current - 1); if (!dragDepth.current) setDragging(false); }}
        onDrop={() => { dragDepth.current = 0; setDragging(false); }}
        className="relative mx-auto max-w-[700px] rounded-xl border border-line-strong bg-card py-2 pl-4 pr-3 pt-3 shadow-composer focus-within:border-accent">
        {dragging && (
          <div aria-hidden="true" className="pointer-events-none absolute inset-0 z-20 grid place-items-center rounded-xl border-[1.5px] border-dashed border-live bg-[color-mix(in_srgb,var(--live)_10%,var(--card))] text-[13px] font-medium text-live-ink backdrop-blur-[2px]">
            Drop files or images to attach
          </div>
        )}
        {/* the box's twin, for measuring its height (`resize`): out of the layout, never seen or read */}
        <textarea ref={mirror} aria-hidden="true" tabIndex={-1} readOnly rows={1}
          className="pointer-events-none invisible absolute left-0 top-0 h-0 resize-none overflow-hidden pb-3 pt-0.5" />
        {numbersTop && numbers}
        {pasting > 0 && <div role="status" className="mb-2 flex items-center gap-2 text-[12px] text-muted"><LoaderCircle size={13} className="animate-spin" />Attaching {pasting === 1 ? "image" : `${pasting} images`}…</div>}
        {menu && <div className="relative -ml-4 -mr-3"><CompleteMenu items={menu.items} empty={"empty" in menu ? menu.empty : undefined} sel={sel} onHover={setSel} onPick={take} /></div>}
        {from && (
          <div className="mb-2 flex">
            <span title="A summary of it goes in front of your message, once; the message shows what was sent" className="inline-flex max-w-full items-center gap-1.5 rounded-lg border border-line bg-field py-1 pl-2 pr-1 text-[12px] text-ink-2">
              <MessageCircle size={13} strokeWidth={1.5} className="flex-none text-muted" />
              <span className="truncate">Continues from “{from.title}”</span>
              {busy && <span className="flex flex-none items-center text-faint"><Sep />Send when this reply ends</span>}
              <button onClick={() => { setFrom(null); box.current?.focus(); }} aria-label={`Don't continue from “${from.title}”`} className="grid size-6 flex-none place-items-center rounded text-faint hover:text-ink"><X size={13} strokeWidth={1.5} /></button>
            </span>
          </div>
        )}
        {files.length > 0 && (
          <div role="group" aria-label={`${files.length} attachments`} className="mb-2 flex max-h-[min(18vh,138px)] flex-wrap gap-1.5 overflow-auto py-1">
            {files.map((f) => <Chip key={f} path={f} onImage={onImage} onRemove={() => setFiles((all) => all.filter((x) => x !== f))} />)}
          </div>
        )}
        <textarea ref={box} rows={1} autoFocus aria-label={readOnly ? "Demo draft" : "Message"} aria-describedby={readOnly ? "demo-draft-help" : undefined} value={text} onChange={(e) => { completion.current = null; histIdx.current = null; setText(e.target.value); setCaret(e.target.selectionStart); setShut(false); }}
          onSelect={(e) => setCaret(e.currentTarget.selectionStart)} aria-autocomplete="list" aria-controls={menu ? "tz-complete" : undefined} aria-activedescendant={menu?.items[sel] ? `tz-option-${sel}` : undefined}
          // Cmd-V of an image: an attachment, as a picked or dropped one (until desktop 0.1.114 the paste went nowhere).
          // A file copied in Finder brings its name as text too: the image alone goes in
          onPaste={(e) => {
            if (readOnly || !onPasteImage) return;
            const { files, types } = e.clipboardData;
            const images = [...files].filter((f) => f.type.startsWith("image/"));
            if (images.length) {
              e.preventDefault();
              for (const image of images) void paste(onPasteImage(image));
            } else if (!files.length && !types.length && onPasteClipboardImage) {
              void paste(onPasteClipboardImage());
            }
          }}
          onKeyDown={(e) => {
            if (readOnly) return;
            if (e.nativeEvent.isComposing || e.keyCode === 229) return;
            const step = completion.current;
            if (step && (e.metaKey || e.ctrlKey) && !e.altKey && e.key.toLowerCase() === "z" && e.shiftKey === step.undone
              && text === (step.undone ? step.before : step.after) && from === (step.undone ? step.from : step.next)) {
              e.preventDefault();
              step.undone = !step.undone;
              const at = step.undone ? step.caret : step.end;
              setText(step.undone ? step.before : step.after); setFrom(step.undone ? step.from : step.next);
              setCaret(at); setShut(true);
              requestAnimationFrame(() => box.current?.setSelectionRange(at, at));
              return;
            }
            if (menu && !e.shiftKey) {
              const n = menu.items.length;
              if (n > 0 && (e.key === "ArrowDown" || e.key === "ArrowUp")) { e.preventDefault(); setSel((i) => (i + (e.key === "ArrowDown" ? 1 : n - 1)) % n); return; }
              if (n > 0 && (e.key === "Enter" || (e.key === "Tab" && !e.shiftKey))) { e.preventDefault(); take(menu.items[sel] ?? menu.items[0]); return; }
              if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); setShut(true); return; }
            }
            // ↑/↓ recalls previous sent prompts only when on the first/last line (review 24 S2 + review 25 D4:
            // never wipe a recalled multi-line prompt when pressing ↓ to move to line 2)
            if (!menu && !e.shiftKey && !e.metaKey && !e.ctrlKey && !e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
              const ta = e.currentTarget, ss = ta.selectionStart, se = ta.selectionEnd;
              const collapsed = ss === se;
              const onFirstLine = collapsed && !text.slice(0, ss).includes("\n");
              const onLastLine = collapsed && !text.slice(se).includes("\n");
              const hist = readHistory();
              if (e.key === "ArrowUp" && hist.length && onFirstLine && (text === "" || histIdx.current != null)) {
                e.preventDefault();
                if (histIdx.current == null) { savedDraft.current = text; histIdx.current = hist.length - 1; }
                else if (histIdx.current > 0) histIdx.current--;
                const next = hist[histIdx.current];
                setText(next); setCaret(next.length);
                requestAnimationFrame(() => ta.setSelectionRange(next.length, next.length));
                return;
              }
              if (e.key === "ArrowDown" && histIdx.current != null && onLastLine && ss === text.length) {
                e.preventDefault();
                if (histIdx.current + 1 < hist.length) {
                  histIdx.current++;
                  const next = hist[histIdx.current];
                  setText(next); setCaret(next.length);
                  requestAnimationFrame(() => ta.setSelectionRange(next.length, next.length));
                } else {
                  histIdx.current = null;
                  const back = savedDraft.current;
                  setText(back); setCaret(back.length);
                  requestAnimationFrame(() => ta.setSelectionRange(back.length, back.length));
                }
                return;
              }
            }
            // Shift+Tab: to a question's buttons when one asks, else normal reverse keyboard navigation (⌘⇧M cycles mode)
            if (e.key === "Tab" && e.shiftKey && asking) { e.preventDefault(); [...document.querySelectorAll<HTMLButtonElement>("[data-asking] button:not(:disabled)")].pop()?.focus(); }
            if (e.key === "Escape" && busy && !document.querySelector("[role=dialog]:not(.tz-out), [role=menu], .tz-pop:not(.tz-out)")) onStop?.();
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); send(busy && (e.metaKey || e.ctrlKey)); } }}
          placeholder={readOnly ? "Try writing here. Nothing will be sent." : busy ? `Type your next message: it goes after this reply. ${keysOf("⌘↵")} sends it now`
            : cold && cache?.rebuild ? `Cache cold: the next message re-reads ${short(cache.rebuild)} tokens` : earlier?.length ? "/ for commands, @ for files and earlier conversations" : "/ for commands, @ for files"} className="max-h-[40vh] w-full resize-none overflow-y-auto bg-transparent pb-3 pt-0.5 text-ink outline-none placeholder:text-faint" />
        {/* a container: the mode pill says more where the row has room (design review 13, D4) */}
        <div className="tz-pills @container flex items-center gap-1.5">
          <Slot name="composer.pills" props={{ composer: bag }} />
          <span className="flex-1" />
          {/* Stop stays while a draft waits to go after the reply (review 17: typing hid it, Esc alone was left), and the
              focus stays in the box once it is gone (review 18: it fell to the page) */}
          {busy && <button onClick={() => { onStop?.(); box.current?.focus(); }} aria-label={stopping ? "Stopping" : "Stop"} title={stopping ? "Stopping… (click again to stop it at once)" : "Stop (Esc)"}
            className="grid size-[30px] flex-none place-items-center rounded-full bg-ink text-canvas">
            {stopping ? <LoaderCircle size={14} strokeWidth={2} className="animate-spin" /> : <Square size={12} strokeWidth={2} fill="currentColor" />}</button>}
          {busy && !ready ? null
            // solid only when there is something to send (a faded accent read as broken)
            : <button onClick={() => send()} aria-label="Send" title={readOnly ? "Read-only demo — no agent connected" : busy ? `Send after this reply (Enter; ${keysOf("⌘↵")} sends now)` : "Send (Enter)"} disabled={!ready}
                className={`grid size-[30px] flex-none place-items-center rounded-full ${ready ? "bg-accent text-on-accent" : "border border-line bg-field text-faint"}`}><ArrowUp size={16} strokeWidth={1.75} /></button>}
        </div>
        {!numbersTop && numbers}
      </div>
      {readOnly && <p id="demo-draft-help" className="mx-auto mt-1.5 max-w-[700px] px-1 text-[11.5px] text-muted">Draft only. Copy it before leaving this page.</p>}
      {below && <div className="mx-auto mt-1.5 max-w-[700px] px-1">{below}</div>}
    </footer>
  );
}

/** A check of what the menu offers: `npx tsx -e 'import("./src/components/Composer.tsx").then(m => m.demo())'`. */
export function demo() {
  const c: Completions = { commands: [["/compact", "c"], ["/review", "r"], ["/security-review", "s"], ["/create", "core's own"]], files: ["src/retry.ts", "tests/retry.test.ts", "docs/policy.md", "src/entry.ts"] };
  const labels = (text: string, caret = text.length) => completions(text, caret, c)?.items.map((i) => i.label).join(",") ?? null;
  const want: [string, string | null][] = [["/", "/create,/agent,/compact,/review,/security-review"], ["/re", "/review,/create,/security-review"], ["/review now", null], ["see /re", null],
    ["why @ret", "retry.ts,retry.test.ts"], ["why @try", "retry.ts,entry.ts,retry.test.ts"], ["mail a@b.c", null], ["@zzz", ""], ["plain", null]];
  for (const [text, exp] of want) if (labels(text) !== exp) throw new Error(`completions(${text}): ${labels(text)}, wanted ${exp}`);
  if (completions("why @ret", 8, null) !== null || labels("/", 1) === null) throw new Error("completions: no list yet");
  // the window's own commands after /create and /agent, one of the core's list with the same name only once
  const mine = completions("/", 1, { ...c, commands: [...c.commands, ["/mcp", "claude's"]] }, [["/mcp", "window"], ["/model", "window"]])!.items;
  if (mine.map((i) => i.label).join(",") !== "/create,/agent,/mcp,/model,/compact,/review,/security-review" || mine[2].about !== "window") throw new Error("completions: window commands");
  // earlier conversations after the files, by a word of their title; with no files listed yet, them alone
  const convs = [{ id: "s1", title: "fix the login", ago: "2d ago" }, { id: "s2", title: "Retry banner", ago: "1h ago" }];
  const both = completions("see @ret", 8, c, [], convs)!.items;
  if (both.map((i) => i.label).join(",") !== "retry.ts,retry.test.ts,Retry banner" || both[2].earlier?.id !== "s2" || both[2].text !== "") throw new Error("completions: conversations after files");
  if (completions("@log", 4, null, [], convs)?.items.map((i) => i.label).join(",") !== "fix the login") throw new Error("completions: conversations alone");
  const at = completions("why @ret now", 8, c)!;
  if (at.from !== 4 || at.items[0].text !== "@src/retry.ts ") throw new Error("completions: what is taken");
  console.log("completions ok");
}

/** The `/` and `@` menu over the message box: the keyboard stays in the box (arrows, Enter or Tab to take, Esc to shut). */
function CompleteMenu({ items, empty, sel, onHover, onPick }: { items: Pick[]; empty?: string; sel: number; onHover: (i: number) => void; onPick: (p: Pick) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const place = usePlace(box, 300);
  return (
    <div ref={box} id="tz-complete" role="listbox" aria-label="Completions" style={place.style} onMouseDown={(e) => e.preventDefault()}
      className={`tz-pop absolute ${place.side} left-0 z-10 flex w-full flex-col overflow-hidden rounded-xl border border-line-strong bg-card`}>
      {items.length === 0 && empty ? (
        <div role="status" className="flex items-center gap-3 px-3.5 py-2.5 text-[12.5px] text-faint">
          <span className="min-w-0 flex-1 truncate" title={empty}>No {empty.startsWith("/") ? "command" : "file or conversation"} matches <span className="font-mono text-ink-2">{empty}</span></span>
          <span className="flex-none text-[11.5px]">Esc to dismiss</span>
        </div>
      ) : <>
        <div className="overflow-y-auto py-1">
          {items.map((p, i) => (
            <button key={`${p.text}\n${p.earlier?.id ?? ""}`} role="option" aria-selected={i === sel} tabIndex={-1} ref={i === sel ? (el) => el?.scrollIntoView({ block: "nearest" }) : undefined}
              onMouseEnter={() => onHover(i)} onClick={() => onPick(p)}
              title={`${p.label} — ${p.about}`} id={`tz-option-${i}`}
              className={`flex w-full items-baseline gap-2.5 px-3.5 py-1.5 text-left ${i === sel ? "bg-selected shadow-[inset_2px_0_var(--accent)]" : ""}`}>
              <span className="max-w-[65%] truncate font-mono text-[12.5px] text-ink">{p.label}</span>
              <span className="min-w-0 flex-1 truncate text-[12px] text-faint">{p.about}</span>
            </button>
          ))}
        </div>
        <div className="flex gap-3 border-t border-line-soft px-3.5 py-1.5 text-[11.5px] text-faint"><span>↑↓ move</span><span>Tab or ↵ accept</span><span>Shift+↵ new line</span><span className="ml-auto">Esc close</span></div>
      </>}
    </div>
  );
}

/** Shared focus-trapped image preview lightbox used by both Composer attachment chips and Transcript attachments (review 25, P2). */
export function ImageLightbox({ src, name, path, dim, onRemove, onClose }: {
  src: string; name: string; path: string; dim?: [number, number] | null; onRemove?: () => void; onClose: () => void;
}) {
  const dialog = useDialog();
  const [size, setSize] = useState<[number, number] | null>(dim ?? null);
  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onClose(); } };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, [onClose]);
  return createPortal(
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-50 grid place-items-center bg-scrim p-8">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label={name} tabIndex={-1} onMouseDown={(e) => e.stopPropagation()}
        className="tz-dialog flex max-h-[90vh] max-w-[min(860px,calc(100vw-4rem))] flex-col overflow-hidden rounded-xl border border-line-strong bg-main">
        <div className="flex items-center gap-2 border-b border-line-soft px-4 py-2.5 text-[12.5px]">
          <span className="min-w-0 flex-1 truncate font-mono text-ink" title={path}>{name}</span>
          {size && <span className="flex-none text-[11.5px] tabular-nums text-faint">{size[0]} × {size[1]}</span>}
          <button type="button" onClick={onClose} aria-label="Close" title="Close (Esc)" className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
        </div>
        <div className="flex min-h-0 flex-1 items-center justify-center overflow-auto bg-desk p-4">
          <img src={src} alt={name} onLoad={(e) => setSize([e.currentTarget.naturalWidth, e.currentTarget.naturalHeight])} className="max-h-[70vh] max-w-full rounded-md object-contain shadow-[var(--shadow-pop)]" />
        </div>
        <div className="flex items-center justify-between gap-2 border-t border-line-soft px-4 py-2.5">
          {onRemove ? <button type="button" onClick={() => { onClose(); onRemove(); }} className={`${quietButton} text-bad!`}>Remove attachment</button> : <span className="truncate font-mono text-[11.5px] text-faint">{path}</span>}
          <button type="button" autoFocus onClick={onClose} className={accentButton}>Done</button>
        </div>
      </div>
    </div>, document.body);
}

/** An attachment: its name, a clickable thumbnail that opens a preview lightbox when it is an image, and a way to take it off. */
function Chip({ path, onImage, onRemove }: { path: string; onImage?: (path: string) => Promise<string>; onRemove: () => void }) {
  const [src, setSrc] = useState<string>();
  const [dim, setDim] = useState<[number, number] | null>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => { if (IMAGE.test(path)) onImage?.(path).then(setSrc).catch(() => {}); }, [path]);
  const name = path.slice(Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1);
  return (
    <>
      <span title={src ? `${name}: click to preview` : path} className="inline-flex max-w-[260px] items-center gap-1 rounded-lg border border-line bg-field py-1 pl-1 pr-1 text-[12px] text-ink-2">
        {src ? (
          <button type="button" onClick={() => setOpen(true)} aria-label={`Preview ${name}`}
            className="flex min-w-0 flex-1 items-center gap-1.5 rounded-md pr-1 text-left hover:text-ink">
            <img src={src} alt={name} onLoad={(e) => setDim([e.currentTarget.naturalWidth, e.currentTarget.naturalHeight])} className="size-7 flex-none rounded-md object-cover" />
            <span className="min-w-0 flex-1">
              <span className="block truncate text-ink-2">{name}</span>
              {dim && <span className="block text-[10.5px] tabular-nums text-faint">{dim[0]} × {dim[1]}</span>}
            </span>
          </button>
        ) : (
          <span className="flex min-w-0 flex-1 items-center gap-1.5 pr-1">
            <span className="grid size-7 flex-none place-items-center rounded-md bg-card text-muted"><FileText size={14} strokeWidth={1.5} /></span>
            <span className="truncate">{name}</span>
          </span>
        )}
        <button type="button" onClick={onRemove} aria-label={`Remove ${name}`} title="Remove" className="grid size-6 flex-none place-items-center rounded text-faint hover:bg-hover hover:text-ink"><X size={13} strokeWidth={1.5} /></button>
      </span>
      {open && src && <ImageLightbox src={src} name={name} path={path} dim={dim} onRemove={onRemove} onClose={() => setOpen(false)} />}
    </>
  );
}

// tazuna's own controls under the message box, registered in the composer.pills spot (src/builtins.tsx)

/** A new conversation's place: a chat, or one of the projects (its own conversation there), or a folder to open. */
export function WherePill({ composer: c }: { composer: ComposerBag }) {
  const [open, setOpen] = useState(false);
  const w = c.where;
  if (!w) return null;
  const here = (ch: Where["choices"][number]) => (w.path !== undefined ? ch.path === w.path : ch.label === w.label);
  return (
    <span className="relative">
      <button onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} title="Where it runs: a chat, or a project's folder"
        className={pill}>
        {w.folder ? <FolderOpen size={14} strokeWidth={1.5} /> : <MessageCircle size={14} strokeWidth={1.5} />}<span className="truncate" title={w.label}>{w.label}</span><ChevronDown size={13} strokeWidth={1.5} className="text-faint" />
      </button>
      {open && (
        // downward: on the start screen the box sits under the heading, which an upward menu covered
        <Menu onClose={() => setOpen(false)} width={280}>
          {w.choices.map((ch) => (
            <Fragment key={ch.path ?? "chat"}>
            <button role="menuitemradio" aria-checked={here(ch)} onClick={() => { setOpen(false); w.pick(ch.path); }} title={ch.hint} className="flex w-full items-center gap-2 px-3 py-[6px] text-left hover:bg-hover">
              <span className="w-3.5 flex-none text-accent">{here(ch) && <Check size={14} strokeWidth={1.75} />}</span>
              <span className="min-w-0 flex-1"><span className="block truncate text-ink">{ch.label}</span><span className="block truncate text-[11.5px] text-faint">{ch.hint}</span></span>
            </button>
            {/* under the project it runs in: the same project, on a branch and folder of its own */}
            {w.folder && w.worktree && here(ch) && ch.path && (
              <button role="menuitem" onClick={() => { setOpen(false); w.worktree!(); }} title="A branch and folder of its own" className="flex w-full items-center gap-2 py-[5px] pl-[34px] pr-3 text-left text-[12.5px] text-ink-2 hover:bg-hover">
                <GitBranch size={13} strokeWidth={1.5} className="flex-none text-muted" />New conversation in a worktree</button>
            )}
            </Fragment>
          ))}
          <button role="menuitem" onClick={() => { setOpen(false); w.pickFolder(); }} className="flex w-full items-center gap-2 border-t border-line-soft px-3 py-[6px] text-left text-ink hover:bg-hover">
            <span className="w-3.5 flex-none text-muted"><Plus size={14} strokeWidth={1.5} /></span>Open a folder…</button>
        </Menu>
      )}
    </span>
  );
}

export function ModePill({ composer: c }: { composer: ComposerBag }) {
  const [open, setOpen] = useState(false), full = c.session.mode === "full";
  // in a plain chat too: a question it hands to the agent asks for each command (in every mode but full), and a chat in
  // the home folder, not a repo, starts in ask; hidden there, 17 questions came with no way to see or change the mode
  // (the user, 2026-11-24)
  return (
    <span className="relative">
      {/* full never asks: warn-tinted, its shield filled and its words saying so where the row has room, so it is never on
          unnoticed; plan, which only reads, in the live ai-iro (design review 13, D4 of mockups/v10.html; styles.css) */}
      <button disabled={!c.onMode} onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} title={c.readOnly ? "Permission mode — available in the desktop app" : `Permission mode (${keysOf("⌘⇧M")})`}
        className={`${pill} ${full ? "tz-mode-full" : c.session.mode === "plan" ? "tz-mode-plan" : ""}`}>
        <Shield size={14} strokeWidth={1.5} fill={full ? "currentColor" : "none"} />
        <span>{capital(c.session.mode)}{full && <span className="hidden @min-[520px]:inline">, never asks</span>}</span><ChevronDown size={13} strokeWidth={1.5} className={full ? undefined : "text-faint"} />
      </button>
      {open && (
        <Menu onClose={() => setOpen(false)} width={320}>
          {MODES.map(([m, about]) => (
            <button key={m} role="menuitemradio" aria-checked={m === c.session.mode} onClick={() => { setOpen(false); c.onMode?.(m); }} className="flex w-full items-start gap-2 px-3 py-[6px] text-left hover:bg-hover">
              <span className="mt-0.5 w-3.5 flex-none text-accent">{m === c.session.mode && <Check size={14} strokeWidth={1.75} />}</span>
              <span><span className="block text-ink">{capital(m)}</span><span className="block text-[11.5px] text-faint">{about}</span></span>
            </button>
          ))}
        </Menu>
      )}
    </span>
  );
}

/** The model and its effort in one pill ("Opus 5.5 · high"), both chosen in its picker: the effort levels at the top. */
export function ModelPill({ composer: c }: { composer: ComposerBag }) {
  const [open, setOpen] = useState(false);
  const current = c.models?.choices.find((m) => m.current);
  const effort = current?.model_server && !current.efforts?.includes(c.session.effort ?? "")
    ? current.effort ?? "" : c.session.effort;
  const toggle = () => { c.onModels?.(); setOpen(!open); };
  // each ask once, when no reply runs: Change model stops the reply first, and the picker opens as it ends
  const answered = useRef(0);
  useEffect(() => { if (c.picker && c.picker !== answered.current && !c.busy && c.onPickModel) { answered.current = c.picker; c.onModels?.(); setOpen(true); } }, [c.picker, c.busy]);
  return (
    <span className="relative">
      <button disabled={c.busy || !c.onPickModel} onClick={toggle} aria-haspopup="dialog" aria-expanded={open} title={c.readOnly ? "Model and effort — available in the desktop app" : "Model and effort"} className={pill}>
        <Zap size={14} strokeWidth={1.5} /><span className="min-w-0 truncate" title={current?.model ?? c.session.model}>{c.sendBlocked ? "Choose model" : modelLabel(current?.model ?? c.session.model)}</span>
        {!c.sendBlocked && effort && <span className="flex items-center text-faint"><Sep />{effort}</span>}
        <ChevronDown size={13} strokeWidth={1.5} className="text-faint" />
      </button>
      {open && <ModelPicker models={c.models ?? null} current={c.session.model} onClose={() => setOpen(false)} onPick={(m) => { setOpen(false); c.onPickModel?.(m);
          // back to the box: a model is picked to write to it (review 16: the focus stayed on the pill)
          requestAnimationFrame(() => document.querySelector<HTMLTextAreaElement>("footer textarea[aria-label=Message], textarea[aria-label=Message]")?.focus()); }}
        onKey={c.onAddKey && ((p) => { setOpen(false); c.onAddKey!(p); })} onBestOf={c.onBestOf && (() => { setOpen(false); c.onBestOf!(); })}
        onRefreshModelList={c.onRefreshModelList} onModelServers={c.onModelServers && (() => { setOpen(false); c.onModelServers!(); })}
        efforts={current?.efforts ?? []} effort={effort} onEffort={c.onPickEffort} />}
    </span>
  );
}

/** What Antseed says of a seller, in words: "97% success | 0.9 s first token | 41 tok/s | trust 81", and its health
 * where it is not healthy. */
const sellerSaid = (s: Seller) => [
  s.success != null && `${Math.round(s.success * 100)}% success`,
  s.first_token_ms != null && `${(s.first_token_ms / 1000).toFixed(1)} s first token`,
  s.tps != null && `${s.tps} tok/s`,
  s.trust != null && `trust ${s.trust}`,
  s.health && s.health !== "healthy" && s.health,
];

/** An Antseed model's seller: any (its gateway picks one a call, at that seller's price) or one pinned, as Antseed
 * Desktop's "Pin a seller". Shown only on an Antseed model; picking switches the model to the seller's id. */
export function SellerPill({ composer: c }: { composer: ComposerBag }) {
  const [open, setOpen] = useState(false);
  const current = c.models?.choices.find((m) => m.current);
  if (!current?.sellers?.length || c.sendBlocked) return null;
  const pick = (model: string) => { setOpen(false); c.onPickModel?.({ ...current, model }); };
  const radio = "flex w-full items-start gap-2 px-3 py-[6px] text-left hover:bg-hover";
  return (
    <span className="relative">
      <button disabled={c.busy || !c.onPickModel} onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} title="Antseed seller" className={pill}>
        <Store size={14} strokeWidth={1.5} /><span className="max-w-[12rem] truncate">{current.seller ?? "Any seller"}</span><ChevronDown size={13} strokeWidth={1.5} className="text-faint" />
      </button>
      {open && (
        <Menu onClose={() => setOpen(false)} width={380}>
          <button role="menuitemradio" aria-checked={!current.seller} onClick={() => pick(current.model)} className={radio}>
            <span className="mt-0.5 w-3.5 flex-none text-accent">{!current.seller && <Check size={14} strokeWidth={1.75} />}</span>
            <span><span className="block text-ink">Any seller</span><span className="block text-[11.5px] text-faint">The gateway picks one a call, billed at that seller's price</span></span>
          </button>
          <div className="max-h-[50vh] overflow-y-auto border-t border-line-soft">
            {current.sellers.map((s) => (
              <button key={s.model} role="menuitemradio" aria-checked={s.name === current.seller} onClick={() => pick(s.model)} className={radio}>
                <span className="mt-0.5 w-3.5 flex-none text-accent">{s.name === current.seller && <Check size={14} strokeWidth={1.75} />}</span>
                <span className="min-w-0 flex-1">
                  <span className="flex gap-2"><span className="flex-1 truncate text-ink">{s.name}</span><span className="flex-none tabular-nums text-muted">{s.price}</span></span>
                  <Parts className="block text-[11.5px] text-faint" items={sellerSaid(s)} />
                </span>
              </button>
            ))}
          </div>
        </Menu>
      )}
    </span>
  );
}

export function EffortPill({ composer: c }: { composer: ComposerBag }) {
  const [open, setOpen] = useState(false);
  const efforts = c.models?.choices.find((m) => m.current)?.efforts ?? [];
  if (!c.session.effort) return null;
  return (
    <span className="relative">
      <button disabled={c.busy || !c.onPickEffort || efforts.length < 2} onClick={() => { c.onModels?.(); setOpen(!open); }} aria-haspopup="menu" aria-expanded={open} title="Effort" className={pill}>
        <Gauge size={14} strokeWidth={1.5} />{c.session.effort}
      </button>
      {open && <EffortMenu efforts={efforts} current={c.session.effort} onClose={() => setOpen(false)} onPick={(e) => { setOpen(false); c.onPickEffort?.(e); }} />}
    </span>
  );
}

export function AttachButton({ composer: c }: { composer: ComposerBag }) {
  return (
    <button disabled={!c.onPickFiles} onClick={() => c.onPickFiles?.().then(c.attach)} title={c.readOnly ? "Attachments — available in the desktop app" : "Attach files or images (or drop them on the window)"}
      className="rounded-full px-2 py-[3px] text-muted hover:bg-hover disabled:opacity-40"><Paperclip size={14} strokeWidth={1.5} /></button>
  );
}
