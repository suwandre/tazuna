import { ArrowUp, Check, ChevronDown, Clock, FileText, FolderOpen, Gauge, GitBranch, LoaderCircle, MessageCircle, MessageCircleOff, Paperclip, Plus, Shield, Square, SquareMousePointer, Store, TriangleAlert, X, Zap } from "lucide-react";
import type { Picked } from "../lib/onpage";
import { ask as askFor, chatsIn, ChatsCtx, idsIn, idText, openEarlier, useAsked, type ChatRef } from "../lib/chats";
import { edited, shown, snapped, toShown, toText, type Piece, type Shown } from "../lib/chatbox";
import { OnCtx } from "../lib/computers";
import { Fragment, useCallback, useContext, useEffect, useLayoutEffect, useId, useMemo, useRef, useState, type ReactNode, type RefObject } from "react";
import { DRAFT, attachSaved, attachTo, boxFor, draftFiles, draftFrom, joined, keep, moveDraft, saveDraftFiles, saveDraftFrom, typed, useSaving } from "../lib/drafts";
import { undoHistory, type Snap } from "../lib/undo";
import { composed, core, quotePath, type Earlier, type ModelChoice, type Models, type Seller, type SellerCosts, type SellerFacts, type SendDraft } from "../lib/tazuna";
import { timeSaid, type When } from "../lib/automations";
import { boxGlide } from "../lib/glide";
import { coldSaid, useCold, type Cache } from "../lib/live";
import { IMAGE_FILE, capital, generated, keysOf, modelLabel, onMac, type Session } from "../lib/types";
import { Guard, Slot, slots, useSlots } from "../lib/slots";
import { toast } from "../lib/toast";
import { EffortMenu, Menu, ModelPicker, PickerFailed, usePlace } from "./ModelPicker";
import { Sep } from "./Sep";
import { cutWord, KeyHints, MenuRule, menuItem, menuRow, word, wordAt } from "./Controls";
import { Viewer } from "./Pictures";

/** What the controls under the message box get (the `composer.pills` spot's props): the session, the catalog and the
 * calls they make, and `attach` to put file paths into the box. */
/** Where a new conversation runs, before its first message: a chat or a project's folder (the first word of its sentence). */
export type Where = { label: string; folder: boolean; choices: { label: string; hint: string; path: string | null }[];
  /** the folder it runs in (null: a chat): which choice is it, by path (two projects can have one name) */
  path?: string | null;
  /** the branch the folder is on, where it is a repository */
  branch?: string | null;
  pick: (path: string | null) => void; pickFolder?: () => void;
  /** a new conversation in a worktree of the project chosen (the palette's action, under the project: design review 14) */
  worktree?: () => void };

export type ComposerBag = {
  readOnly?: boolean;
  where?: Where;
  /** a plain chat (no project): the model alone; its permission pill shows too (its hand-offs ask) */
  chat?: boolean;
  /** no model can run here yet: the sentence says so, not the one that would be next */
  noModel?: boolean;
  session: Session; busy?: boolean; sendBlocked?: boolean; models?: Models | null; onModels?: () => void; onPickModel?: (c: ModelChoice) => void;
  onRefreshModelList?: (provider?: string) => void; onModelServers?: () => void;
  /** a model whose provider has no key: Settings on that provider */
  onAddKey?: (provider: string) => void;
  onPickEffort?: (e: string) => void; onMode?: (mode: string) => void; onPickFiles?: () => Promise<string[]>; attach: (paths: string[]) => void;
  /** counts the `/model` (or `/effort`) asks: the model picker opens at each new one */
  picker?: number;
  /** the palette's "Try on several models…", the model picker's last row in a project (design review 14) */
  onBestOf?: (models?: ModelChoice[]) => void;
  /** what is in the box, sent later: at a time, or on the automations page to pick one (`null`) or to repeat it ("repeat").
   * `ready`: there is something to send */
  later?: { ready: boolean; send: (when: When | null | "repeat") => void; resetAt?: number };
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
  /** the box's message at a time of its own (`later` of the bag); `resetAt`: when the plan's 5 hours start anew */
  onLater?: (text: string, when: When | null | "repeat") => void; resetAt?: number;
  /** ⌘↩ during a reply: stop it and send this message at once, instead of after it */
  onSendNow?: (text: string, draft: SendDraft) => void;
  /** the cache (lib/live.ts `cacheOf`): once cold, the placeholder says what the next message re-reads, as the terminal's */
  cache?: Cache | null;
  /** a new conversation: where it runs (a chat or a project), changed from the box */
  where?: Where;
  /** a plain chat (no project) */
  chat?: boolean;
  noModel?: boolean;
  /** the model catalog (null until asked for); onModels asks for it when the picker opens */
  models?: Models | null; onModels?: () => void; onPickModel?: (c: ModelChoice) => void; onPickEffort?: (e: string) => void;
  onRefreshModelList?: (provider?: string) => void; onModelServers?: () => void;
  onAddKey?: (provider: string) => void; onMode?: (mode: string) => void;
  /** a pasted image saved as a file: its path (Cmd-V of a screenshot or of an image copied in Finder) */
  onPasteImage?: (f: File) => Promise<string>;
  onPasteClipboardImage?: () => Promise<string | null>;
  /** the paths of the files copied in the system's file manager */
  onCopiedFiles?: () => Promise<string[]>;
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
  onBestOf?: (models?: ModelChoice[]) => void;
  /** the project's earlier conversations, newest first, for `@`: one picked goes with the message as a summary (core
   * recap.rs); `ago` says when it was last used */
  earlier?: (Earlier & { ago: string })[];
  /** elements picked on the page in the Browser tab: they go with the message */
  picks?: Picked[]; onUnpick?: (id: string) => void;
};

/** The window event that opens the box's model picker (once no reply runs): `window.dispatchEvent(new Event(PICK_MODEL))`. */
export const PICK_MODEL = "tazuna-pick-model";
const PROMPT_HISTORY = "tazuna.prompt-history";
/** Longer prompts (a log pasted whole) are not recalled by ↑: a few of them filled the page's storage (review 30). */
const RECALLED = 20_000;
const readHistory = (): string[] => { try { const v = JSON.parse(localStorage.getItem(PROMPT_HISTORY) ?? "[]"); return Array.isArray(v) ? v.filter((x) => typeof x === "string") : []; } catch { return []; } };
const pushHistory = (prompt: string) => {
  const t = prompt.trim();
  if (!t || t.length > RECALLED) return;
  const old = readHistory().filter((x) => x !== t);
  try { localStorage.setItem(PROMPT_HISTORY, JSON.stringify([...old.slice(-99), t])); } catch { /* ignore */ }
};

export type Completions = { commands: [string, string][]; files: string[] };
// the window's own commands, there before (and without) the core's list
const FIRST = ["/model", "/compact", "/review", "/mcp", "/agent", "/create"];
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
    // the everyday ones first: the list opened on /create and /agent, with /compact at its end (review 55)
    // (a name typed whole before them all: with "/mode" in the box, Enter took /model in the terminal)
    const rank = (n: string) => { const i = FIRST.indexOf(n); return n.slice(1).toLowerCase() === q ? -1 : i < 0 ? FIRST.length : i; };
    const hit = (start: boolean) => all.filter(([n]) => { const i = n.slice(1).toLowerCase().indexOf(q); return start ? i === 0 : i > 0; }).sort((a, b) => rank(a[0]) - rank(b[0]));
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
// choice made on purpose. Six words at most each (design review 14); then as the start page's sentence says it: "It …"
export const MODES: [string, string, string][] = [
  ["auto", "asks before risky commands", "asks before risky commands"],
  // what the core asks about in ask (engine.rs `asks`): reads run (review 17: "every step" promised more)
  ["ask", "asks before commands, edits, web", "asks before commands, edits and the web"],
  ["edits", "edits freely, asks for commands", "edits freely, and asks before commands"],
  ["review", "a second model approves commands", "lets a second model approve commands"],
  ["plan", "reads only, no edits", "only reads, and edits nothing"],
  ["full", "never asks", "never asks"],
];

/** The ones to choose here: a conversation on another computer is let go of every question only there. */
const useModes = () => (useContext(OnCtx) ? MODES.filter(([m]) => m !== "full") : MODES);

/** A copied file as one a message can name. An image the models take is saved from its contents; one they do not (HEIC, TIFF)
 * as the PNG this engine makes of it, where it can (they were saved under .png as they were, and refused); anything else
 * goes by its own path, `copied` (each taken once: two files can share a name). */
const SENT_AS_IS = /^image\/(png|jpeg|gif|webp|bmp|avif)$/, LARGEST = 20 << 20;
async function pathOf(f: File, save: (f: File) => Promise<string>, copied: () => Promise<string[]>): Promise<string> {
  if (f.type.startsWith("image/") && f.type !== "image/svg+xml") {
    const image = SENT_AS_IS.test(f.type) ? f : await png(f).catch(() => null);
    if (image && image.size > LARGEST) throw new Error("too large");
    if (image) return save(image);
  }
  const left = await copied(), name = f.name.normalize("NFC"), i = left.findIndex((p) => p.slice(Math.max(p.lastIndexOf("/"), p.lastIndexOf("\\")) + 1).normalize("NFC") === name);
  if (i < 0) throw new Error("no path");
  return left.splice(i, 1)[0];
}
async function png(f: File): Promise<File> {
  const image = await createImageBitmap(f), to = document.createElement("canvas");
  to.width = image.width; to.height = image.height;
  to.getContext("2d")!.drawImage(image, 0, 0);
  const out = await new Promise<Blob | null>((done) => to.toBlob(done, "image/png"));
  if (!out) throw new Error("not drawn");
  return new File([out], f.name, { type: "image/png" });
}

// one line always (a narrow window wrapped "Opus 5.5" onto two), and readable while a reply runs (faded, they read as broken).
// No fill: a hairline on hover and focus (`tz-pill`, styles.css; design review 14, S2 of mockups/v12.html)
// The same controls are the words of the start page's sentence (`word`, Controls.tsx)
const pill = "tz-pill inline-flex flex-none items-center gap-1.5 whitespace-nowrap rounded-full border border-transparent px-2 py-[3px] text-[12px] text-ink-2 enabled:hover:bg-transparent enabled:hover:text-ink disabled:cursor-default disabled:text-faint";

