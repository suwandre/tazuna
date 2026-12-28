import { ChevronRight, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { core, type ModelServer } from "../lib/tazuna";
import { useDialog } from "../lib/dialog";
import { CheckRow, accentButton, dialogShell, quietButton } from "./Controls";
import { Parts } from "./Sep";

let request = 0;
const field = "w-full rounded-md border border-line-strong bg-card px-2.5 py-1.5 text-ink outline-none focus:border-accent placeholder:text-faint";

/** `start`: the saved server to open at, its key in focus (a reply it refused: "Check its key"). */
export function ModelServers({ tid, servers, start, onClose, onSaved }: { tid: string; servers: ModelServer[]; start?: ModelServer; onClose: () => void; onSaved: () => void }) {
  const dialog = useDialog();
  const [name, setName] = useState(start?.name ?? "");
  const [url, setUrl] = useState(start?.url ?? "");
  const [key, setKey] = useState("");
  const [model, setModel] = useState("");
  const [refresh, setRefresh] = useState(false);
  const [efforts, setEfforts] = useState(start?.efforts?.join(", ") ?? "");
  const [editing, setEditing] = useState<ModelServer | null>(start ?? null);
  const [clearKey, setClearKey] = useState(false);
  const [remove, setRemove] = useState<string | null>(null);
  const [listening, setListening] = useState(false);
  const [busy, setBusy] = useState(false);
  const invalidUrl = url.trim() !== "" && (!/^https?:\/\/[^\s/]+(?:\/\S*)?$/i.test(url.trim()) || /[@?#\\]/.test(url));
  const [notice, setNotice] = useState<{ ok: boolean; text: string } | null>(null);
  const waiting = useRef<{ req: number; remove: boolean; timer: ReturnType<typeof setTimeout> } | null>(null);
  const saved = useRef(onSaved);
  saved.current = onSaved;
  useEffect(() => {
    let mounted = true;
    const off = core.onModelServer((r, from) => {
      const w = waiting.current;
      if (from !== tid || !w || w.req !== r.req) return;
      clearTimeout(w.timer); waiting.current = null;
      setBusy(false);
      if (r.ok && !w.remove) { saved.current(); return; }
      setNotice(r);
      if (r.ok) setRemove(null);
    });
    off.then(() => { if (mounted) setListening(true); }).catch(() => { if (mounted) setNotice({ ok: false, text: "Could not listen for the model server response." }); });
    return () => { mounted = false; off.then((f) => f()).catch(() => {}); if (waiting.current) clearTimeout(waiting.current.timer); waiting.current = null; };
  }, [tid]);
  const run = (target?: string) => {
    if (!listening || waiting.current) return;
    const req = ++request;
    const fail = (text: string) => {
      if (waiting.current?.req !== req) return;
      clearTimeout(waiting.current.timer); waiting.current = null;
      setBusy(false); setNotice({ ok: false, text });
    };
    waiting.current = { req, remove: target != null, timer: setTimeout(() => fail("No reply from tazuna. Check the saved servers before trying again."), 15000) };
    setBusy(true); setNotice(null);
    const work = target != null ? core.removeModelServer(tid, req, target) : core.saveModelServer(tid, req, {
      name, url, key: clearKey ? "" : key.trim() || undefined,
      model: model.trim() || (!editing || refresh ? "" : undefined),
      efforts: efforts.trim() ? efforts.split(",").map((e) => e.trim()) : [],
    });
    work.catch(() => fail("Could not send the request to tazuna."));
  };
  const closeRef = useRef(onClose), busyRef = useRef(busy);
  closeRef.current = onClose; busyRef.current = busy;
  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape" && !busyRef.current) { e.preventDefault(); e.stopPropagation(); closeRef.current(); } };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, []);
  const reset = (s: ModelServer | null) => {
    setEditing(s); setName(s?.name ?? ""); setUrl(s?.url ?? ""); setKey(""); setModel(""); setRefresh(false);
    setEfforts(s?.efforts?.join(", ") ?? ""); setClearKey(false); setNotice(null); setRemove(null);
  };
  return (
    <div onMouseDown={() => { if (!busy) onClose(); }} className="tz-fade fixed inset-0 z-30 grid place-items-center bg-scrim p-6">
      <form ref={dialog} role="dialog" aria-modal="true" aria-labelledby="model-server-title" tabIndex={-1}
        onMouseDown={(e) => e.stopPropagation()} onSubmit={(e) => { e.preventDefault(); if (name.trim() && url.trim() && !invalidUrl) run(); }} className={dialogShell(600)}>
        <div className="flex items-center border-b border-line-soft px-5 py-3">
          <span id="model-server-title" className="flex-1 font-medium">{editing ? "Edit model server" : "Add model server"}</span>
          <button type="button" disabled={busy} onClick={onClose} aria-label="Close" title="Close (Esc)" className="grid size-6 place-items-center rounded text-muted hover:bg-hover disabled:opacity-40"><X size={15} strokeWidth={1.5} /></button>
        </div>
        <div className="min-h-0 space-y-3 overflow-auto px-5 py-4 text-[12.5px]">
          <p className="text-muted">Use an OpenAI-compatible server on this device or at an address this device can reach. If you pick one of its models, your prompts and any project context go to that server.</p>
          <fieldset disabled={busy} className="space-y-2.5">
            <label className="block">Server name<input autoFocus={!start} required maxLength={120} value={name} onChange={(e) => setName(e.target.value)} placeholder="This Mac, GPU workstation…" className={field} /></label>
            <label className="block">API base URL<input required maxLength={2048} readOnly={!!editing} value={url} onChange={(e) => setUrl(e.target.value)} placeholder="http://127.0.0.1:8080/v1" spellCheck={false} autoCapitalize="none" className={field} /></label>
            {invalidUrl ? <p role="alert" className="text-bad">Use an http:// or https:// URL without credentials, a query or a fragment.</p>
              : /^http:\/\//i.test(url.trim()) && <p className="text-warn">HTTP doesn’t encrypt prompts or credentials. Use it only on this device or a trusted private network.</p>}
            <label className="block">API key (optional)<input autoFocus={!!start} type="password" autoComplete="off" disabled={clearKey} value={key} maxLength={8192} onChange={(e) => setKey(e.target.value)} placeholder={editing?.has_key ? "Leave blank to keep the saved key" : "Only if the server requires one"} className={field} /></label>
            {editing?.has_key && <div className="-mx-2"><CheckRow on={clearKey} disabled={busy} onChange={() => setClearKey(!clearKey)}><span>Remove the saved key</span></CheckRow></div>}
            <label className="block">Model ID (optional)<input value={model} onChange={(e) => setModel(e.target.value)} placeholder={editing && !refresh ? "Leave blank to keep the saved model list" : "Leave blank to fetch the server’s model list"} maxLength={512} spellCheck={false} autoCapitalize="none" className={field} /></label>
            {editing && !model.trim() && <div className="-mx-2"><CheckRow on={refresh} disabled={busy} onChange={() => setRefresh(!refresh)}><span>Refresh the model list</span></CheckRow></div>}
            <p className="text-faint">Effort levels are detected separately for each model when tazuna fetches the list.</p>
            <details className="group">
              {/* (the app's own chevron: the browser's black triangle stood here alone in the window) */}
              <summary className="-ml-1 flex w-fit cursor-pointer list-none items-center gap-1 rounded px-1 text-muted hover:text-ink [&::-webkit-details-marker]:hidden"><ChevronRight size={12} strokeWidth={1.75} aria-hidden="true" className="text-faint transition-transform duration-150 group-open:rotate-90" />Advanced{efforts.trim() ? " (effort fallback set)" : ""}</summary>
              <label className="mt-2 block">Effort fallback (optional)<input value={efforts} onChange={(e) => setEfforts(e.target.value)} placeholder="low, high" maxLength={100} spellCheck={false} autoCapitalize="none" aria-describedby="model-server-effort-help" className={field} /></label>
              <p id="model-server-effort-help" className="mt-1 text-faint">Comma-separated levels, used only for models that don’t advertise their own. Leave blank to use the server default for those models.</p>
            </details>
          </fieldset>
          {notice && <p role={notice.ok ? "status" : "alert"} className={notice.ok ? "text-muted" : "text-warn"}>{notice.text}</p>}
          {servers.length > 0 && (
            <div className="space-y-1 border-t border-line-soft pt-3">
              <p className="font-medium text-muted">Saved servers</p>
              {servers.map((s) => (
                <div key={s.url} className="flex flex-wrap items-center gap-2 py-1">
                  <div className="min-w-32 flex-1"><div className="truncate text-ink">{s.name}</div><Parts className="block truncate text-faint" items={[<span key="u" title={s.url}>{s.url}</span>, `${s.count} ${s.count === 1 ? "model" : "models"}`]} /></div>
                  <button type="button" disabled={busy} className={quietButton} onClick={() => reset(s)}>Edit</button>
                  <button type="button" disabled={busy} className={quietButton} onClick={() => remove === s.url ? run(s.url) : setRemove(s.url)}>{remove === s.url ? "Confirm removal" : "Remove"}</button>
                </div>
              ))}
            </div>
          )}
        </div>
        <div className="flex justify-end gap-2 border-t border-line-soft px-5 py-3">
          {editing && <button type="button" disabled={busy} onClick={() => reset(null)} className={quietButton}>New server</button>}
          <button type="button" disabled={busy} onClick={onClose} className={quietButton}>Close</button>
          <button type="submit" disabled={!listening || busy || invalidUrl || !name.trim() || !url.trim()} className={accentButton}>{busy ? "Working…" : editing ? "Save changes" : "Add server"}</button>
        </div>
      </form>
    </div>
  );
}
