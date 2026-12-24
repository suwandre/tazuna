// A conversation as this phone has it, put together from what the computer sends (src/phone/view.rs `news`): only what
// changed comes, and a reply that streams comes as the words added.
import type { View, ViewBlock } from "../src/lib/tazuna.ts";
import type { Msg } from "./net.ts";

/** `blocks` begin at the conversation's block `base`: older ones come when they are asked for. */
export type Talk = { top: Omit<View, "blocks">; blocks: ViewBlock[]; base: number };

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