export function Composer({ session, where, chat, noModel, busy, stopping, sendBlocked, onSend, onSendNow, onStop, cache, models, onModels, onRefreshModelList, onModelServers, onPickModel, onPickEffort, onAddKey, onMode, onPickFiles, onPasteImage, onPasteClipboardImage, onCopiedFiles, onDrop, draft, above, below, numbers, numbersTop, draftKey, complete, onComplete, onImage, onBestOf, onLater, resetAt, earlier, picks, onUnpick, commands = {}, readOnly = false, asking = false }: Props) {
  const [text, setText] = useState(() => (draftKey && localStorage.getItem(DRAFT + draftKey)) || "");
  // attachments are chips over the text, with a thumbnail for an image (until desktop 0.1.87 their paths were typed into
  // the message, and a screenshot was a line of path)
  const [files, setFiles] = useState<string[]>(() => draftKey ? draftFiles(draftKey) : []);
  // the earlier conversation the message continues from (`@`, "Continue from…"): a chip over the text (persisted with draft)
  const [from, setFrom] = useState<Earlier | null>(() => draftKey ? draftFrom(draftKey) : null);
  // a chat the message names by its ID is its title in the box, in one piece (lib/chatbox.ts); `text` keeps the ID
  // (in a chat of another computer they stand as written: the agent there has that computer's chats, not these)
  const chats = useContext(ChatsCtx), { none } = useAsked(), there = useContext(OnCtx), known = there ? NO_CHATS : chats, view = useMemo(() => shown(text, known, none), [text, known, none]);
  const notThere = useMemo(() => (there ? chatsIn(text, chats).filter((x) => x.chat).map((x) => x.handle) : []), [text, there, chats]);
  // the lists have the newest: any other is asked for once you rest
  useEffect(() => {
    if (there || text.length > 200_000) return;
    const ids = idsIn(text).filter((id) => !known.has(id));
    if (!ids.length) return;
    const t = setTimeout(() => askFor(ids, true), 200);
    return () => clearTimeout(t);
  }, [text, there, known]);
  const names = useRef(new Map<string, string>());
  for (const p of view.pieces) names.current.set(p.label, p.chat.handle);
  // the selection in the box's words; one chat's name selected alone has a card over it
  const [range, setRange] = useState<[number, number]>([0, 0]), [, nudge] = useState(0), under = useRef<HTMLDivElement>(null), about = useRef<HTMLDivElement>(null);
  // visual drag-over affordance when files are dragged over the composer
  const [dragging, setDragging] = useState(false);
  const dragDepth = useRef(0);
  // ↑/↓ prompt history recall (review 24, S2: matches CLI Editor's history browsing)
  const histIdx = useRef<number | null>(null), savedDraft = useRef("");
  // the menu over the box for the `/` or `@` word at the caret; Esc shuts it until the text changes (a draft that comes
  // back ending in one does not open it), and it is there only while the box has the focus: it stayed up over the
  // conversation, and under a pill's own menu (review 30)
  const [caret, setCaret] = useState(text.length), [sel, setSel] = useState(0), [shut, setShut] = useState(!!text), [away, setAway] = useState(false);
  // the box's own: `/model` and `/effort` open the model pill's picker (the effort levels are at its top)
  const [picker, setPicker] = useState(0);
  const ask = () => setPicker((n) => n + 1);
  // "Choose another model" from a refused send or a call being tried again (App, the transcript): the same picker
  useEffect(() => { window.addEventListener(PICK_MODEL, ask); return () => window.removeEventListener(PICK_MODEL, ask); }, []);
  const mine: Record<string, [string, () => void]> = onPickModel ? { model: ["Pick the model and its effort", ask], effort: ["The model's effort level", ask], ...commands } : commands;
  const extra = useMemo(() => Object.entries(mine).map(([n, [about]]) => [`/${n}`, about] as [string, string]), [commands, !!onPickModel]);
  const found = useMemo(() => (shut || away || readOnly ? null : completions(text, caret, complete, extra, earlier)), [text, caret, complete, shut, away, extra, readOnly, earlier]);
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
  const run = (cmd: string) => { const name = cmd.startsWith("/") ? cmd.slice(1) : ""; if (!Object.hasOwn(mine, name)) return false; setText(""); put(0); mine[name][1](); return true; };
  // the box's own undo (lib/undo.ts): every change of its words, its files and its conversation chip
  const [steps] = useState(() => undoHistory({ text, files, from, at: text.length })), composing = useRef(false);
  const back = (s: Snap | null) => { if (!s) return; setText(s.text); setFiles(s.files); setFrom(s.from); setShut(true); histIdx.current = null; put(s.at); };
  // where the caret goes once a text set from here is in the box (`useLayoutEffect` below)
  const caretTo = useRef<number | null>(null);
  const put = (at: number) => { setCaret(at); caretTo.current = at; };
  const held = away || readOnly ? undefined : view.pieces.find((p) => p.from === range[0] && p.to === range[1]);
  const takeOut = (p: Piece) => { const a = text.slice(0, p.a), b = text.slice(p.b); setText(a + (/(^|\s)$/.test(a) ? b.replace(/^[ \t]/, "") : b)); put(p.a); box.current?.focus(); };
  /** The chat's name under the pointer. */
  const nameAt = (x: number, y: number) => { const all = [...(under.current?.querySelectorAll<HTMLElement>("[data-chat]") ?? [])], i = all.findIndex((s) => [...s.getClientRects()].some((r) => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom)); return i < 0 ? null : { el: all[i], piece: view.pieces[i] }; };
  const take = (p: Pick) => {
    const el = box.current;
    if (!el || !menu) return;
    const action = p.label.startsWith("/") && !p.earlier ? mine[p.label.slice(1)]?.[1] : undefined;
    const tail = text.slice(caret).match(/^\S+/)?.[0] ?? "";
    const end = !p.earlier && p.text.trimEnd().endsWith(tail) ? caret + tail.length : caret;
    const insert = action ? "" : /\s/.test(text[end] ?? "") ? p.text.trimEnd() : p.text;
    const after = text.slice(0, menu.from) + insert + text.slice(end), at = menu.from + insert.length;
    setText(after); put(at); setShut(true); if (p.earlier) setFrom(p.earlier);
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
    // (the cold cache's words are to be read whole: a narrow box takes two lines for them)
    m.value = el.value || el.dataset.hint || "";
    const h = `${Math.min(m.scrollHeight, Math.round(window.innerHeight * 0.4))}px`;
    if (el.style.height !== h) el.style.height = h;
    beside();
  }, []);
  // what is drawn behind the words lies as they do (a scrollbar beside them makes them narrower)
  const beside = () => { const el = box.current, u = under.current; if (!el || !u) return; u.style.top = `${el.offsetTop}px`; u.style.width = `${el.clientWidth}px`; u.style.height = `${el.clientHeight}px`; u.scrollTop = el.scrollTop; };
  const cold = useCold(cache), hint = cold && !busy && !readOnly ? coldSaid(cache) ?? undefined : undefined;
  useLayoutEffect(resize, [view.value, hint, resize]);
  // the words changed without an edit (a chat's title came or changed): the caret stays where it was
  useLayoutEffect(() => { const el = box.current!, at = toShown(view, caret); if (caretTo.current == null && el === document.activeElement && el.selectionStart === el.selectionEnd && el.selectionStart !== at) el.setSelectionRange(at, at); }, [view.value]);
  /** The caret's line, from the top of the box's text (measured on the twin). */
  const lineAt = (at: number) => {
    const el = box.current!, m = mirror.current!, look = getComputedStyle(el);
    m.style.width = `${el.clientWidth}px`; m.value = el.value.slice(0, at);
    const bottom = m.scrollHeight - parseFloat(look.paddingBottom);
    m.value = el.value;
    return { top: bottom - parseFloat(look.lineHeight), bottom };
  };
  const typedLine = () => { const el = box.current; if (!el) return null; const l = lineAt(el.selectionStart), y = el.getBoundingClientRect().top - el.scrollTop; return { top: y + l.top, bottom: y + l.bottom }; };
  // a caret put somewhere from here is scrolled to: 60 lines recalled by ↑ showed the first ones, with the caret at the end.
  // A box that opens with words in it goes on after them (its caret was before them: typing on while the start page gave
  // way to the conversation put the rest in front of the beginning)
  const reveal = (at: number) => {
    const el = box.current;
    if (!el) return;
    if (el === document.activeElement) el.setSelectionRange(at, at);
    if (el.scrollHeight <= el.clientHeight) return;
    const l = lineAt(at);
    if (l.top < el.scrollTop) el.scrollTop = l.top; else if (l.bottom > el.scrollTop + el.clientHeight) el.scrollTop = at === el.value.length ? el.scrollHeight : l.bottom - el.clientHeight;
  };
  useLayoutEffect(() => reveal(view.value.length), []);
  useLayoutEffect(() => { if (caretTo.current == null) return; reveal(toShown(view, caretTo.current)); caretTo.current = null; });
  useLayoutEffect(beside);
  // Undo and Redo of the Edit menu, which reach the box as edits of the browser's own: several at once for one press, where
  // macOS took a few of them as one (two steps went back, review 30)
  useEffect(() => {
    let last = -1000;
    const el = box.current!, menu = (e: InputEvent) => {
      if (readOnly || !/^history/.test(e.inputType)) return;
      e.preventDefault();
      if (e.timeStamp - last > 50) back(e.inputType === "historyRedo" ? steps.redo() : steps.undo());
      last = e.timeStamp;
    };
    el.addEventListener("beforeinput", menu);
    return () => el.removeEventListener("beforeinput", menu);
  }, []);
  useLayoutEffect(() => steps.seen({ text, files, from, at: caret }, composing.current), [text, files, from, caret]);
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
  // draft recovery: what is in the box is saved as it changes, under the conversation's key. Not as it comes: this runs a
  // moment after the box is drawn, and a refused first message put back under its key in that moment was wiped by the empty
  // box it left behind (review 55: with no model to run, the first message was gone)
  const savedAt = useRef(draftKey), saved = useRef<unknown[]>([text, files, from]);
  useEffect(() => {
    if (!draftKey) return;
    if (savedAt.current === draftKey && [text, files, from].every((x, i) => x === saved.current[i])) return;
    if (savedAt.current && savedAt.current !== draftKey) moveDraft(savedAt.current, draftKey);
    [savedAt.current, saved.current] = [draftKey, [text, files, from]];
    keep(DRAFT + draftKey, text);
    saveDraftFiles(draftKey, files);
    saveDraftFrom(draftKey, from);
  }, [text, files, from, draftKey]);
  // a draft from outside applies when it is new (not again when the box of another conversation mounts)
  const seen = useRef(draft?.n);
  useEffect(() => {
    if (draft && draft.n !== seen.current) {
      seen.current = draft.n;
      // appended words the box already ends with (kept under its key for a box that mounts later) are not added again
      const next = !draft.text && draft.append ? text : draft.append && text.trim() ? joined([text, draft.text]) : draft.text;
      if (next !== text) { setText(next); setShut(true); put(next.length); }
      if (draft.files) setFiles((f) => [...new Set([...f, ...draft.files!])]);
      if (draft.earlier) setFrom(draft.earlier);
      box.current?.focus();
    }
  }, [draft?.n]);
  const attach = (paths: string[]) => paths.length && setFiles((f) => [...new Set([...f, ...paths])]);
  // pasted images are files first: they go to the box they were pasted in, in that order, also with another conversation on
  // screen by then (they were lost, or came in the order the saves ended: P0 review)
  const kept = draftKey ?? "", pasting = useSaving(kept);
  useLayoutEffect(() => boxFor(kept, (paths) => { attach(paths); }), [kept]);
  const paste = (files: Promise<string | string[] | null>[], names: string[] = []) => attachSaved(kept, files, (bad) => {
    const which = bad.map((b) => names[b.i]).filter(Boolean), large = bad.every((b) => (b.why as Error)?.message === "too large");
    const what = !which.length ? "what you copied" : which.length === 1 ? which[0] : `${which.length} of ${names.length} files: ${which.slice(0, 3).join(", ")}${which.length > 3 ? "…" : ""}`;
    toast(`Could not attach ${what}. ${large ? "An image can be up to 20 MB." : `Drop ${which.length > 1 ? "them" : "it"} on the window, or use the paperclip.`}`, { kind: "error" });
  });
  // files dropped anywhere on the window are for this box, while it can be seen: under Settings or another dialog they
  // went into it unnoticed (review 30)
  const card = useRef<HTMLDivElement>(null);
  const covered = () => { const r = card.current?.getBoundingClientRect(); return !r || !card.current!.contains(document.elementFromPoint(r.left + r.width / 2, r.bottom - 12)); };
  useEffect(() => {
    if (!onDrop) return;
    const off = onDrop((paths) => {
      if (covered()) return;
      if (!paths.length) { toast("Only files can be dropped here. Copy it and paste it instead."); return; }
      attach(paths); box.current?.focus();
    }, (over) => setDragging(over && !covered()));
    return () => { off.then((f) => f()); };
  }, [onDrop]);
  const modes = useModes();
  const nextMode = useCallback(() => { const i = modes.findIndex(([m]) => m === session.mode); onMode?.(modes[(i + 1) % modes.length][0]); }, [session.mode, onMode, modes]);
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
  const bag: ComposerBag = { readOnly, where, chat, noModel, session, busy, sendBlocked, models, onModels, onRefreshModelList, onModelServers, onPickModel, onPickEffort, onAddKey, onMode, onPickFiles, attach: (p) => { attachTo(kept, p); box.current?.focus(); }, picker, onBestOf,
    later: onLater && { ready: !pasting && !from && (!!text.trim() || files.length > 0), resetAt, send: (when) => { onLater(composed({ text, files }), when); setText(""); setFiles([]); put(0); } } };
  // a message sent during a reply waits behind it (the core queues it, as the terminal does)
  // attachments go in the message as paths after its text (quoted when they hold a space): the core sends images as images
  // one that continues from an earlier conversation goes as it is sent, never held in the window behind a reply (the hold
  // keeps words alone)
  const send = (now = false) => {
    if (readOnly || pasting || (!files.length && !from && run(text.trim())) || sendBlocked || (from && busy)) return;
    const t = composed({ text, files });
    if (!t) return;
    if (text.trim()) pushHistory(text);
    steps.clear();
    histIdx.current = null;
    (now && onSendNow && !from ? onSendNow : onSend)?.(t, { text, files, ...(from ? { earlier: from } : {}) }); setText(""); setFiles([]); setFrom(null); put(0);
    // (at once, not as this box is drawn empty: one sent before the core's first view takes the box to the conversation's
    // foot in the same step, and its words came back in the next new chat)
    if (draftKey) { keep(DRAFT + draftKey, ""); saveDraftFiles(draftKey, []); saveDraftFrom(draftKey, null); }
  };
  const ready = !readOnly && !pasting && !sendBlocked && (!!text.trim() || files.length > 0) && !(from && busy);
  // from the start page's middle to the conversation's foot, and back up for a new one
  useLayoutEffect(() => boxGlide(card.current!, !!where), []);
  // on the start page tazuna's own pills are said in a sentence; one a plugin put in the place of its own stands in the row
  useSlots();
  const said = where ? SAID.filter((id) => slots.entries("composer.pills").some((e) => e.id === id && e.source === "tazuna")) : [];
  // the row's controls after the sentence, or all of them
  const row = (
    <>
          <Slot name="composer.pills" props={{ composer: bag }} less={said} />
          {!said.length && <span className="flex-1" />}
          {/* Stop stays while a draft waits to go after the reply (review 17: typing hid it, Esc alone was left), and the
              focus stays in the box once it is gone (review 18: it fell to the page) */}
          {busy && <button tabIndex={0} onClick={() => { onStop?.(); box.current?.focus(); }} aria-label={stopping ? "Stopping" : "Stop"} title={stopping ? "Stopping… (click again to stop it at once)" : "Stop (Esc)"}
            className="grid size-[30px] flex-none place-items-center rounded-full bg-ink text-canvas hover:bg-ink-2">
            {stopping ? <LoaderCircle size={14} strokeWidth={2} className="animate-spin" /> : <Square size={12} strokeWidth={2} fill="currentColor" />}</button>}
          {busy && !ready ? null
            // solid only when there is something to send (a faded accent read as broken)
            : <button tabIndex={0} onClick={() => send()} aria-label="Send" title={readOnly ? "Read-only demo — no agent connected" : busy ? `Send after this reply (Enter; ${keysOf("⌘↵")} sends now)` : "Send (Enter)"} disabled={!ready}
                className={`grid size-[30px] flex-none place-items-center rounded-full ${ready ? "bg-accent text-on-accent" : "border border-line bg-field text-faint"}`}><ArrowUp size={16} strokeWidth={1.75} /></button>}
    </>
  );
  return (
    <footer className="px-7 pb-[22px] pt-2.5">
      <div className="mx-auto max-w-[700px]"><Slot name="composer.dock" props={{}} /></div>
      {above}
      <div data-composer ref={card}
        onDragEnter={(e) => { if (readOnly || !e.dataTransfer?.types.includes("Files")) return; dragDepth.current++; setDragging(true); }}
        onDragOver={(e) => { if (readOnly || !e.dataTransfer?.types.includes("Files")) return; e.preventDefault(); }}
        onDragLeave={() => { dragDepth.current = Math.max(0, dragDepth.current - 1); if (!dragDepth.current) setDragging(false); }}
        onDrop={() => { dragDepth.current = 0; setDragging(false); }}
        className="relative mx-auto max-w-[700px] rounded-xl border border-line-strong bg-card py-2 pl-4 pr-3 pt-3 shadow-composer focus-within:border-typing">
        {dragging && (
          <div aria-hidden="true" className="pointer-events-none absolute inset-0 z-20 grid place-items-center rounded-xl border-[1.5px] border-dashed border-live bg-[color-mix(in_srgb,var(--live)_10%,var(--card))] text-[13px] font-medium text-live-ink backdrop-blur-[2px]">
            Drop files or images to attach
          </div>
        )}
        {/* the box's twin, for measuring its height (`resize`): out of the layout, never seen or read */}
        <textarea ref={mirror} aria-hidden="true" tabIndex={-1} readOnly rows={1}
          className="pointer-events-none invisible absolute left-0 top-0 h-0 resize-none overflow-hidden pb-3 pt-0.5" />
        {numbersTop && numbers}
        {pasting > 0 && <div role="status" className="mb-2 flex items-center gap-2 text-[12px] text-muted"><LoaderCircle size={13} className="animate-spin" />Attaching {pasting === 1 ? "a file" : `${pasting} files`}…</div>}
        {menu && <div className="relative -ml-4 -mr-3"><CompleteMenu items={menu.items} empty={"empty" in menu ? menu.empty : undefined} sel={sel} onHover={setSel} onPick={take} line={typedLine} /></div>}
        {from && (
          <div className="mb-2 flex">
            <span title="A summary of it goes in front of your message, once; the message shows what was sent" className="inline-flex max-w-full items-center gap-1.5 rounded-lg border border-line bg-field py-1 pl-2 pr-1 text-[12px] text-ink-2">
              <MessageCircle size={13} strokeWidth={1.5} className="flex-none text-muted" />
              <span className="truncate">Continues from “{from.title}”</span>
              {busy && <span className="flex flex-none items-center text-faint"><Sep />Send when this reply ends</span>}
              <button tabIndex={0} onClick={() => { setFrom(null); box.current?.focus(); }} aria-label={`Don't continue from “${from.title}”`} className="grid size-6 flex-none place-items-center rounded text-faint hover:text-ink"><X size={13} strokeWidth={1.5} /></button>
            </span>
          </div>
        )}
        {view.missing.length > 0 && <p role="status" className="tz-fade mb-2 flex items-center gap-1.5 text-[12px] text-muted"><MessageCircleOff size={13} strokeWidth={1.5} className="flex-none text-faint" />No {[...new Set(view.missing.map((m) => idText(m.handle)))].join(", ")} on this computer</p>}
        {notThere.length > 0 && <p role="status" className="tz-fade mb-2 flex items-center gap-1.5 text-[12px] text-muted"><MessageCircleOff size={13} strokeWidth={1.5} className="flex-none text-faint" />{notThere.map((id, i) => (i ? idText(id) : `C${idText(id).slice(1)}`)).join(", ")} {notThere.length > 1 ? "are" : "is"} on this computer, not on {there}</p>}
        {!!picks?.length && (
          <div role="group" aria-label="Picked on the page" className="mb-2 flex flex-wrap gap-1.5">
            {picks.map((p) => <span key={p.id} title={`${p.tag}, ${p.size[0]} × ${p.size[1]} px, on ${p.url}`} className="tz-fade inline-flex max-w-full items-center gap-1.5 rounded-lg border border-line bg-field py-1 pl-2 pr-1 text-[12px] text-ink-2">
              <SquareMousePointer size={13} strokeWidth={1.5} className="flex-none text-muted" /><span className="truncate">{p.name}</span><span className="flex-none font-mono text-[11px] text-faint">{p.tag}</span>
              <button tabIndex={0} onClick={() => { onUnpick?.(p.id); box.current?.focus(); }} aria-label={`Take off ${p.name}`} className="grid size-6 flex-none place-items-center rounded text-faint hover:text-ink"><X size={13} strokeWidth={1.5} /></button>
            </span>)}
          </div>
        )}
        {files.length > 0 && (
          <div role="group" aria-label={`${files.length} attachments`} className="mb-2 flex max-h-[min(18vh,138px)] flex-wrap gap-1.5 overflow-auto py-1">
            {files.map((f) => <Chip key={f} path={f} onImage={onImage} onRemove={() => { setFiles((all) => all.filter((x) => x !== f)); box.current?.focus(); }} />)}
          </div>
        )}
        <div className="relative">
        {/* behind the words: what makes a chat's title one thing in the sentence */}
        {view.pieces.length + view.missing.length > 0 && <div ref={under} aria-hidden="true" className="tz-under"><Under view={view} held={held} /></div>}
        <textarea ref={box} rows={1} autoFocus aria-label={readOnly ? "Demo draft" : "Message"} aria-describedby={readOnly ? "demo-draft-help" : undefined} value={view.value} onChange={(e) => {
            const { value, selectionStart: at } = e.target, by = e.nativeEvent as InputEvent;
            composing.current = by.isComposing; histIdx.current = null;
            const next = edited(view, value, at, names.current, by.inputType === "insertFromPaste");
            if (draftKey) typed(draftKey, next.text);
            setText(next.text); setCaret(next.at); setShut(false); setRange([at, at]);
            // (the box's words are other ones than were typed: an ID became a title, or a title went)
            if (shown(next.text, known, none).value !== value) { put(next.at); nudge((n) => n + 1); }
          }}
          onSelect={(e) => {
            const el = e.currentTarget, { selectionStart: s, selectionEnd: t } = el, to = snapped(view, s, t, range);
            if (to) el.setSelectionRange(to[0], to[1], el.selectionDirection);
            const [a, b] = to ?? [s, t];
            setCaret(toText(view, a)); if (a !== range[0] || b !== range[1]) setRange([a, b]);
          }}
          onClick={(e) => { const el = e.currentTarget, hit = view.pieces.length && el.selectionStart === el.selectionEnd ? nameAt(e.clientX, e.clientY)?.piece : null; if (hit) { el.setSelectionRange(hit.from, hit.to); setCaret(hit.a); setRange([hit.from, hit.to]); } }}
          onMouseMove={(e) => {
            if (!view.pieces.length && !e.currentTarget.title) return;
            const el = e.currentTarget, hit = nameAt(e.clientX, e.clientY), title = hit ? `${hit.piece.chat.title}\n${whereOf(hit.piece.chat)}` : "";
            if (el.title !== title) { el.title = title; el.style.cursor = hit ? "pointer" : ""; }
            under.current?.querySelectorAll("[data-chat]").forEach((x) => x.toggleAttribute("data-over", x === hit?.el));
          }}
          onMouseLeave={() => under.current?.querySelectorAll("[data-over]").forEach((x) => x.removeAttribute("data-over"))} onScroll={beside}
          // copied and cut as the message has it: a chat by its ID
          onCopy={(e) => { const el = e.currentTarget, t = view.pieces.length ? text.slice(toText(view, el.selectionStart), toText(view, el.selectionEnd, true)) : ""; if (t) { e.preventDefault(); e.clipboardData.setData("text/plain", t); } }}
          onCut={(e) => { const el = e.currentTarget, a = toText(view, el.selectionStart), b = toText(view, el.selectionEnd, true); if (!view.pieces.length || a === b || readOnly) return; e.preventDefault(); e.clipboardData.setData("text/plain", text.slice(a, b)); setText(text.slice(0, a) + text.slice(b)); put(a); }}
          onFocus={() => setAway(false)} onBlur={(e) => { if (!about.current?.contains(e.relatedTarget)) setAway(true); }} aria-autocomplete="list" aria-controls={menu ? "tz-complete" : undefined} aria-activedescendant={menu?.items[sel] ? `tz-option-${sel}` : undefined}
          // Cmd-V of an image: an attachment, as a picked or dropped one (until desktop 0.1.114 the paste went nowhere).
          // Files copied in Finder bring their names as text too: the files alone go in, each kind (until review 30 the
          // images alone, the others dropped without a word)
          onPaste={(e) => {
            if (readOnly || !onPasteImage) return;
            const { types } = e.clipboardData, copies = [...e.clipboardData.files];
            let list: Promise<string[]> | undefined;
            const copied = () => (list ??= onCopiedFiles?.().catch(() => []) ?? Promise.resolve([]));
            if (copies.length) {
              e.preventDefault();
              paste(copies.map((f) => pathOf(f, onPasteImage, copied)), copies.map((f) => f.name));
            } else if (/^file:/m.test(e.clipboardData.getData("text/uri-list"))) {
              // (WebKitGTK names them and hands no contents)
              e.preventDefault();
              paste([copied()]);
            } else if (!types.length && onPasteClipboardImage) {
              paste([onPasteClipboardImage()]);
            }
          }}
          onKeyDown={(e) => {
            if (readOnly) return;
            if (e.nativeEvent.isComposing || e.keyCode === 229) return;
            const key = e.key.toLowerCase();
            if (held && e.key === "Escape") { e.preventDefault(); e.stopPropagation(); put(held.b); setRange([held.to, held.to]); return; }
            if ((e.metaKey || e.ctrlKey) && !e.altKey && (key === "z" || (key === "y" && e.ctrlKey && !onMac))) {
              e.preventDefault(); back(key === "y" || e.shiftKey ? steps.redo() : steps.undo());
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
              const onFirstLine = collapsed && !ta.value.slice(0, ss).includes("\n");
              const onLastLine = collapsed && !ta.value.slice(se).includes("\n");
              const hist = readHistory();
              if (e.key === "ArrowUp" && hist.length && onFirstLine && (text === "" || histIdx.current != null)) {
                e.preventDefault();
                if (histIdx.current == null) { savedDraft.current = text; histIdx.current = hist.length - 1; }
                else if (histIdx.current > 0) histIdx.current--;
                const next = hist[histIdx.current];
                setText(next); setShut(true); put(next.length);
                return;
              }
              if (e.key === "ArrowDown" && histIdx.current != null && onLastLine && ss === ta.value.length) {
                e.preventDefault();
                if (histIdx.current + 1 < hist.length) {
                  histIdx.current++;
                  const next = hist[histIdx.current];
                  setText(next); setShut(true); put(next.length);
                } else {
                  histIdx.current = null;
                  const was = savedDraft.current;
                  setText(was); setShut(true); put(was.length);
                }
                return;
              }
            }
            // Shift+Tab: to a question's buttons when one asks, else normal reverse keyboard navigation (⌘⇧M cycles mode)
            if (e.key === "Tab" && e.shiftKey && asking) { e.preventDefault(); [...document.querySelectorAll<HTMLButtonElement>("[data-asking] button:not(:disabled)")].pop()?.focus(); }
            if (e.key === "Escape" && busy && !document.querySelector("[role=dialog]:not(.tz-out), [role=menu], .tz-pop:not(.tz-out)")) onStop?.();
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); send(busy && (e.metaKey || e.ctrlKey)); } }}
          data-hint={hint} placeholder={readOnly ? "Try writing here. Nothing will be sent." : busy ? `Type your next message: it goes after this reply. ${keysOf("⌘↵")} sends it now`
            : hint ?? (earlier?.length ? "/ for commands, @ for files and earlier conversations" : "/ for commands, @ for files")} className="relative max-h-[40vh] w-full resize-none overflow-y-auto bg-transparent pb-3 pt-0.5 text-ink outline-none placeholder:text-faint" />
        {held && <ChatCard ref={about} piece={held} at={() => under.current?.querySelectorAll<HTMLElement>("[data-chat]")[view.pieces.indexOf(held)]} onLeave={() => setAway(true)} onRemove={() => takeOut(held)} />}
        </div>
        {/* a container: the mode pill says more where the row has room (design review 13, D4). A narrow box has the sentence in
            its whole width, its buttons under it */}
        <div className={`tz-pills @container flex gap-1.5 ${said.length ? "flex-wrap items-end justify-end" : "items-center"}`}>
          {said.length > 0 && <StartSentence composer={bag} ids={said} />}
          {said.length ? <span className="flex min-h-[30px] items-center gap-1.5">{row}</span> : row}
        </div>
        {!numbersTop && numbers}
      </div>
      {readOnly && <p id="demo-draft-help" className="mx-auto mt-1.5 max-w-[700px] px-1 text-[11.5px] text-muted">Draft only. Copy it before leaving this page.</p>}
      {below && <div className="mx-auto mt-1.5 max-w-[700px] px-1">{below}</div>}
    </footer>
  );
}

