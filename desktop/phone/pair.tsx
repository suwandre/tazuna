// Connecting this phone to a computer: the link of the code it scanned, or the code typed. An iPhone gives a page on its
// Home Screen a store of its own, so there tazuna is put on it first, and connected from there.
import { useEffect, useRef, useState } from "react";
import { app, useApp } from "./app";
import { Icon, Mark } from "./bits";
import { In, Stay } from "./move";
import { connectNew, whereIs, type Pc } from "./net.ts";
import { unb64 } from "./seal.ts";

const nav = navigator as Navigator & { standalone?: boolean };
const iPhone = /iPhone|iPad|iPod/.test(navigator.userAgent) || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1), installed = nav.standalone === true || matchMedia("(display-mode: standalone)").matches;
/** The code a scanned link carries, after its `#`: it never leaves the phone with a request. `r`: the room of the relay. */
export const linked = () => { const p = new URLSearchParams(location.hash.slice(1)), c = p.get("c"); return c ? { secret: c, room: p.get("r") } : null; };
const site = `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}`;
const phoneName = () => { const u = navigator.userAgent, m = /Android[^;)]*;\s*([^;)]+?)(?:\s+Build|[;)])/.exec(u)?.[1]; return /iPhone/.test(u) ? "iPhone" : iPhone ? "iPad" : m && m !== "K" ? m : /Android/.test(u) ? "Android phone" : /Mac/.test(u) ? "Mac" : /Windows/.test(u) ? "Windows PC" : "Browser"; };

export function Pair() {
  const a = useApp(), [link] = useState(linked), [code, setCode] = useState(""), [number, setNumber] = useState<string | null>(null), [error, setError] = useState(""), [busy, setBusy] = useState(false), [done, setDone] = useState<Pc | null>(null), begun = useRef(false);
  const install = iPhone && !installed && !new URLSearchParams(location.search).has("here");
  const go = async (secret: Uint8Array<ArrayBuffer>, typed: boolean) => {
    setBusy(true); setError("");
    try {
      const at = !typed ? `${site}/ws${link?.room ? `?r=${link.room}` : ""}` : await whereIs(site, new TextDecoder().decode(secret));
      const pc = await connectNew(at, a.me!, phoneName(), secret, typed, setNumber);
      history.replaceState(history.state, "", location.pathname + location.search);
      await a.added(pc);
      setDone(pc);
    } catch (e) { setError((e as Error).message); }
    setBusy(false); setNumber(null);
  };
  useEffect(() => { if (link && !install && !begun.current && a.me) { begun.current = true; void go(unb64(link.secret), false); } }, [a.me]);
  const type = (v: string) => { const t = v.toUpperCase().replace(/[^A-Z0-9]/g, "").slice(0, 8); setCode(t); setError(""); if (t.length === 8 && !busy) void go(new TextEncoder().encode(t), true); };
  const step = install ? "install" : done ? "done" : number ? "number" : "code";
  return (<>
    {a.pcs.length > 0 && !done && <header><button className="ib" aria-label="Back" onClick={() => a.back()}><Icon n="back" size={24} /></button></header>}
    <div className="scroll"><div className="turns"><Stay>
      {step === "install" ? <In key="install" way="turn" className="pair"><Mark size={64} /><h1>Put tazuna on your Home Screen</h1><p>Then it opens like an app, and can tell you when it needs an answer.</p>
        <ol><li><em>1</em><span>Tap Share</span><Icon n="share" size={23} /></li><li><em>2</em><span>Add to Home Screen</span><Icon n="plusbox" size={23} /></li><li><em>3</em><span>Open tazuna from there</span><Mark size={24} /></li></ol></In>
        : step === "number" ? <In key="number" way="turn" className="pair"><Mark size={64} /><h1>Is it the same number?</h1><p>Your computer shows one too. If they match, allow this phone there.</p><div className="num">{number}</div><p className="sub pulse">Waiting for your computer</p></In>
          : step === "done" ? <In key="done" way="turn" className="pair"><Mark size={64} /><h1>Connected to {done!.name}</h1><p>What runs there is here now, and what you write here runs there.</p></In>
            : <In key="code" way="turn" className="pair"><Mark size={64} /><h1>Connect your computer</h1><p>In tazuna on your computer, open Settings, then Phone. It shows a code to scan, or to type here.</p>
              <input className="code" inputMode="text" autoCapitalize="characters" autoComplete="off" autoCorrect="off" spellCheck={false} aria-label="The code your computer shows" placeholder="ABCD EFGH" disabled={busy} value={code.length > 4 ? `${code.slice(0, 4)} ${code.slice(4)}` : code} onChange={(e) => type(e.currentTarget.value)} />
              <p className={`sub ${busy ? "pulse" : ""} ${error ? "m" : ""}`} role="status">{error || (busy ? "Connecting" : "")}</p></In>}
    </Stay></div></div>
    {step === "done" && <div className="box"><button className="btn go wide" onClick={() => void app.use(done!)}>Show me</button></div>}
    {step === "install" && <div className="box"><button className="link" onClick={() => { location.search = "?here"; }}>Use it in the browser instead</button></div>}
  </>);
}
