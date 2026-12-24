// A conversation as this phone has it, put together from what the computer sends (src/phone/view.rs `news`): only what
// changed comes, and a reply that streams comes as the words added.
import type { View, ViewBlock } from "../src/lib/tazuna.ts";
import type { Msg } from "./net.ts";

/** `blocks` begin at the conversation's block `base`: older ones come when they are asked for. */
export type Talk = { top: Omit<View, "blocks"> & { /** what it changed since it was opened in a terminal, which counts no turns */ files?: { path: string; added: number; removed: number }[] }; blocks: ViewBlock[]; base: number };

/** What a conversation changed: how many files, the lines added and those taken out. */
export function touched(top?: Talk["top"]) {
  const now = top?.files ?? [], here = new Set(now.map((f) => f.path)), all = [...(top?.changes ?? []).filter((x) => !x.undone).flatMap((x) => x.files).filter((f) => !here.has(f.path)), ...now];
  return { files: new Set(all.map((f) => f.path)).size, added: all.reduce((n, f) => n + (f.added ?? 0), 0), removed: all.reduce((n, f) => n + (f.removed ?? 0), 0) };
}

/** `old` with `m` (a `view`) put in. Null: the two do not fit together, and it has to be opened again. */
export function apply(old: Talk | null, m: Msg): Talk | null {
  const base: number = m.base, was = !m.whole && old?.base === base ? old : null;
  const top = { ...was?.top, ...m.top } as Talk["top"];
  if (m.from == null) return was && { ...was, top };
  const n = m.from - base, blocks = was ? was.blocks.slice(0, n) : [];
  if (blocks.length < n) return null;
  if (m.add != null) {
    const last = blocks[n - 1] as { text?: string } | undefined;
    if (typeof last?.text !== "string") return null;
    blocks[n - 1] = { ...last, text: last.text + m.add } as ViewBlock;
  }
  return { top, blocks: blocks.concat(m.blocks), base };
}