const NO_CHATS: ReadonlyMap<string, ChatRef> = new Map();
const whereOf = (c: ChatRef) => [c.pc ? `on ${c.pc}` : c.place, c.when].filter(Boolean).join(", ");

/** The box's words again, unseen, with the chats' names marked: they lie behind the box's own. */
function Under({ view: v, held }: { view: Shown; held?: Piece }) {
  const marks = [...v.pieces, ...v.missing].sort((a, b) => a.from - b.from);
  let at = 0;
  return <>{marks.map((m) => { const before = v.value.slice(at, m.from); at = m.to; return (
    <Fragment key={m.from}>{before}{"chat" in m
      ? <span data-chat={m.chat.handle} data-held={m === held || undefined}><MessageCircle size={12} strokeWidth={1.75} />{m.label}</span>
      : <span data-missing>{v.value.slice(m.from, m.to)}</span>}</Fragment>); })}{v.value.slice(at)}{"\u200b"}</>;
}

/** What a chat named in the box is, over its name while that is selected: a click on it does. */
function ChatCard({ ref, piece: { chat: c }, at, onLeave, onRemove }: { ref: RefObject<HTMLDivElement | null>; piece: Piece; at: () => HTMLElement | undefined; onLeave: () => void; onRemove: () => void }) {
  useLayoutEffect(() => {
    const el = ref.current!, pill = at()?.getClientRects()[0], room = el.offsetParent?.getBoundingClientRect();
    if (!pill || !room) return;
    const over = pill.top - el.offsetHeight - 8 > 48;
    el.style.left = `${Math.max(0, Math.min(pill.left - room.left - 4, room.width - el.offsetWidth))}px`;
    el.style.top = `${(over ? pill.top - el.offsetHeight - 7 : pill.bottom + 7) - room.top}px`;
    el.style.transformOrigin = over ? "20px 100%" : "20px 0";
  });
  const act = "rounded-md border border-line-strong px-2.5 py-1 text-[12px] text-ink-2 hover:bg-hover hover:text-ink";
  return (
    <div ref={ref} role="group" aria-label={`Chat “${c.title}”`} onMouseDown={(e) => e.preventDefault()} onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget) && (e.relatedTarget as Element | null)?.getAttribute("aria-label") !== "Message") onLeave(); }}
      className="tz-pop absolute z-20 w-[320px] max-w-full rounded-xl border border-line-strong bg-card p-3">
      <p className="line-clamp-2 text-[13px] font-medium leading-[1.4] text-ink">{c.title}</p>
      <p className="mt-0.5 truncate text-[12px] text-muted">{whereOf(c)}</p>
      <div className="mt-2.5 flex items-center gap-1.5">
        <button type="button" className={act} onClick={() => openEarlier(c.handle)}>Open chat</button>
        <button type="button" className={act} onClick={onRemove}>Remove</button>
        <span className="ml-auto font-mono text-[11.5px] text-faint">{c.handle}</span>
      </div>
    </div>
  );
}

