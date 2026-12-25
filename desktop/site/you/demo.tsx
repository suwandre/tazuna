// The preview (`npm run site`): the real pages, or the same ones with made-up numbers and an account that is only pretended.
import { useEffect, useMemo, useState, type FunctionComponent } from "react";
import { mine, sample, type Computer, type Data, type Me } from "./data.ts";
import { Door } from "./door.tsx";
import { Inside } from "./main.tsx";
import { Pick, type Acts } from "./parts.tsx";

type State = "real" | "out" | "new" | "in" | "own";
const soon = (ms = 500) => new Promise((r) => setTimeout(r, ms));
const BOX = "k3Vq0aT8xJm2".repeat(40);
const passkeys = (): Me["passkeys"] => [{ id: "a", name: "Apple Passwords", made: "on 3 March", used: "today", opens: true, here: true }, { id: "b", name: "Windows Hello", made: "on 3 March", used: "yesterday", opens: false, here: false }];
export function Demo({ real: Real }: { real: FunctionComponent }) {
  const [made] = useState(sample), [own, setOwn] = useState<Data | null>(null), [state, set] = useState<State>(() => (sessionStorage.getItem("demo") as State) || "real"), [note, say] = useState(""), [pcs, setPcs] = useState<Computer[] | null>(null), [keys, setKeys] = useState(passkeys), [words, setWords] = useState<string | null>("on 3 March");
  useEffect(() => void mine().then(setOwn), []);
  const go = (s: State, why = "") => { sessionStorage.setItem("demo", s); setPcs(s === "new" ? [] : null); setKeys(passkeys()); setWords(s === "new" ? null : "on 3 March"); say(why); if (s === "out" || s === "new") history.replaceState(null, "", location.pathname); set(s); scrollTo(0, 0); };
  const base = state === "own" && own ? own : made, me = useMemo((): Me => { const c = pcs ?? base.computers, there = new Set(c.map((x) => x.c)), rows = base.rows.filter((r) => there.has(r.c)), r = rows.at(-1);
    return { d: { ...base, computers: c, rows }, words, passkeys: keys, newest: r ? { computer: c.find((x) => x.c === r.c)!.name, box: BOX, rows: [{ hour: "2026-12-25 16:00", model: base.models[r.m], plan: !r.paid, cost: Math.round(r.usd * 1e4) / 1e4, fresh: r.fresh, cached: r.cached, out: r.out, n: r.n }] } : null }; }, [base, pcs, keys, words]);
  const acts: Acts = {
    async meet() { await soon(1400); return { number: "471 920", there: () => true, close() {}, async yes() { await soon(1600); return "x"; } }; },
    async linked() { await soon(1400); setPcs((was) => [...(was ?? base.computers), ...(was?.length === 0 ? base.computers.slice(0, 1) : [{ c: 9, name: "New computer", system: "Windows 11", version: "0.17.0", ago: 0, linked: "today" }])]); if (state === "new") set("in"); },
    async unlink(c) { await soon(); setPcs((pcs ?? base.computers).map((x) => (x.c === c.c ? { ...x, gone: true } : x))); }, async forget(c) { await soon(); setPcs((pcs ?? base.computers).filter((x) => x.c !== c.c)); },
    async addPasskey() { await soon(); setKeys([...keys, { id: String(keys.length), name: "Google Password Manager", made: "today", used: "today", opens: true, here: false }]); }, async removePasskey(id) { await soon(); setKeys(keys.filter((k) => k.id !== id)); },
    async words() { await soon(); setWords("today"); }, save: () => me.d, async leave() { go("out", "You are signed out."); }, async erase() { await soon(); go("out", "Everything is deleted. Nothing of yours is left here."); },
  };
  const enter = async () => { await soon(420); go("in"); };
  return <>{state === "real" ? <Real /> : state === "out" ? <Door note={note} ways={{ signIn: enter, signUp: async () => { await soon(420); go("new"); }, words: enter }} /> : <Inside key={state === "own" ? "own" : "made"} me={me} acts={acts} code={null} />}
    <aside class="preview"><span>Preview</span><Pick kind="seg" label="Show" value={state} on={(s) => go(s)} of={[["real", "Real"], ["out", innerWidth < 620 ? "Door" : "Signed out"], ["new", innerWidth < 620 ? "New" : "First time"], ["in", innerWidth < 620 ? "Made-up" : "Made-up numbers"], ...(own ? [["own", innerWidth < 620 ? "Yours" : "Your numbers"] as ["own", string]] : [])]} /></aside></>;
}
