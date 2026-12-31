// What the phone shows, and what it does: one object, drawn again when it changes.
import { useLayoutEffect, useReducer } from "react";
import type { Accounts, SearchHit, View } from "../src/lib/tazuna";
import type { StartPick } from "../src/lib/startPick";
import { findChats } from "./core.ts";
import { dataOf, done, ready, tidy, type Att } from "./files";
import { forget, get, keepOutbox, put, putTalk } from "./keep";
import { Disconnected, Line, type Msg, type Pc, type State } from "./net.ts";
import type { Loaded } from "./pictures";
import type { Goes } from "./say";
import { makeMe, type Me } from "./seal.ts";
import { apply, type Talk } from "./state.ts";
import { anew, looked, tellHow } from "./tell";

/** A question tazuna waits on (main.rs `asking_view`). */
export type Asking = NonNullable<View["asking"]> & { id: string };
/** How a running conversation stands (link.rs `brief`). */
export type Brief = { id: string | null; ids: string[]; of?: string | null; dir: string; model: string; effort: string; mode: string; busy: boolean; stopping?: boolean; paused?: { window: string; until: number } | null; asking?: Asking | null; last: string; said?: string | null;
  doing?: { name: string; input: Record<string, unknown> | null } | null; ended_at?: number | null; ok?: boolean | null; secs?: number | null; files: number; title: string };
/** `handle`: its ID, which a message can name it by (lib/chats.tsx; core 0.26 on). */
export type Row = { id: string; ids: string[]; dir: string; title: string; at: number; n: number; model: string; handle?: string };
export type Home = { pc: string; v: string; /** reached while tazuna is closed there too */ stays?: boolean; running: Brief[]; list: Row[]; limits?: { used: [number, number]; at?: number | null; reset?: number | null } | null; accounts?: Accounts | null; read?: number | null; reading?: boolean;
  start?: StartPick | null; may?: "read" | "write" };
export type Choice = { model: string; label: string; provider: string; url?: string | null; key_env?: string | null; efforts: string[]; price?: string };
export type Sum = { in: number; cached: number; out: number; paid: number; plan: number };
export type Spent = { day: Sum; week: Sum; month: Sum };
/** A message on its way: `id` so that it arrives once, however often it is sent. */
export type Waiting = { id: string; pc: string; c: string; dir: string | null; text: string; model?: StartPick | null; fresh?: boolean; attempted?: boolean; at: number; files?: Att[] };
type Unaddressed = Omit<Waiting, "pc">;
const READ_ONLY = "This phone may only read. You can change that on your computer.";
export type Place = { page: "home" | "pair" | "search" } | { page: "talk" | "review"; c: string; dir: string | null };
export type Sheet = { is: "place" | "model" | "pc" | "tell" | "more" | "use" | "mode" | "step" | "outbox"; step?: string };

const uid = () => { const b = crypto.getRandomValues(new Uint8Array(12)); return [...b].map((x) => x.toString(36).padStart(2, "0")).join(""); };
const saved = <T>(k: string, none: T): T => { try { return JSON.parse(localStorage.getItem(k) ?? "null") ?? none; } catch { return none; } };
const save = (k: string, v: unknown) => { try { localStorage.setItem(k, JSON.stringify(v)); } catch { /* full, or none in a private tab */ } };
// A tap (and a Safari click) need not focus the button that opened the sheet.
let trigger: HTMLElement | null = null;
addEventListener("click", (e) => {
  const from = e.target instanceof Element ? e.target.closest<HTMLElement>("button") : null;
  trigger = from;
  setTimeout(() => { if (trigger === from) trigger = null; }, 0);
}, true);
export const sameTalk = (b: { ids: string[]; of?: string | null }, c: string) => b.ids.includes(c) || b.of === c;