/** A check of what the menu offers: `npx tsx -e 'import("./src/components/Composer.tsx").then(m => m.demo())'`. */
export function demo() {
  const c: Completions = { commands: [["/compact", "c"], ["/review", "r"], ["/security-review", "s"], ["/create", "core's own"]], files: ["src/retry.ts", "tests/retry.test.ts", "docs/policy.md", "src/entry.ts"] };
  const labels = (text: string, caret = text.length) => completions(text, caret, c)?.items.map((i) => i.label).join(",") ?? null;
  const want: [string, string | null][] = [["/", "/compact,/review,/agent,/create,/security-review"], ["/re", "/review,/create,/security-review"], ["/create", "/create"], ["/review now", null], ["see /re", null],
    ["why @ret", "retry.ts,retry.test.ts"], ["why @try", "retry.ts,entry.ts,retry.test.ts"], ["mail a@b.c", null], ["@zzz", ""], ["plain", null]];
  for (const [text, exp] of want) if (labels(text) !== exp) throw new Error(`completions(${text}): ${labels(text)}, wanted ${exp}`);
  if (completions("why @ret", 8, null) !== null || labels("/", 1) === null) throw new Error("completions: no list yet");
  // the window's own commands among them, one of the core's list with the same name only once
  const mine = completions("/", 1, { ...c, commands: [...c.commands, ["/mcp", "claude's"]] }, [["/mcp", "window"], ["/model", "window"]])!.items;
  if (mine.map((i) => i.label).join(",") !== "/model,/compact,/review,/mcp,/agent,/create,/security-review" || mine[3].about !== "window") throw new Error("completions: window commands");
  if (completions("/mode", 5, { ...c, commands: [["/model", "a"], ["/mode", "b"]] })!.items[0].label !== "/mode") throw new Error("completions: a name typed whole comes first");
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
function CompleteMenu({ items, empty, sel, onHover, onPick, line }: { items: Pick[]; empty?: string; sel: number; onHover: (i: number) => void; onPick: (p: Pick) => void; line: () => { top: number; bottom: number } | null }) {
  const box = useRef<HTMLDivElement>(null);
  const place = usePlace(box, 300, { line });
  return (
    <div ref={box} id="tz-complete" role="listbox" aria-label="Completions" style={place.style} onMouseDown={(e) => e.preventDefault()}
      className={`tz-pop absolute ${place.side} left-0 z-10 flex w-full flex-col overflow-hidden rounded-xl border border-line-strong bg-card`}>
      {items.length === 0 && empty ? (
        <div role="status" className="flex items-center gap-3 px-3.5 py-2.5 text-[12.5px] text-faint">
          <span className="min-w-0 flex-1 truncate" title={empty}>No {empty.startsWith("/") ? "command" : "file or conversation"} matches <span className="font-mono text-ink-2">{empty}</span></span>
          <span className="flex-none text-[11.5px]">Esc to dismiss</span>
        </div>
      ) : <>
        <div className="overflow-y-auto py-[5px]">
          {items.map((p, i) => (
            <button key={`${p.text}\n${p.earlier?.id ?? ""}`} role="option" aria-selected={i === sel} tabIndex={-1} ref={i === sel ? (el) => el?.scrollIntoView({ block: "nearest" }) : undefined}
              onMouseEnter={() => onHover(i)} onClick={() => onPick(p)}
              title={`${p.label} — ${p.about}`} id={`tz-option-${i}`}
              className={`mx-[5px] flex w-[calc(100%-10px)] items-baseline gap-2.5 rounded-md px-[9px] py-1.5 text-left ${i === sel ? "bg-selected" : ""}`}>
              <span className={`max-w-[65%] truncate text-[12.5px] text-ink ${p.earlier ? "" : "font-mono"}`}>{p.label}</span>
              <span className="min-w-0 flex-1 truncate text-[12px] text-faint">{p.about}</span>
            </button>
          ))}
        </div>
        <KeyHints items={[["↑↓", "move"], ["↵ or Tab", "choose"], ["⇧↵", "new line"], ["Esc", "close"]]} />
      </>}
    </div>
  );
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
          <button type="button" tabIndex={0} onClick={() => setOpen(true)} aria-label={`Preview ${name}`}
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
        <button type="button" tabIndex={0} onClick={onRemove} aria-label={`Remove ${name}`} title="Remove" className="grid size-6 flex-none place-items-center rounded text-faint hover:bg-hover hover:text-ink"><X size={13} strokeWidth={1.5} /></button>
      </span>
      {open && src && <Viewer pics={[{ src, name, path }]} dim={dim} onRemove={onRemove} onClose={() => setOpen(false)} />}
    </>
  );
}

