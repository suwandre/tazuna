// Connecting this phone to a computer: the link of the code it scanned, or the code typed. An iPhone gives a page on its
// Home Screen a store of its own, so there tazuna is put on it first, and connected from there.
import { useEffect, useRef, useState } from "react";
import { app, useApp } from "./app";
import { Icon, Mark } from "./bits";
import { In, Stay } from "./move";
import { connectNew, whereIs, type Pc } from "./net.ts";
import { unb64 } from "./seal.ts";
import { can, denied, setAll } from "./tell";

const nav = navigator as Navigator & { standalone?: boolean };
export const iPhone = /iPhone|iPad|iPod/.test(navigator.userAgent) || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1), installed = nav.standalone === true || matchMedia("(display-mode: standalone)").matches;
/** On an iPhone only what is on the Home Screen can tell the user something. */
export const toInstall = iPhone && !installed;
/** Safari since iOS 26 keeps Share in the page's menu, and what puts a page on the Home Screen behind View More. */
const menus = /Version\/(2[6-9]|[3-9]\d)\b/.test(navigator.userAgent);
/** It shows how to put it there. iOS takes the page as it stands then, its code and how it begins at the clock: an older one
 *  the browser kept, or the code from before, would stay on the Home Screen for good (main.tsx makes way for a newer one). */
export const putsOn = () => toInstall && app.at.page === "pair" && !new URLSearchParams(location.search).has("here");
addEventListener("hashchange", () => { if (linked()) location.reload(); });
const site = `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}`;
/** The code a scanned link carries, after its `#`: it never leaves the phone with a request. Beside it where the computer is
 *  reached: `r`, its room at the relay, or `w`, its name in the user's Tailscale network; neither: where this page is from. */
const read = (hash: string) => { const p = new URLSearchParams(hash.replace(/^[^#]*#/, "")), c = p.get("c"), r = p.get("r"), w = p.get("w"); return c && /^[\w-]{22}$/.test(c) ? { secret: c, at: w && /^[\w.-]+(:\d+)?$/.test(w) ? `wss://${w}/ws` : `${site}/ws${r ? `?r=${encodeURIComponent(r)}` : ""}` } : null; };
export const linked = () => read(location.hash);
const phoneName = () => { const u = navigator.userAgent, m = /Android[^;)]*;\s*([^;)]+?)(?:\s+Build|[;)])/.exec(u)?.[1]; return /iPhone/.test(u) ? "iPhone" : iPhone ? "iPad" : m && m !== "K" ? m : /Android/.test(u) ? "Android phone" : /Mac/.test(u) ? "Mac" : /Windows/.test(u) ? "Windows PC" : "Browser"; };

export function Pair() {
  const a = useApp(), [link] = useState(linked), [code, setCode] = useState(""), [number, setNumber] = useState<string | null>(null), [error, setError] = useState(""), [busy, setBusy] = useState(false), [done, setDone] = useState<Pc | null>(null), begun = useRef(false);
  const install = putsOn();
  /** `at`: from a link; without, it was typed, and the relay knows where */
  const go = async (secret: Uint8Array<ArrayBuffer>, at?: string) => {
    setBusy(true); setError("");
    try {
      const pc = await connectNew(at ?? (await whereIs(site, new TextDecoder().decode(secret))), a.me!, phoneName(), secret, !at, setNumber);
      history.replaceState(history.state, "", location.pathname + location.search);
      await a.added(pc);
      setDone(pc);
    } catch (e) { setError((e as Error).message); }
    setBusy(false); setNumber(null);
  };
  useEffect(() => { if (link && !install && !begun.current && a.me) { begun.current = true; void go(unb64(link.secret), link.at); } }, [a.me]);
  const type = (v: string) => {
    // (the whole link pasted: an app on an iPhone's Home Screen does not get it from the browser)
    const l = v.includes("#") ? read(v) : null;
    if (l) { setCode(""); setError(""); if (!busy) void go(unb64(l.secret), l.at); return; }
    const t = v.toUpperCase().replace(/[^A-Z0-9]/g, "").slice(0, 8); setCode(t); setError(""); if (t.length === 8 && !busy) void go(new TextEncoder().encode(t));
  };
  // (asked once, where it can be: a second computer tells the same phone)
  const asksToTell = can() && !denied() && Notification.permission !== "granted";
  const step = install ? "install" : done ? "done" : number ? "number" : "code";
  return (<>
    {a.pcs.length > 0 && !done && <header><button className="ib" aria-label="Back" onClick={() => a.back()}><Icon n="back" size={24} /></button></header>}
    <div className="scroll"><div className="turns"><Stay>
      {step === "install" ? <In key="install" way="turn" className="pair"><Mark size={64} /><h1>Put tazuna on your Home Screen</h1><p>Then it opens like an app, and can tell you when it needs an answer.</p>
        <ol>{menus ? <><li><em>1</em><span>Tap the menu, then Share</span><Icon n="more" size={23} /></li><li><em>2</em><span>Tap View More, then Add to Home Screen</span><Icon n="plusbox" size={23} /></li></>
          : <><li><em>1</em><span>Tap Share</span><Icon n="share" size={23} /></li><li><em>2</em><span>Add to Home Screen</span><Icon n="plusbox" size={23} /></li></>}<li><em>3</em><span>Open tazuna from there</span><Mark size={24} /></li></ol></In>
        : step === "number" ? <In key="number" way="turn" className="pair"><Mark size={64} /><h1>Is it the same number?</h1><p>Your computer shows one too. If they match, allow this phone there.</p><div className="num">{number}</div><p className="sub pulse">Waiting for your computer</p></In>
          : step === "done" ? <In key="done" way="turn" className="pair"><Mark size={64} /><h1>Connected to {done!.name}</h1><p>{asksToTell ? "May tazuna tell you when it needs an answer, and when it is done?" : "What runs there is here now, and what you write here runs there."}</p></In>
            : <In key="code" way="turn" className="pair"><Mark size={64} /><h1>Connect your computer</h1><p>In tazuna on your computer, open Settings, then Phone. It shows a code to scan, or to type here.</p>
              <input className="code" inputMode="text" autoCapitalize="characters" autoComplete="off" autoCorrect="off" spellCheck={false} aria-label="The code your computer shows" placeholder="ABCD EFGH" disabled={busy} value={code.length > 4 ? `${code.slice(0, 4)} ${code.slice(4)}` : code} onChange={(e) => type(e.currentTarget.value)} />
              <p className={`sub ${busy ? "pulse" : ""} ${error ? "m" : ""}`} role="status">{error || (busy ? "Connecting" : "")}</p></In>}
    </Stay></div></div>
    {step === "done" && (asksToTell ? <div className="box"><button className="btn go wide" onClick={() => void setAll().then((e) => { void app.use(done!); if (e) app.say(e); })}>Tell me</button><button className="link" onClick={() => void app.use(done!)}>Not now</button></div>
      : <div className="box"><button className="btn go wide" onClick={() => void app.use(done!)}>Show me</button></div>)}
    {step === "install" && <div className="box"><button className="link" onClick={() => { location.search = "?here"; }}>Use it in the browser instead</button></div>}
  </>);
}