class App {
  ready = false;
  me: Me | null = null;
  pcs: Pc[] = [];
  pc: Pc | null = null;
  state: State = "connecting";
  /** said by the computer as it refused: a phone removed there */
  why: string | null = null;
  /** when the computer was heard last */
  heard = 0;
  home: Home | null = null;
  at: Place = { page: "home" };
  /** which way the last change of page went, for its movement */
  going: "" | "in" | "back" = "";
  sheet: Sheet | null = null;
  talks = new Map<string, Talk>();
  queue: Waiting[] = [];
  unaddressed: Unaddressed[] = [];
  /** gone, and not yet in the conversation as the computer shows it; `had`: how often its words were there already */
  sent: (Waiting & { had: number })[] = [];
  drafts: Record<string, string> = {};
  /** pictures and files in the box, by the conversation, and how many are just being made ready */
  atts: Record<string, Att[]> = {};
  making = 0;
  /** how much of its files the computer has, by the message */
  there: Record<string, number> = {};
  sending: string | null = null;
  /** where and on what a new conversation starts */
  place: string | null = null;
  pick: StartPick | null = null;
  get readOnly() { return this.home?.may === "read"; }
  models: Choice[] | null = null;
  spent: Spent | null = null;
  /** questions answered here, until the computer says so */
  answered = new Set<string>();
  toast: { text: string; n: number } | null = null;
  /** Closes what lies over everything (a picture): back does that first. */
  over: (() => void) | null = null;
  /** how far the home screen was scrolled */
  scrolled = 0;
  private line: Line | null = null;
  private draws = new Set<() => void>();
  private freshHome = false;
  private told = 0;

  watch(f: () => void) { this.draws.add(f); return () => void this.draws.delete(f); }
  draw = () => { for (const f of [...this.draws]) f(); };
  sheetFrom: HTMLElement | null = null;
  set(v: Partial<App>) {
    if (v.sheet && !this.sheet) this.sheetFrom = trigger ?? (document.activeElement instanceof HTMLElement ? document.activeElement : null);
    Object.assign(this, v); this.draw();
  }

  async start() {
    try {
      this.me = (await get<Me>("me")) ?? null;
      this.pcs = (await get<Pc[]>("pcs")) ?? [];
      const out = await get<{ queue: Waiting[]; unaddressed: Unaddressed[] }>("outbox"), old = (await get<Unaddressed[]>("queue")) ?? [];
      this.queue = (out?.queue ?? []).filter((w) => this.pcs.some((p) => p.id === w.pc));
      this.unaddressed = [...(out?.unaddressed ?? []), ...old];
      if (!out || old.length) {
        // Old drafts and attachments did not belong to a particular computer either.
        const drafts = saved<Record<string, string>>("drafts", {}), files = saved<Record<string, Att[]>>("atts", {});
        this.unaddressed.push(...[...new Set([...Object.keys(drafts), ...Object.keys(files)])].filter((c) => drafts[c] || files[c]?.length)
          .map((c) => ({ id: uid(), c, dir: null, text: drafts[c] ?? "", files: files[c], at: Date.now() })));
        await this.keepQueue(true);
        save("drafts", {}); save("atts", {});
      }
    } catch { /* a private tab keeps nothing: it pairs, and forgets when it is closed */ }
    if (!this.me) { this.me = await makeMe(); await put("me", this.me).catch(() => {}); }
    void tidy([...this.queue, ...this.unaddressed].flatMap((w) => w.files ?? []).concat(this.pcs.flatMap((p) => Object.values(saved<Record<string, Att[]>>(`atts:${p.id}`, {})).flat())).map((f) => f.id)).catch(() => {});
    const last = saved<string | null>("pc", null), pc = this.pcs.find((p) => p.id === last) ?? this.pcs[0] ?? null;
    if (pc) await this.use(pc); else this.at = { page: "pair" };
    this.set({ ready: true });
  }

  /** Connects to `pc`, and shows what is kept of it until it answers. */
  async use(pc: Pc) {
    this.keep();
    this.line?.close();
    save("pc", pc.id);
    history.replaceState(null, "");
    const talks = new Map<string, Talk>();
    Object.assign(this, { pc, home: null, heard: 0, state: "connecting", why: null, talks, spent: null, models: null, at: { page: "home" }, sheet: null, going: "", scrolled: 0,
      drafts: saved(`drafts:${pc.id}`, {}), atts: saved(`atts:${pc.id}`, {}), place: saved(`place:${pc.id}`, null), pick: saved(`pick:${pc.id}`, null) });
    this.answered.clear();
    this.freshHome = false;
    this.told = 0;
    const line = new Line(pc, this.me!, (m) => { if (this.line === line) this.got(m); }, (s, why) => { if (this.line === line) this.stands(s, why); });
    this.line = line;
    this.draw();
    const kept = await get<{ home: Home; heard: number }>(`home:${pc.id}`).catch(() => undefined);
    if (this.line === line && !this.home && kept) this.set({ home: kept.home, heard: kept.heard });
  }

  async added(pc: Pc) {
    this.pcs = [...this.pcs.filter((p) => p.id !== pc.id), pc];
    await put("pcs", this.pcs).catch(() => {});
    void navigator.storage?.persist?.().catch(() => {});
  }