// tazuna's own controls under the message box, registered in the composer.pills spot (src/builtins.tsx)

/** After a pick in one of these menus the keyboard is in the box again: a model, a place, the rights are picked to write to
 * it. (Review 16: the model's focus stayed on its pill. Review 55: the others' still did, and Enter opened their menu again
 * where the message was to go.) Esc leaves it on the word it was opened from. */
const toBox = () => { requestAnimationFrame(() => document.querySelector<HTMLTextAreaElement>("footer textarea[aria-label=Message], textarea[aria-label=Message]")?.focus()); };

/** What the pills say on the start page, in the sentence's order. */
const SAID = ["composer.where", "composer.model", "composer.seller", "composer.mode"], LAST_SAID = "tazuna.start-said";
const lastSaid = (): Record<string, [string, string, string?]> => { try { return JSON.parse(localStorage.getItem(LAST_SAID) ?? "") ?? {}; } catch { return {}; } };
/** What is about to happen, and with which rights, before the first message goes (review 55, B): "In api-gateway on main, with
 * Opus 5.6, high. It asks before risky commands." Its words are the pills' own controls. A model or a right the core has not
 * named yet is a bar as wide as the words that stood there last time, and so is the model's server or seller until the list
 * that names it is here: the lines break where they will, and nothing is said that may be another. */
function StartSentence({ composer: c, ids }: { composer: ComposerBag; ids: string[] }) {
  const w = c.where!, has = (id: string) => ids.includes(`composer.${id}`), on = useContext(OnCtx), kind = `${w.folder ? "project" : "chat"}${on ? ` on ${on}` : ""}`;
  const model = c.sendBlocked || on && !c.models ? "" : modelSaid(c), server = serverOf(c), mode = MODES.find(([m]) => m === c.session.mode)?.[2] ?? "", [last] = useState(() => lastSaid()[kind] ?? ["Opus 5.6, high", MODES[0][2]]);
  const from = has("seller") && sellersOf(c), at = !c.models ? last[2] : server ? `on ${bareName(server)}` : from ? `from ${sellerOf(c)}` : "";
  const [, way, who] = (!c.models && (!model || model === last[0]) && /^(on|from) (.+)$/.exec(last[2] ?? "")) || [];
  useEffect(() => { if (model && mode) localStorage.setItem(LAST_SAID, JSON.stringify({ ...lastSaid(), [kind]: [model, mode, at] })); }, [model, mode, at, kind]);
  const bar = (words: string, plain = false) => <span aria-hidden="true" className={plain ? "tz-soon" : "tz-soon px-px"}>{words}</span>;
  // (each word with what follows it on one line: a full stop never starts the next one, and "It" never ends one alone)
  return (
    <p className="min-w-0 flex-[1_1_340px] font-prose text-[15.5px] leading-[1.9] text-muted">
      {has("where") && <>{w.folder ? "In " : "A "}<span className="whitespace-nowrap"><WherePill composer={c} word />{w.folder && !w.branch && has("model") && ","}</span></>}
      {has("where") && w.folder && w.branch && <> on <span className="whitespace-nowrap"><BranchWord composer={c} />{has("model") && ","}</span></>}
      {has("model") && <>{has("where") ? " with " : "With "}<span className="whitespace-nowrap">{model || c.sendBlocked ? <ModelPill composer={c} word /> : bar(last[0])}{!server && !from && !who && "."}</span></>}
      {has("model") && who && <> {way} <span className="whitespace-nowrap">{bar(who, way === "on")}.</span></>}
      {has("model") && server && <> on <span title={server}>{bareName(server)}</span>.</>}
      {has("model") && from && <> from <span className="whitespace-nowrap"><SellerPill composer={c} word />.</span></>}
      {has("where") && !has("model") && "."}
      {has("mode") && <> <span className="whitespace-nowrap">It {mode ? <ModePill composer={c} word /> : bar(last[1])}.</span></>}
    </p>
  );
}

