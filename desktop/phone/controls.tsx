// In place of the window's components/Controls.tsx where a shared part takes something from it (vite.config.ts).
import { type ReactNode } from "react";

/** One of a few: the thumb goes to the one that is chosen. */
export function Segmented<T extends string>({ value, options, onChange, label }: { value: T; options: (readonly [T, ReactNode])[]; onChange: (v: T) => void; label: string; wrap?: boolean }) {
  const at = options.findIndex(([v]) => v === value), n = options.length;
  return (
    <span className="sg small" role="radiogroup" aria-label={label} style={{ gridTemplateColumns: `repeat(${n}, 1fr)` }}>
      <span className="th" aria-hidden="true" style={{ width: `calc((100% - 4px) / ${n})`, transform: `translateX(${at * 100}%)` }} />
      {options.map(([v, l]) => <button key={v} role="radio" aria-checked={v === value} onClick={() => onChange(v)}>{l}</button>)}
    </span>
  );
}