  async remove(pc: Pc) {
    // (the computer takes this phone off its list, or, out of reach, at least cannot tell it anything any more)
    const active = pc.id === this.pc?.id ? this.line : null, tell = active && this.state === "on";
    if (tell) {
      // Let the host receive Disconnect before closing the old connection ourselves.
      const limit = setTimeout(() => active.close(), 1500);
      void active.ask({ op: "gone" }).catch(() => {}).finally(() => { clearTimeout(limit); active.close(); });
    } else { active?.close(); void anew().catch(() => {}); }
    this.pcs = this.pcs.filter((p) => p.id !== pc.id);
    const files = Object.values(saved<Record<string, Att[]>>(`atts:${pc.id}`, {})).flat();
    for (const w of this.queue) if (w.pc === pc.id) files.push(...(w.files ?? []));
    this.queue = this.queue.filter((w) => w.pc !== pc.id);
    this.sent = this.sent.filter((w) => w.pc !== pc.id);
    files.forEach((f) => done(f.id));
    try {
      for (const k of ["atts", "drafts", "place", "pick", "diff"]) localStorage.removeItem(`${k}:${pc.id}`);
      for (const k of Object.keys(localStorage)) if (k.startsWith(`notes:${pc.id}:`)) localStorage.removeItem(k);
    } catch { /* a private tab may keep nothing */ }
    if (pc.id === this.pc?.id) {
      this.line = null;
      this.pc = null;
      if (this.pcs[0]) void this.use(this.pcs[0]);
      else this.set({ home: null, at: { page: "pair" }, sheet: null, going: "back" });
    } else this.draw();
    await Promise.all([put("pcs", this.pcs), this.keepQueue(), forget(pc.id)]).catch(() => {});
  }

  private stands(s: State, why?: string) {
    if (s !== "on" && this.state === "on") { this.heard = Date.now(); this.keep(); }
    this.why = why ?? (s === "on" ? null : this.why);
    this.state = s;
    this.freshHome = false;
    if (s === "on") {
      this.heard = Date.now();
      if (document.visibilityState === "hidden") this.line?.send({ op: "seen", on: false });
      this.look();
      void tellHow().catch(() => {});
    }
    this.draw();
  }

  private got(m: Msg) {
    this.heard = Date.now();
    if (m.t === "home") {
      const { t: _, ...v } = m;
      this.home = { ...this.home, ...v } as Home;
      this.freshHome = true;
      void this.flush();
      const open = new Set(this.home.running.map((r) => r.asking?.id));
      for (const id of this.answered) if (!open.has(id)) this.answered.delete(id);
      looked(this.home.running.filter((r) => r.asking && !this.answered.has(r.asking.id)).length);
      // (iOS ends a page without a word: what was heard is kept now and then)
      if (Date.now() - this.told > 60_000) { this.told = Date.now(); this.keep(); }
    } else if (m.t === "view") {
      const n = apply(this.talks.get(m.c) ?? null, m);
      if (n) { this.talks.set(m.c, n); this.arrived(m.c, n); } else if ("c" in this.at && this.at.c === m.c) this.look();
    } else if (m.t === "back") {
      // not taken: its words go back into the box
      const c = typeof m.c === "string" ? m.c : "c" in this.at ? this.at.c : "", pc = this.pc!.id;
      this.sent = this.sent.filter((w) => w.pc !== pc || w.c !== c || w.text !== m.text);
      this.draft(c, [m.text, this.drafts[c]].filter(Boolean).join("\n"));
    } else if (m.t === "way") {
      // the computer is reached another way from now on: kept, and taken when this connection ends
      if (this.pc && this.pc.url !== m.url) { this.pc.old = this.pc.url; this.pc.url = m.url; void put("pcs", this.pcs).catch(() => {}); }
    } else if (m.t === "lost") {
      this.say(m.why);
      if ("c" in this.at && this.at.c === m.c && !this.talks.has(m.c)) this.go({ page: "home" }, "back");
    }
    this.draw();
  }

  /** Messages sent from here that the conversation now has. */
  private arrived(c: string, t: Talk) {
    const n = (text: string) => prompts(t, text);
    this.sent = this.sent.filter((w) => w.pc !== this.pc?.id || w.c !== c || n(w.text) <= w.had);
  }

  /** The conversation on screen, asked for as it is now. */
  private look() {
    if ("c" in this.at && !this.at.c.startsWith("here-")) this.line?.send({ op: "open", c: this.at.c, dir: this.at.dir });
    else this.line?.send({ op: "home" });
  }