/** The branch a new conversation works on: the folder's own, or one made for it, in a worktree beside the folder. */
function BranchWord({ composer: c }: { composer: ComposerBag }) {
  const [open, setOpen] = useState(false), w = c.where!;
  const row = (on: boolean, label: ReactNode, about: string, go?: () => void) => (
    <button role="menuitemradio" aria-checked={on} onClick={() => { setOpen(false); go?.(); toBox(); }} className={`${menuRow} items-start py-[6px]`}>
      <span className="mt-0.5 w-3.5 flex-none text-accent">{on && <Check size={14} strokeWidth={1.75} />}</span>
      <span className="min-w-0 flex-1"><span className="block truncate text-ink">{label}</span><span className="block text-[11.5px] text-faint">{about}</span></span>
    </button>
  );
  return (
    <span className={wordAt}>
      <button tabIndex={0} disabled={!w.worktree} onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} title="The branch it works on: this folder's, or one of its own" className={word}><span className={cutWord} title={w.branch ?? undefined}>{w.branch}</span></button>
      {open && <Menu onClose={() => setOpen(false)} width={320}>
        {row(true, <>This folder, on {w.branch}</>, "Your files as they are now")}
        {row(false, "A branch of its own", "In a worktree, a folder beside this one: nothing here changes", w.worktree)}
      </Menu>}
    </span>
  );
}

/** A new conversation's place: a chat, or one of the projects (its own conversation there), or a folder to open. */
export function WherePill({ composer: c, word: said }: { composer: ComposerBag; word?: boolean }) {
  const [open, setOpen] = useState(false);
  const w = c.where;
  if (!w) return null;
  const here = (ch: Where["choices"][number]) => (w.path !== undefined ? ch.path === w.path : ch.label === w.label);
  return (
    <span className={said ? wordAt : "relative"}>
      <button tabIndex={0} onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} title="Where it runs: a chat, or a project's folder"
        className={said ? word : pill}>
        {said ? <span className={cutWord} title={w.label}>{w.folder ? w.label : w.label.toLowerCase()}</span>
          : <>{w.folder ? <FolderOpen size={14} strokeWidth={1.5} /> : <MessageCircle size={14} strokeWidth={1.5} />}<span className="truncate" title={w.label}>{w.label}</span><ChevronDown size={13} strokeWidth={1.5} className="text-faint" /></>}
      </button>
      {open && (
        // downward: on the start screen the box sits under the heading, which an upward menu covered
        <Menu onClose={() => setOpen(false)} width={280}>
          {w.choices.map((ch) => (
            <Fragment key={ch.path ?? "chat"}>
            <button role="menuitemradio" aria-checked={here(ch)} onClick={() => { setOpen(false); w.pick(ch.path); toBox(); }} title={ch.hint} className={`${menuRow} items-center py-[6px]`}>
              <span className="w-3.5 flex-none text-accent">{here(ch) && <Check size={14} strokeWidth={1.75} />}</span>
              <span className="min-w-0 flex-1"><span className="block truncate text-ink">{ch.label}</span><span className="block truncate text-[11.5px] text-faint">{ch.hint}</span></span>
            </button>
            {/* under the project it runs in: the same project, on a branch and folder of its own (the sentence's branch has it) */}
            {w.folder && w.worktree && !(said && w.branch) && here(ch) && ch.path && (
              <button role="menuitem" onClick={() => { setOpen(false); w.worktree!(); }} title="A branch and folder of its own" className={`${menuItem} pl-[29px]! text-[12.5px]`}>
                <GitBranch size={13} strokeWidth={1.5} className="flex-none text-muted" />New conversation in a worktree</button>
            )}
            </Fragment>
          ))}
          {w.pickFolder && <><MenuRule />
          <button role="menuitem" onClick={() => { setOpen(false); w.pickFolder!(); }} className={menuItem}>
            <span className="w-3.5 flex-none text-muted"><Plus size={14} strokeWidth={1.5} /></span>Open a folder…</button></>}
        </Menu>
      )}
    </span>
  );
}

export function ModePill({ composer: c, word: said }: { composer: ComposerBag; word?: boolean }) {
  const [open, setOpen] = useState(false), full = c.session.mode === "full", modes = useModes();
  // in a plain chat too: a question it hands to the agent asks for each command (in every mode but full), and a chat in
  // the home folder, not a repo, starts in ask; hidden there, 17 questions came with no way to see or change the mode
  // (the user, 2026-11-24)
  return (
    <span className={said ? wordAt : "relative"}>
      {/* full never asks: warn-tinted, its shield filled and its words saying so where the row has room, so it is never on
          unnoticed; plan, which only reads, in the live ai-iro (design review 13, D4 of mockups/v10.html; styles.css) */}
      <button tabIndex={0} disabled={!c.onMode || !c.session.mode} onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} title={c.readOnly ? "Permission mode — available in the desktop app" : `Permission mode (${keysOf("⌘⇧M")})`}
        className={said ? `${word} ${full ? "text-warn!" : c.session.mode === "plan" ? "text-live-ink!" : ""}` : `${pill} ${full ? "tz-mode-full" : c.session.mode === "plan" ? "tz-mode-plan" : ""}`}>
        {said ? MODES.find(([m]) => m === c.session.mode)?.[2] ?? c.session.mode : <>
        <Shield size={14} strokeWidth={1.5} fill={full ? "currentColor" : "none"} />
        <span>{capital(c.session.mode)}{full && <span className="hidden @min-[520px]:inline">, never asks</span>}</span><ChevronDown size={13} strokeWidth={1.5} className={full ? undefined : "text-faint"} /></>}
      </button>
      {open && (
        <Menu onClose={() => setOpen(false)} width={320}>
          {modes.map(([m, about]) => (
            <button key={m} role="menuitemradio" aria-checked={m === c.session.mode} onClick={() => { setOpen(false); c.onMode?.(m); toBox(); }} className={`${menuRow} items-start py-[6px]`}>
              <span className="mt-0.5 w-3.5 flex-none text-accent">{m === c.session.mode && <Check size={14} strokeWidth={1.75} />}</span>
              <span><span className="block text-ink">{capital(m)}</span><span className="block text-[11.5px] text-faint">{about}</span></span>
            </button>
          ))}
        </Menu>
      )}
    </span>
  );
}

const currentOf = (c: ComposerBag) => c.models?.choices.find((m) => m.current);
const effortOf = (c: ComposerBag) => { const now = currentOf(c); return now?.model_server && !now.efforts?.includes(c.session.effort ?? "") ? now.effort ?? "" : c.session.effort; };
const sellersOf = (c: ComposerBag) => !c.sendBlocked && !!currentOf(c)?.sellers?.length;
const sellerOf = (c: ComposerBag) => currentOf(c)?.seller ?? "any seller";
const bareName = (server: string) => server.replace(/ \([^)]*\)$/, "");
/** The model as the sentence says it: "Opus 5.6, high" (nothing while it is not known). */
const modelSaid = (c: ComposerBag) => { const name = modelLabel(currentOf(c)?.model ?? c.session.model), effort = effortOf(c); return name && effort && effort !== "default" ? `${name}, ${effort}` : name; };
/** A model server's name, as you gave it: the pill and the sentence say which computer it is (until review 55 a line under
 * the box did, which came in after the list of models and pushed the box up). */
const serverOf = (c: ComposerBag) => { const now = currentOf(c); return !c.sendBlocked && now?.model_server ? now.provider : ""; };

/** The model and its effort in one pill, both chosen in its picker: the effort levels at the top. */
export function ModelPill({ composer: c, word: said }: { composer: ComposerBag; word?: boolean }) {
  const [open, setOpen] = useState(false);
  const current = currentOf(c), effort = effortOf(c), server = serverOf(c);
  const toggle = () => { c.onModels?.(); setOpen(!open); };
  // each ask once, when no reply runs: Change model stops the reply first, and the picker opens as it ends
  const answered = useRef(0);
  useEffect(() => { if (c.picker && c.picker !== answered.current && !c.busy && c.onPickModel) { answered.current = c.picker; c.onModels?.(); setOpen(true); } }, [c.picker, c.busy]);
  return (
    <span className={said ? wordAt : "relative"}>
      <button tabIndex={0} disabled={c.busy || !c.onPickModel} onClick={toggle} aria-haspopup="dialog" aria-expanded={open} title={c.readOnly ? "Model and effort — available in the desktop app" : "Model and effort"} className={said ? word : pill}>
        {said ? <span className="inline-block max-w-[34ch] truncate align-bottom" title={current?.model ?? c.session.model}>{c.sendBlocked ? "a model to choose" : c.noModel ? "no model yet" : modelSaid(c)}</span> : <>
        <Zap size={14} strokeWidth={1.5} /><span className="min-w-0 truncate" title={current?.model ?? c.session.model}>{c.sendBlocked ? "Choose model" : modelLabel(current?.model ?? c.session.model)}</span>
        {server && <span className="min-w-0 truncate text-faint" title={server}>on {bareName(server)}</span>}
        {!c.sendBlocked && effort && effort !== "default" && <span className="flex items-center text-faint"><Sep />{effort}</span>}
        <ChevronDown size={13} strokeWidth={1.5} className="text-faint" /></>}
      </button>
      {/* guarded here too: the slot's own guard took this button away with it */}
      {open && <Guard id="composer.model" source="tazuna" fallback={(again) => <PickerFailed onAgain={again} onClose={() => setOpen(false)} />}><ModelPicker models={c.models ?? null} current={c.session.model} onClose={(kept) => { setOpen(false); if (kept) toBox(); }} onPick={(m) => { setOpen(false); c.onPickModel?.(m); toBox(); }}
        onKey={c.onAddKey && ((p) => { setOpen(false); c.onAddKey!(p); })} onBestOf={c.onBestOf && ((ms) => { setOpen(false); c.onBestOf!(ms); })}
        onRefreshModelList={c.onRefreshModelList} onModelServers={c.onModelServers && (() => { setOpen(false); c.onModelServers!(); })}
        efforts={current?.efforts ?? []} effort={effort} onEffort={c.onPickEffort} /></Guard>}
    </span>
  );
}

