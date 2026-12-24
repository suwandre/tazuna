// Claude's questions with their choices, as the window (components/Approval.tsx) and the phone (phone/ask.tsx) answer them.
import { useState } from "react";

export type Question = { question: string; header: string; multi: boolean; options: { label: string; description: string }[] };

/** One after another: each picked from its choices, or answered in one's own words. `done` gets an answer for each. */
export function useQuestions(qs: Question[], done: (answers: string[]) => void) {
  const [n, setN] = useState(0), [picks, setPicks] = useState<Record<number, string[]>>({}), [own, setOwn] = useState<Record<number, string>>({}), [writing, setWriting] = useState(false);
  const at = Math.min(n, qs.length - 1), q = qs[at], picked = picks[at] ?? [], last = at === qs.length - 1;
  const said = (i: number) => (own[i] != null ? own[i].trim() : (picks[i] ?? []).join(", "));
  const to = (i: number) => { setN(i); setWriting(own[i] != null); };
  return {
    q, at, last, writing, own: own[at] ?? "", can: !!said(at),
    has: (label: string) => picked.includes(label),
    pick: (label: string) => setPicks({ ...picks, [at]: !q.multi ? [label] : picked.includes(label) ? picked.filter((p) => p !== label) : [...picked, label] }),
    write: (t: string) => setOwn({ ...own, [at]: t }),
    /** one's own words instead of the choices, or the choices again */
    turn: () => { const { [at]: _, ...rest } = own; setWriting(!writing); setOwn(writing ? rest : { ...own, [at]: "" }); },
    back: () => to(at - 1),
    go: () => { if (!said(at)) return; if (last) done(qs.map((_, i) => said(i))); else to(at + 1); },
  };
}