  go(at: Place, going: App["going"], push = going === "in") {
    if ("c" in this.at) this.keep();
    const same = "c" in at && "c" in this.at && at.c === this.at.c;
    Object.assign(this, { at, going, sheet: null });
    if (push) history.pushState({ ...at, pc: this.pc?.id }, "");
    if (!same) this.look();
    if ("c" in at && !this.talks.has(at.c) && this.pc) {
      const talks = this.talks;
      void get<Talk>(`talk:${this.pc.id}:${at.c}`).then((t) => { if (t && this.talks === talks && !talks.has(at.c)) { talks.set(at.c, t); this.draw(); } }).catch(() => {});
    }
    this.draw();
  }
  /** Where a notification leads that was tapped. */
  async goes(to: Goes, going: App["going"] = "in") {
    const pc = to.p ? this.pcs.find((p) => p.id === to.p) : this.pc;
    if (!pc) return;
    if (pc.id !== this.pc?.id) await this.use(pc);
    if (pc.id !== this.pc?.id) return;
    if (to.c) this.go({ page: "talk", c: to.c, dir: to.d ?? null }, "c" in this.at && this.at.c === to.c ? "" : going, true);
    else if (to.use) this.set({ sheet: { is: "use" } });
  }
  /** Back, as the arrow, the edge swipe and Android's button do it. */
  back() { if (history.state?.page) history.back(); else this.go({ page: "home" }, "back"); }

  /** What is on screen kept, to be read while the computer is away. */
  keep() {
    if (!this.pc) return;
    if (this.home) void put(`home:${this.pc.id}`, { home: this.home, heard: this.heard }).catch(() => {});
    const t = "c" in this.at && this.talks.get(this.at.c);
    if (t) void putTalk(this.pc.id, (this.at as { c: string }).c, t).catch(() => {});
  }

  draft(c: string, text: string) {
    if (text) this.drafts[c] = text; else delete this.drafts[c];
    if (this.pc) save(`drafts:${this.pc.id}`, this.drafts);
    // (a short note has been read once one writes on)
    if (text && this.toast) this.set({ toast: null });
  }

  say(text: string) {
    const n = (this.toast?.n ?? 0) + 1;
    this.set({ toast: { text, n } });
    setTimeout(() => { if (this.toast?.n === n) this.set({ toast: null }); }, 4500);
  }

  // What is done at the computer

  send(text: string): void;
  send(text: string, intent: { pc: string; c: string; dir: string | null }): boolean;
  send(text: string, intent?: { pc: string; c: string; dir: string | null }) {
    const pc = this.pc?.id;
    if (!pc || (intent && intent.pc !== pc) || this.readOnly) return false;
    const at = intent ?? this.at, fresh = !("c" in at), id = uid(), box = fresh ? "" : at.c, files = intent ? undefined : this.atts[box];
    const w: Waiting = { pc, ...(fresh ? { id, c: `here-${id}`, dir: this.place, text, model: this.starts(), fresh, at: Date.now() } : { id, c: at.c, dir: at.dir, text, at: Date.now() }), ...(files?.length && { files }) };
    if (!intent) this.hold(pc, box, []);
    this.queue = [...this.queue, w];
    void this.keepQueue().catch(() => this.say("This phone could not save the outbox."));
    if (fresh) this.go({ page: "talk", c: w.c, dir: w.dir }, "in"); else this.draw();
    void this.flush();
    return true;
  }
  private keepQueue(migrate = false) { return keepOutbox({ queue: this.queue, unaddressed: this.unaddressed }, migrate); }
  /** Old outbox items can be recovered as drafts, never sent automatically. */
  recover(w: Unaddressed, pc: string) {
    if (this.pc?.id !== pc || !this.unaddressed.includes(w)) return;
    this.inBox(pc, "", [w]);
    this.unaddressed = this.unaddressed.filter((q) => q !== w);
    void this.keepQueue().catch(() => {});
    this.set({ sheet: null });
  }
  unsend(w: Waiting) {
    if (w.pc !== this.pc?.id || this.sending === w.id || w.attempted || !this.queue.includes(w)) return;
    this.unsent(w);
    void this.keepQueue().catch(() => {});
    this.draw();
  }
  private unsent(w: Waiting) {
    const back = (q: Waiting) => q === w || (w.fresh && q.pc === w.pc && q.c === w.c);
    this.inBox(w.pc, w.fresh ? "" : w.c, this.queue.filter(back));
    this.queue = this.queue.filter((q) => !back(q));
    if (w.pc === this.pc?.id && w.fresh && "c" in this.at && this.at.c === w.c) {
      history.replaceState(null, "");
      this.go({ page: "home" }, "back");
    }
  }
  /** What was to go, in its own box again. */
  private inBox(pc: string, c: string, list: Unaddressed[]) {
    const drafts = this.pc?.id === pc ? this.drafts : saved<Record<string, string>>(`drafts:${pc}`, {});
    drafts[c] = [...list.map((w) => w.text), drafts[c]].filter(Boolean).join("\n");
    save(`drafts:${pc}`, drafts);
    const files = list.flatMap((w) => w.files ?? []);
    if (files.length) this.hold(pc, c, files, true);
  }
  private hold(pc: string, c: string, l: Att[], add = false) {
    const atts = this.pc?.id === pc ? this.atts : saved<Record<string, Att[]>>(`atts:${pc}`, {});
    if (l.length) atts[c] = add ? [...(atts[c] ?? []), ...l] : l; else delete atts[c];
    save(`atts:${pc}`, atts);
  }
  /** Files picked, or pasted, for the box of `c`. */
  async attach(c: string, files: File[]) {
    const pc = this.pc?.id;
    if (!pc || this.readOnly) return;
    this.set({ making: this.making + files.length });
    for (const f of files) {
      try { const a = await ready(f); if (this.pcs.some((p) => p.id === pc)) this.hold(pc, c, [a], true); else done(a.id); }
      catch (e) { if (this.pc?.id === pc) this.say((e as Error).message); }
      this.set({ making: this.making - 1 });
    }
  }
  detach(c: string, id: string) { if (this.pc) this.hold(this.pc.id, c, (this.atts[c] ?? []).filter((a) => a.id !== id)); done(id); this.draw(); }

