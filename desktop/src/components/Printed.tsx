import { useMemo } from "react";
import { parts } from "../lib/ansi";

/** What a command printed, in its own colours (lib/ansi.ts), without the empty lines around it. */
export function Printed({ text }: { text: string }) {
  const all = useMemo(() => {
    const ps = parts(text);
    for (; ps.length; ps.shift()) if (ps[0].text = ps[0].text.replace(/^\s*\n/, "")) break;
    for (; ps.length; ps.pop()) if (ps[ps.length - 1].text = ps[ps.length - 1].text.trimEnd()) break;
    return ps;
  }, [text]);
  return <>{all.map((p, i) => (p.color || p.bold || p.dim || p.italic || p.line ? <span key={i} style={{ color: p.color ?? (p.dim ? "var(--faint)" : undefined), fontWeight: p.bold ? 600 : undefined, fontStyle: p.italic ? "italic" : undefined, textDecoration: p.line }}>{p.text}</span> : p.text))}</>;
}