type SellerSort = "cached" | "input" | "read" | "output" | "rate" | "wait";
/** The columns, each an order: its name and what its number means. */
const SELLER_SORTS: [SellerSort, string, string][] = [
  ["cached", "Agent call", "What an agent’s call really costs per million input tokens: this seller’s prices at its own cache rate. The number to go by. ~ is an estimate: too few calls to know its cache rate, so the other sellers’ usual one counts."],
  ["input", "Input", "List price per million new input tokens. In an agent’s call only a small part of the input is new."],
  ["read", "Cached", "List price per million input tokens the seller still has in its cache. In an agent’s call that is nearly all of the input."],
  ["output", "Output", "List price per million tokens the model writes. An agent’s call writes little: a few hundred tokens for 100,000 read."],
  ["rate", "Cache rate", "Share of the input this seller read from its cache, for all its buyers in the last 7 days. The higher, the more you pay the cached price. — is too few calls to tell."],
  ["wait", "Wait", "Seconds until an answer of 400 tokens is there, as your gateway expects it. A seller you haven’t used yet takes 5 s more, to open a payment channel. ~ is a guess: its speed isn’t known."],
];
const usd = (x: number) => `$${x.toLocaleString("en-US", { maximumSignificantDigits: 3, maximumFractionDigits: 20, useGrouping: false })}`;
const share = (x: number) => `${Math.round(x * 100)}%`;
type SellerFact = SellerFacts["sellers"][string];

/* The menu's own width decides, not the window's (panels beside it, a larger text size). From 720 px the whole table; under
   that the sticker is its sign alone; under 580 a seller is a card: its name and the number sorted by, the rest below. */
const dotOnly = "@max-[720px]:@min-[580px]:sr-only", cardOff = "@max-[580px]:hidden", cardOnly = "@min-[580px]:hidden";
const sellerGrid = "grid items-center gap-x-2 grid-cols-[14px_minmax(0,1fr)_104px_70px_60px_62px_60px_64px_42px] @max-[720px]:grid-cols-[14px_minmax(0,1fr)_10px_70px_60px_62px_60px_64px_42px] @max-[580px]:grid-cols-[14px_minmax(0,1fr)_auto]";
/** In the place of a number that is on its way. */
const Bone = ({ w }: { w: number }) => <span role="img" aria-label="loading" className="tz-bone" style={{ width: w }} />;

/** Antseed's sticker: auditors asked the seller and found the model it names, or another, or only a wrong count of tokens. */
const CHECKS = { same: ["Verified model", "text-ok"], diff: ["Different model", "text-warn"], tokens: ["Token count off", "text-warn"] } as const;
const ModelCheck = ({ found }: { found: keyof typeof CHECKS }) => (
  <span className={`flex items-center gap-1.5 whitespace-nowrap ${CHECKS[found][1]}`}>
    {found === "same" ? <span className="mx-[2px] h-1.5 w-1.5 flex-none rounded-full bg-current" /> : <TriangleAlert size={10} strokeWidth={2} className="flex-none" aria-hidden="true" />}
    <span className={dotOnly}>{CHECKS[found][0]}</span></span>
);

/** What the auditors found, in a sentence. */
function auditSaid(f: SellerFact | undefined, audited: boolean | null | undefined): string {
  const a = f?.audit, on = a?.at ? `, checked ${new Date(a.at * 1000).toLocaleDateString("en-US", { month: "short", day: "numeric" })}` : "";
  const test = a?.asked != null ? `: ${a.wrong} of ${a.asked} test answers wrong, the real model gets up to ${a.usual}` : "";
  if (f?.check === "same") return `Verified${test}${on}.`;
  if (f?.check === "diff") return `Very likely another model than it names${test}${on}.`;
  if (f?.check === "tokens") return `Answers like the model it names, but counts input tokens differently${on}. You pay by that count.`;
  if (audited === false) return "Antseed’s auditors don’t check this model yet.";
  return a?.state === "expired" ? "Its last check has expired." : a?.state === "undetermined" ? "Checked, but too few usable answers to tell."
    : a?.state === "unconfirmed" ? "Checked, but not confirmed by enough auditors." : audited ? "No check of this seller yet." : "Not known.";
}

/** One seller in sentences: what its numbers are made of. */
function SellerSaid({ s, f, costs, audited, told }: { s: Seller; f?: SellerFact; costs: SellerCosts | null | undefined; audited?: boolean | null; told: boolean }) {
  const w = costs?.waits[s.model], score = costs?.costs[s.model], [input, read, out] = s.prices ?? [null, null, null];
  const first = s.first_token_ms == null ? null : s.first_token_ms / 1000, channel = w && first != null && s.tps ? w.seconds - first - 400 / s.tps : 0;
  const parts = [first != null && `${first.toFixed(1)} s to the first word`, s.tps != null && `${s.tps} tokens a second`, channel > 4 && channel < 6 && "5 s to open a payment channel the first time"].filter(Boolean).join(", ");
  const line = (name: string, said: React.ReactNode) => said && <><dt className="text-faint">{name}</dt><dd className="min-w-0 text-muted">{said}</dd></>;
  return <dl className="grid grid-cols-[72px_minmax(0,1fr)] gap-x-2 gap-y-0.5 @max-[400px]:grid-cols-[58px_minmax(0,1fr)]">
    {line("Model", audited == null && !told ? "Asking whether it was checked…" : auditSaid(f, audited))}
    {line("Agent call", f?.pending || (!f && !told) ? "Asking for its cache rate…" : f?.per_m == null || input == null ? "" : f.per_m === 0 ? "Free." : `${f.guess ? "~" : ""}${usd(f.per_m)} per M of input, ${f.cached != null ? `${share(f.cached)} of it cached (${f.calls!.toLocaleString("en-US")} calls in 7 days)` : "if as much is cached as at other sellers (too few calls to tell)"}: ${read != null ? `${usd(read)} cached, ${usd(input)} new` : `${usd(input)}, cached or not`}, ${usd(out!)} output.`)}
    {line("Wait", w ? `${w.guess ? "~" : ""}${Math.round(w.seconds)} s for 400 tokens${w.guess ? ", a guess: its speed isn’t known" : parts && `: ${parts}`}.${s.success != null ? ` ${share(s.success)} of calls succeed.` : ""}` : parts && `${parts}.`)}
    {line("$/answer", score != null && w?.price != null && w.success ? `$${score.toFixed(4)} = (${usd(w.price)} price + ${Math.round(w.seconds)} s × $0.0002) ÷ ${share(w.success)} chance of success. Antseed’s score: it mostly rates speed.` : "")}
    {line("Also", [s.trust != null && `trust ${s.trust}`, s.context_window != null && `${s.context_window.toLocaleString("en-US")} context`, s.health && s.health !== "healthy" && s.health].filter(Boolean).join(", "))}
  </dl>;
}

/** One line a seller, each column an order, and below what is pointed at in words: a seller's numbers, or what a column
 * means. Its answers belong to one model on one gateway, and may arrive after the menu closed or another one opened. */