  /** The files of a message there, and its text with their paths after it, as the window writes them. */
  private async carried(line: Line, w: Waiting): Promise<string> {
    const paths: string[] = [], files = w.files ?? [], all = files.reduce((n, f) => n + f.size, 0);
    let before = 0;
    for (const f of files) {
      const data = await dataOf(f.id);
      if (!data) throw new Error(`${f.name} is no longer on this phone. The message was not sent.`);
      const p = await line.file(f.id, f.name, data, (part) => { this.there[w.id] = (before + part * f.size) / all; this.draw(); });
      before += f.size;
      paths.push(`"${p}"`); // (in quotes a path at the end is a file that came along, whatever it is: types.ts `attachments`)
    }
    delete this.there[w.id];
    return [w.text, ...paths].filter(Boolean).join(" ");
  }

  /** What waits goes, one after another, each exactly once (`once`: the computer knows one it had already). */
  private async flush() {
    if (this.sending || !this.freshHome || this.readOnly || this.state !== "on" || !this.line) return;
    const line = this.line, w = this.queue.find((q) => q.pc === this.pc?.id);
    if (!w) return;
    const talks = this.talks;
    this.sending = w.id;
    this.draw();
    let c = w.c, text = w.text, retry = true;
    try {
      // A switch closes this Line. No part of this upload or send can use the next computer's Line.
      if (w.files) text = await this.carried(line, w);
      if (this.line !== line) throw new Disconnected();
      const had = talks.get(c);
      const n = had ? prompts(had, text) : 0;
      w.attempted = true;
      void this.keepQueue().catch(() => {});
      if (w.fresh) c = (await line.ask<{ c: string }>({ op: "start", dir: w.dir, text, model: w.model, once: w.id })).c;
      else await line.ask({ op: "talk", c, dir: w.dir, do: { op: "send", text }, once: w.id });
      if (!this.queue.includes(w)) return; // the computer was removed
      const t = talks.get(c);
      if (!t || prompts(t, text) <= n) this.sent = [...this.sent, { ...w, c, text, files: undefined, had: n }];
      w.files?.forEach((f) => done(f.id));
      // Later messages for this temporary ID belong to this computer alone.
      this.queue = this.queue.filter((q) => q !== w).map((q) => q.pc === w.pc && q.c === w.c ? { ...q, c, fresh: false } : q);
      if (w.fresh && this.pc?.id === w.pc && "c" in this.at && this.at.c === w.c) { this.at = { ...this.at, c }; history.replaceState({ ...this.at, pc: w.pc }, ""); this.look(); }
      await this.keepQueue().catch(() => {});
    } catch (e) {
      if (e instanceof Disconnected) {
        // No acknowledgement: keep both the destination and the once ID. A different selected computer may still have its own work.
        retry = this.line !== line;
      } else if (this.queue.includes(w)) {
        this.unsent(w);
        if (this.pc?.id === w.pc) this.say((e as Error).message);
        await this.keepQueue().catch(() => {});
      }
    } finally {
      delete this.there[w.id];
      this.sending = null;
      this.draw();
      if (retry || this.line !== line) void this.flush();
    }
  }

