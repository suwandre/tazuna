// What changed in the project since the last commit, and notes on its lines that go to the agent as one message.
import { useEffect, useState } from "react";
import { folds, isOn, letter, rowsOf, said, shown, statusOf, type Note, type Shown } from "../src/lib/review";
import type { Review as Data } from "../src/lib/tazuna";
import { app, useApp } from "./app";
import { Icon, nameOf, Parts } from "./bits";
import { In, Stay, Swap } from "./move";
import { Lines } from "./step";

/** Notes not sent yet stay, whatever is looked at in between. */
const kept = new Map<string, Note[]>();
let ids = 0;

export function Review({ c }: { c: string }) {
  const a = useApp(), [r, set] = useState<Data | null>(null), [failed, setFailed] = useState(""), [notes, setNotes] = useState(kept.get(c) ?? []), [open, setOpen] = useState<Record<string, boolean>>({}), [at, setAt] = useState<{ path: string; line: number; quote: string } | null>(null), [text, setText] = useState("");
  const read = () => a.ask<Data>({ op: "changes", c }).then((v) => { set(v); setFailed(v.error ?? ""); }, (e) => setFailed((e as Error).message));
  useEffect(() => { void read(); }, [c]);
  const change = (n: Note[]) => { kept.set(c, n); setNotes(n); };
  const files = r ? shown(r) : [], sum = files.reduce((n, f) => [n[0] + f.added, n[1] + f.removed], [0, 0]);
  const add = (f: Shown, i: number, k: number) => {
    const rows = rowsOf(f), n = rows.findIndex((x) => x.k === k && x.i === i), x = rows[n];
    if (!x) return;
    const old = notes.find((m) => isOn(m, f.path, x.line, x.quote));
    setText(old?.text ?? "");
    setAt({ path: f.path, line: x.line, quote: x.quote });
  };
  const save = () => {
    if (!at) return;
    const rest = notes.filter((m) => !isOn(m, at.path, at.line, at.quote));
    change(text.trim() ? [...rest, { id: ++ids, scope: "uncommitted", ...at, around: ["", ""], text: text.trim() }] : rest);
    setAt(null);
  };
  const send = () => { const m = letter(notes, r?.prefix ?? ""); change([]); history.back(); setTimeout(() => app.send(m), 30); };
  return (<>
    <header className="on"><button className="ib" aria-label="Back" onClick={() => a.back()}><Icon n="back" size={24} /></button>
      <span className="ti"><span className="cut">Changes</span><span className="sub cut">{r && !failed && <Parts of={[`${files.length} file${files.length === 1 ? "" : "s"}`, <><span className="p">+{sum[0]}</span> <span className="m">−{sum[1]}</span></>]} />}</span></span>
      <button className="ib" aria-label="Read again" onClick={() => void read()}><Icon n="again" size={19} /></button></header>
    <div className="scroll">
      {!r && !failed && <p className="empty">Reading the changes from your computer</p>}
      {failed && <p className="empty">{failed}</p>}
      {r && !failed && !files.length && <p className="empty">Nothing has changed since the last commit.</p>}
      {files.map((f) => {
        const why = folds(f), is = open[f.path] ?? !why, dir = f.path.slice(0, -nameOf(f.path).length).replace(/\/$/, ""), words = said(f);
        return (<section key={f.path}>
          <button className="file" aria-expanded={is} onClick={() => setOpen({ ...open, [f.path]: !is })}><b className="cut">{nameOf(f.path)}</b><span className="sub cut">{statusOf(f)[0] === "M" ? dir : `${dir ? `${dir}, ` : ""}${statusOf(f)[1]}`}</span>{!f.binary && <><span className="p">+{f.added}</span><span className="m">−{f.removed}</span></>}</button>
          <Stay>{is && <In key="d" way="grow"><div className="diff">{words && <p className="sub pad">{words}</p>}
            {f.pieces.map((p, k) => <div key={k} className="piece"><Lines p={p} on={(i) => add(f, i, k)} under={(i) => {
              const x = rowsOf(f).find((y) => y.k === k && y.i === i), here = x && at && at.path === f.path && at.line === x.line && at.quote === x.quote, note = x && notes.find((m) => isOn(m, f.path, x.line, x.quote));
              return <Stay>{here ? <In key="e" way="grow"><div className="note"><textarea autoFocus rows={2} aria-label="Your note" placeholder="Your note on this line" value={text} onChange={(e) => setText(e.currentTarget.value)} /><div className="acts"><button onClick={() => setAt(null)}>Cancel</button><button className="yes" onClick={save}>{text.trim() || !note ? "Keep" : "Remove"}</button></div></div></In>
                : note ? <In key="n" way="grow"><div className="note">{note.text}<div className="acts"><button onClick={() => change(notes.filter((m) => m !== note))}>Remove</button></div></div></In> : null}</Stay>;
            }} /></div>)}</div></In>}
            {!is && why && <In key="w" way="grow"><p className="sub pad">{why}</p></In>}</Stay>
        </section>);
      })}
      <div className="end-room" />
    </div>
    <div className="box"><button className="btn go wide" disabled={!notes.length} onClick={send}><Swap>{notes.length ? `Send ${notes.length} note${notes.length === 1 ? "" : "s"}` : "Tap a line to note something"}</Swap></button></div>
  </>);
}