function SellerList({ current, pick }: { current: ModelChoice; pick: (model: string) => void }) {
  const [costs, setCosts] = useState<SellerCosts | null>(), [facts, setFacts] = useState<SellerFacts | null>(null), [told, setTold] = useState(false);
  const [by, sort] = useState<SellerSort>("cached"), [turn, setTurn] = useState(0), [look, setLook] = useState<string | null>(null);
  const list = useRef<HTMLDivElement>(null), held = useRef(false), late = useRef(false), finger = useRef(false), said = useId();
  // what arrives sorts the list again, but not under a pointer or the keyboard: a click would land on another seller
  const again = () => { late.current = held.current; if (!held.current) setTurn((n) => n + 1); };
  const hold = (on: boolean) => { held.current = on; if (!on && late.current) again(); };
  useEffect(() => {
    let here = true;
    core.sellerCosts(current.model, current.url ?? "").then((got) => { if (here) { setCosts(got); again(); } });
    const stop = core.sellerFacts(current.model, current.url ?? "", (got, done) => { if (here) { if (got) setFacts(got); setTold(done); if (done) again(); } }); // (one by one they fill in where they stand)
    return () => { here = false; stop(); };
  }, [current.model, current.url]);
  const sellers = current.sellers ?? [], of = (s: Seller) => facts?.sellers[s.model];
  const least = (s: Seller, by: SellerSort): number | null | undefined => {
    if (by === "cached") return of(s)?.pending ? null : of(s)?.per_m;
    if (by === "rate") return of(s)?.cached == null ? null : -of(s)!.cached!;
    if (by === "wait") return costs?.waits[s.model]?.seconds;
    return s.prices?.[by === "input" ? 0 : by === "read" ? 1 : 2];
  };
  // the unrounded numbers; ties and sellers nothing is known of keep the core's order, the latter last
  const rows = useMemo(() => [...sellers].map((s) => [s, least(s, by) ?? Infinity] as const).sort(([, a], [, b]) => (a === b ? 0 : a - b)).map(([s]) => s), [by, turn, current.sellers]);
  const shown = (s: Seller, by: SellerSort) => {
    const x = least(s, by), f = of(s);
    if (by === "wait" ? costs === undefined : (by === "cached" || by === "rate") && !told && (!f || f.pending)) return <Bone w={by === "cached" ? 50 : 26} />;
    if (x == null) return "—";
    if (by === "rate") return share(-x);
    if (by === "wait") return `${costs!.waits[s.model].guess ? "~" : ""}${Math.round(x)} s`;
    return x === 0 ? "free" : `${by === "cached" && f?.guess ? "~" : ""}${usd(x)}`;
  };
  const seller = sellers.find((s) => s.model === look), column = SELLER_SORTS.find(([id]) => id === (look ?? by)) ?? SELLER_SORTS.find(([id]) => id === by)!;
  // a list that moves under a resting mouse (the keyboard scrolled it) is not pointing: the words would leave the seller in focus
  const spot = useRef(""), where = (e: React.PointerEvent) => `${e.screenX},${e.screenY}`, moved = (e: React.PointerEvent) => where(e) !== spot.current, move = { onPointerMove: (e: React.PointerEvent) => { spot.current = where(e); } };
  const at = (id: string) => ({ onPointerEnter: (e: React.PointerEvent) => { if (moved(e)) setLook(id); }, onFocus: () => setLook(id) }), [have, all] = facts?.rates ?? [0, 0];
  // a finger cannot point: its first tap tells of the seller, the second picks it
  const tapped = useRef<string | null>(null), tap = (s: Seller) => { if (!finger.current || tapped.current === s.model) return pick(s.model); tapped.current = s.model; setLook(s.model); };
  return <>
    <div role="group" aria-label="Sort sellers" {...move} onPointerLeave={(e) => { if (moved(e)) setLook(null); }} className={`${sellerGrid} mt-1 flex-none border-t border-line-soft px-3 pb-1 pt-2 text-[11.5px] text-muted @max-[580px]:flex @max-[580px]:flex-wrap @max-[580px]:gap-x-3 @max-[580px]:gap-y-0.5`}>
      <span className={cardOff} /><span className={cardOff}>Seller</span><span className={cardOff}><span className={dotOnly}>Model</span></span><span className={cardOnly}>Sort by</span>
      {SELLER_SORTS.map(([id, name]) => <button key={id} role="menuitemradio" aria-checked={by === id} aria-describedby={said} disabled={id !== "cached" && !sellers.some((s) => least(s, id) != null)} {...at(id)}
        onClick={(e) => { e.currentTarget.focus(); sort(id); setLook(id); list.current?.scrollTo(0, 0); /* (Safari does not focus a clicked button: the arrows were lost) */ }}
        className={`-mx-1 justify-self-end whitespace-nowrap rounded-md px-1 py-0.5 disabled:text-faint ${by === id ? "bg-field font-medium text-ink" : "enabled:hover:bg-hover"}`}>{name}</button>)}
    </div>
    <div role="progressbar" aria-label="Cache rates" aria-hidden={told} aria-valuemin={0} aria-valuemax={all || undefined} aria-valuenow={all ? have : undefined} className={`mx-3 h-[2px] flex-none overflow-hidden rounded transition-opacity duration-300 ${told ? "opacity-0" : "bg-line"}`}>
      {have ? <i className="block h-full rounded bg-live transition-[width] duration-300" style={{ width: `${(100 * have) / all}%` }} /> : !told && <i className="tz-loading block h-full" />}
    </div>
    <div ref={list} onPointerDown={(e) => { finger.current = e.pointerType === "touch"; }} onPointerEnter={() => hold(true)} {...move} onPointerLeave={(e) => { hold(false); if (e.pointerType !== "touch" && moved(e)) setLook(null); }} onFocus={() => hold(true)} onBlur={() => hold(false)} className="min-h-[96px] flex-[1_999_auto] overflow-y-auto py-[3px]">
      {rows.map((s) => {
        const checked = current.seller_model ? current.seller_model === s.model : s.name === current.seller, f = of(s);
        // (a card's second line: what fits beside the sticker at 320 px)
        const w = costs?.waits[s.model], call = least(s, "cached");
        const few = by === "cached" ? [f?.cached != null && `${share(f.cached)} cached`, w && `${w.guess ? "~" : ""}${Math.round(w.seconds)} s`].filter(Boolean).join(", ") : call != null && `agent call ${f?.guess ? "~" : ""}${call ? usd(call) : "free"}`;
        return <button key={s.model} data-seller role="menuitemradio" aria-checked={checked} aria-describedby={said} {...at(s.model)} onClick={() => tap(s)}
          className={`${sellerGrid} mx-[5px] w-[calc(100%-10px)] rounded-md px-[7px] py-[5px] text-left text-[12px] tabular-nums hover:bg-hover ${look === s.model ? "bg-hover" : ""}`}>
          <span className="text-accent">{checked && <Check size={14} strokeWidth={1.75} />}</span>
          <span className="truncate text-[13px] text-ink">{s.name}</span>
          <span className="text-[11.5px] @max-[580px]:col-span-2 @max-[580px]:col-start-2 @max-[580px]:row-start-2 @max-[580px]:flex @max-[580px]:flex-wrap @max-[580px]:gap-x-2">
            {f?.check ? <ModelCheck found={f.check} /> : !told && facts?.audited == null && <span className={cardOff}><span className="@max-[720px]:hidden"><Bone w={64} /></span></span>}<span className={`text-muted ${cardOnly}`}>{few}</span></span>
          {SELLER_SORTS.map(([id]) => <span key={id} data-col={id} className={`justify-self-end ${by === id ? "font-medium text-ink @max-[580px]:col-start-3 @max-[580px]:row-start-1" : `text-muted ${cardOff}`}`}>{shown(s, id)}</span>)}
        </button>;
      })}
    </div>
    <div id={said} className="h-[136px] min-h-[66px] overflow-y-auto border-t border-line px-3 pb-1 pt-2 text-[11.5px] leading-[17px] @max-[580px]:h-[156px]">
      {seller ? <><div className="mb-0.5 truncate text-[12.5px] font-medium text-ink">{seller.name}</div><SellerSaid s={seller} f={of(seller)} costs={costs} audited={facts?.audited} told={told} /></>
        : <><div className="mb-0.5 text-[12.5px] font-medium text-ink">{column[1]}</div><p className="text-muted">{column[2]}</p>
          <p role="status" className="mt-1 flex items-center gap-1.5 text-faint">{!told ? <><LoaderCircle size={11} strokeWidth={2} className="flex-none animate-spin text-live" aria-hidden="true" />{have ? `Reading cache rates: ${have} of ${all} sellers` : "Reading model checks and cache rates…"}</>
            : !facts ? "Antseed’s explorer didn’t answer: no model checks or cache rates." : facts.audited === false ? "Antseed’s auditors don’t check this model yet, so no seller of it is verified." : matchMedia("(hover: none)").matches ? "Tap a seller to see what its numbers are made of, and once more to use it." : "Point at a seller to see what its numbers are made of."}</p></>}
    </div>
  </>;
}

/** An Antseed model's seller: any (its gateway picks one a call, at that seller's price) or one pinned, as Antseed
 * Desktop's "Pin a seller". Shown only on an Antseed model; picking switches the model to the seller's id. */
export function SellerPill({ composer: c, word: said }: { composer: ComposerBag; word?: boolean }) {
  const [open, setOpen] = useState(false);
  const current = currentOf(c);
  if (!current?.sellers?.length || c.sendBlocked) return null;
  const pick = (model: string) => {
    setOpen(false);
    const seller = current.sellers?.find((s) => s.model === model);
    c.onPickModel?.({ ...current, model, price: seller?.price ?? current.price, seller: seller?.name, seller_model: seller?.model });
    toBox();
  };
  const radio = `${menuRow} items-start py-[6px]`;
  return (
    <span className={said ? wordAt : "relative"}>
      <button tabIndex={0} disabled={c.busy || !c.onPickModel} onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} title="Antseed seller" className={said ? word : pill}>
        {said ? <span className={cutWord}>{sellerOf(c)}</span> : <>
        <Store size={14} strokeWidth={1.5} /><span className="max-w-[12rem] truncate">{current.seller ?? "Any seller"}</span><ChevronDown size={13} strokeWidth={1.5} className="text-faint" /></>}
      </button>
      {open && (
        <Menu onClose={() => setOpen(false)} width={748} height={620} least={440} className="@container flex flex-col overflow-hidden">
          <button role="menuitemradio" aria-checked={!current.seller} onClick={() => pick(current.model)} className={radio}>
            <span className="mt-0.5 w-3.5 flex-none text-accent">{!current.seller && <Check size={14} strokeWidth={1.75} />}</span>
            <span><span className="block text-ink">Any seller</span><span className="block text-[11.5px] text-faint">The gateway picks one a call, billed at that seller's price</span></span>
          </button>
          <SellerList key={`${current.url}|${current.model}`} current={current} pick={pick} />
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
      <button tabIndex={0} disabled={c.busy || !c.onPickEffort || efforts.length < 2} onClick={() => { c.onModels?.(); setOpen(!open); }} aria-haspopup="menu" aria-expanded={open} title="Effort" className={pill}>
        <Gauge size={14} strokeWidth={1.5} />{c.session.effort}
      </button>
      {open && <EffortMenu efforts={efforts} current={c.session.effort} onClose={() => setOpen(false)} onPick={(e) => { setOpen(false); c.onPickEffort?.(e); toBox(); }} />}
    </span>
  );
}

/** The message sent by itself later (lib/automations.ts): the times one mostly wants, one of one's own, or again and again. */
export function LaterButton({ composer: c }: { composer: ComposerBag }) {
  const [open, setOpen] = useState(false), now = new Date(), day = (add: number, h: number) => Math.floor(new Date(now.getFullYear(), now.getMonth(), now.getDate() + add, h).getTime() / 1000);
  const later = c.later;
  if (!later) return null;
  const row = (label: string, hint: string, when: When | null | "repeat") => (
    <button role="menuitem" onClick={() => { setOpen(false); later.send(when); }} className={menuItem}><span className="flex-1">{label}</span><span className="text-[11.5px] tabular-nums text-faint">{hint}</span></button>);
  return (
    <span className="relative">
      <button tabIndex={0} disabled={!later.ready} onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} aria-label="Send later" title={later.ready ? "Send later, or again and again" : "Send later: write the message first"} className="block rounded-full px-2 py-[3px] text-muted hover:bg-hover disabled:opacity-40"><Clock size={14} strokeWidth={1.5} /></button>
      {open && <Menu onClose={() => setOpen(false)} width={292}>
        {later.resetAt ? row("When the 5-hour limit resets", timeSaid(new Date(later.resetAt * 1000)), { kind: "reset" }) : null}
        {now.getHours() < 18 && row("This evening", timeSaid(new Date(day(0, 19) * 1000)), { kind: "once", at: day(0, 19) })}
        {row("Tomorrow morning", timeSaid(new Date(day(1, 9) * 1000)), { kind: "once", at: day(1, 9) })}
        <MenuRule />
        {row("Pick a time…", "", null)}{row("Repeat…", "", "repeat")}
      </Menu>}
    </span>
  );
}

export function AttachButton({ composer: c }: { composer: ComposerBag }) {
  return (
    <button tabIndex={0} disabled={!c.onPickFiles} onClick={() => c.onPickFiles?.().then(c.attach)} title={c.readOnly ? "Attachments — available in the desktop app" : "Attach files or images (or drop them on the window)"}
      className="rounded-full px-2 py-[3px] text-muted hover:bg-hover disabled:opacity-40"><Paperclip size={14} strokeWidth={1.5} /></button>
  );
}
