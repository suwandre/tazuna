// Before something dear is made: what it will be told, how long and how large it gets, and what that costs. The price follows
// every choice, so the answer is to a sum and not to a promise.
import { Film } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { askPrice, type MakeAsk as Ask } from "../lib/making";
import { usd } from "../lib/types";
import { accentButton, menuItem, PopMenu, quietButton, Segmented } from "./Controls";

export function MakeAsk({ ask, from, onAnswer, onLimit }: { ask: Ask; /** what it asks from, in dollars */ from: number | null; onAnswer: (yes: boolean, how: Pick<Ask, "brief" | "model" | "secs" | "size">) => void; onLimit: () => void }) {
  const [brief, setBrief] = useState(ask.brief), [model, setModel] = useState(ask.model), [secs, setSecs] = useState(ask.secs), [size, setSize] = useState(ask.size), [at, setAt] = useState<{ x: number; y: number } | null>(null), word = useRef<HTMLButtonElement>(null);
  // (nothing answers in its first moment: a key or a click meant for something else would pay)
  const [ready, setReady] = useState(false);
  useEffect(() => { const t = setTimeout(() => setReady(true), 600); return () => clearTimeout(t); }, []);
  const m = ask.models.find((x) => x.id === model)!, price = askPrice({ models: ask.models, model, secs, size }), how = { brief, model, secs, size };
  const take = (id: string) => { const n = ask.models.find((x) => x.id === id)!; setModel(id); if (!n.secs.includes(secs)) setSecs(n.secs[0]); if (!(size in n.price)) setSize(Object.keys(n.price)[0]); setAt(null); };
  return (
    <div data-asking className="tz-enter mx-auto mb-2 w-full max-w-[756px] px-7">
      <div role="group" aria-label="Make this video?" className="rounded-lg border border-[color-mix(in_srgb,var(--warn)_55%,var(--line-strong))] bg-card px-3.5 py-3 shadow-[var(--shadow-composer)]">
        <div className="mb-2 flex items-baseline gap-2 text-[13px] font-medium text-ink">
          <Film size={15} strokeWidth={1.5} className="flex-none translate-y-[2.5px] text-warn" /><span className="min-w-0 flex-1">Make this video?</span>
          <span className="flex-none text-[12px] font-normal text-muted">Paid to {m.via}, not part of your plan</span>
        </div>
        <textarea value={brief} onChange={(e) => setBrief(e.target.value)} aria-label="What the model is told" title="What the model is told. Change it as you like" spellCheck={false}
          className="mb-2.5 block max-h-[9rem] w-full resize-none rounded-md border border-transparent bg-field px-2.5 py-2 text-[13px] leading-[1.55] text-ink outline-none [field-sizing:content] hover:border-line-strong focus:border-accent" />
        <div className="mb-3 flex flex-wrap items-center gap-x-3 gap-y-2">
          <Segmented label="How long" value={String(secs)} options={m.secs.map((s) => [String(s), `${s} s`] as const)} onChange={(v) => setSecs(Number(v))} />
          {Object.keys(m.price).length > 1 && <Segmented label="How large" value={size} options={Object.keys(m.price).map((s) => [s, s] as const)} onChange={setSize} />}
          <span className="text-[13px] text-muted">{Object.keys(m.price).length > 1 ? "" : `${size} `}with <button ref={word} type="button" aria-haspopup="menu" aria-expanded={!!at} onClick={() => { const r = word.current!.getBoundingClientRect(); setAt(at ? null : { x: r.left, y: r.bottom + 6 }); }} className="tz-word cursor-pointer whitespace-nowrap">{m.name}</button></span>
          {at && <PopMenu at={at} anchor={word.current} label="Which model" onClose={() => setAt(null)}>{ask.models.map((x) => (
            <button key={x.id} role="menuitem" onClick={() => take(x.id)} className={menuItem}><span className="min-w-0 flex-1"><span className={`block ${x.id === model ? "font-medium" : ""}`}>{x.name}</span><span className="block text-[11.5px] text-faint">through {x.via}</span></span>
              <span className="flex-none text-right text-[12px] tabular-nums text-muted">{!x.secs.includes(secs) && <span className="block text-[11.5px] text-faint">{x.secs[0]} s</span>}{usd(askPrice({ models: ask.models, model: x.id, secs: x.secs.includes(secs) ? secs : x.secs[0], size: size in x.price ? size : Object.keys(x.price)[0] }))}</span></button>))}</PopMenu>}
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          <button type="button" disabled={!ready || !brief.trim()} onClick={() => onAnswer(true, how)} className={`${accentButton} py-1! tabular-nums`}>Make it for about {usd(price)}</button>
          <button type="button" disabled={!ready} onClick={() => onAnswer(false, how)} className={`${quietButton} py-1!`}>Not now</button>
          <span className="flex-1" />
          <button type="button" onClick={onLimit} className="rounded px-1 text-[11.5px] text-faint hover:bg-hover hover:text-ink">{from ? `It asks from ${usd(from)}` : "It always asks"}</button>
        </div>
      </div>
    </div>
  );
}