  /** `v` done in conversation `c`; said where it could not be. */
  async do(c: string, v: object): Promise<boolean> {
    if (this.readOnly) { this.say(READ_ONLY); return false; }
    try { await this.ask({ op: "talk", c, do: v }); return true; }
    catch (e) { this.say((e as Error).message); return false; }
  }
  async answer(c: string, asking: Asking, v: { allow: boolean; always?: boolean; answers?: string[] }) {
    this.answered.add(asking.id);
    this.draw();
    if (!(await this.do(c, { op: "answer", id: asking.id, ...v }))) { this.answered.delete(asking.id); this.draw(); }
  }
  ask<T>(v: object): Promise<T> { return this.line ? this.line.ask<T>(v) : Promise.reject(new Error("Your computer cannot be reached.")); }
  private pictures = new Map<string, Loaded>();
  /** A picture that an answer of `c` shows, or its size where it is larger than `most`. The last ones are kept while the page
   * is open: the computer says first whether one is still as it was. */
  async picture(c: string, path: string, most: number): Promise<Loaded | number> {
    type Piece = { of: number; type: string; when: number; at: number; data: string };
    const get = (more: object) => this.ask<Piece>({ op: "pic", c, path, ...more }), head = await get({ most: 0 }), key = `${c} ${path} ${head.when} ${head.of}`, had = this.pictures.get(key);
    if (had) return had;
    if (head.of > most) return head.of;
    const parts: Uint8Array<ArrayBuffer>[] = [];
    for (let at = 0; at < head.of;) {
      const p = await get({ at });
      if (p.when !== head.when || p.at <= at) throw new Error("It changed meanwhile.");
      parts.push(Uint8Array.from(atob(p.data), (x) => x.charCodeAt(0)));
      at = p.at;
    }
    const src = URL.createObjectURL(new Blob(parts, { type: head.type })), i = new Image();
    i.src = src;
    try { await i.decode(); } catch { URL.revokeObjectURL(src); throw new Error("This picture cannot be shown here."); }
    const got = { src, w: i.naturalWidth, h: i.naturalHeight };
    this.pictures.set(key, got);
    // (those let go may still be on the screen: their address ends with the page)
    if (this.pictures.size > 40) this.pictures.delete(this.pictures.keys().next().value!);
    return got;
  }
  older(c: string) { this.line?.send({ op: "more", c }); }
  read() { this.line?.send({ op: "accounts", again: true }); void this.usage(); }
  async usage() { try { this.set({ spent: await this.ask<Spent>({ op: "usage" }) }); } catch { /* as it was */ } }
  async catalog() { try { this.set({ models: await this.ask<Choice[]>({ op: "models" }) }); } catch (e) { this.say((e as Error).message); } }
  search(q: string) { return this.ask<SearchHit[]>({ op: "search", q }); }

  /** What a new conversation starts on: picked here, else what new ones start on at the computer. */
  starts() { return this.pick ?? this.home?.start ?? null; }
  picked(p: StartPick) { if (this.pc) save(`pick:${this.pc.id}`, p); this.set({ pick: p }); }
  placed(dir: string | null) { if (this.pc) save(`place:${this.pc.id}`, dir); this.set({ place: dir, sheet: null }); }

  /** The page came to the front, or went. */
  seen(on: boolean) {
    if (!on) this.keep();
    this.line?.send({ op: "seen", on });
    if (on) this.line?.wake();
  }
  again() { this.line?.wake(); }
}

const prompts = (t: Talk, text: string) => t.blocks.filter((b) => b.kind === "prompt" && b.text.trim() === text.trim()).length;

export const app = new App();
findChats((ids) => app.ask<unknown[]>({ op: "chats", ids }));
if (import.meta.env.DEV || location.search.includes("check")) Object.assign(window, { app });

/** The app, and drawn again when it changes. */
export function useApp() {
  const [, again] = useReducer((n: number) => n + 1, 0);
  // (it may have changed between this draw and now)
  useLayoutEffect(() => { again(); return app.watch(() => again()); }, []);
  return app;
}
