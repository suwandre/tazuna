// What leaves a computer, and the account itself.
import { useEffect, useRef, useState } from "react";
import { newWords } from "./account.ts";
import { type Me } from "./data.ts";
import { Do, Sure, Wrong, useDoing, type Acts } from "./parts.tsx";

/** The newest record twice: as you read it here, and as the server has it. */
function Sealed({ of }: { of: NonNullable<Me["newest"]> }) {
  const r = of.rows.at(-1)!, text = `{ "hour": "${r.hour}",\n  "computer": "${of.computer}",\n  "model": "${r.model}",\n  "${r.plan ? "covered" : "paid"}": ${r.cost},\n  "new": ${r.fresh}, "cache": ${r.cached},\n  "written": ${r.out}, "replies": ${r.n} }`;
  return <div class="sealed"><h3>What you see</h3><pre>{text}</pre><h3>What the server has</h3><pre class="cut">{of.box.slice(0, 420)}</pre></div>;
}
const LEAVES: [string, string, string][] = [["Usage", "Cost, tokens, model, who was paid and the hour. One record a day.", "Sent, sealed"], ["The computer's name", "With its system and tazuna's version, to tell one from another.", "Sent, sealed"]];
const STAYS: [string, string][] = [["What you asked", "And what came back, your files, and the names of your folders."], ["Settings, automations and chats", "Each computer keeps its own."], ["API keys", "They stay where you typed them."]];
export function Privacy({ me }: { me: Me }) {
  return <><h1 class="said mid">Only what you used leaves your computers.</h1><p class="note">It is sealed there first, with a key that only your computers and your browser have. The server keeps it and cannot read it.</p>
    <div class={me.newest ? "two even" : "two even alone"}><section><h2>What is sent, and what is not</h2><ul class="switches">{LEAVES.map(([a, b, c]) => <li key={a} class="never"><div><b>{a}</b><p class="sub">{b}</p></div><span class="sub yes">{c}</span></li>)}{STAYS.map(([a, b]) => <li key={a} class="never"><div><b>{a}</b><p class="sub">{b}</p></div><span class="sub">Never sent</span></li>)}</ul></section>
      {me.newest && <section><h2>Your newest record</h2><p class="sub">Whoever runs the server, or breaks into it, gets only the second one.</p><Sealed of={me.newest} /></section>}</div>
    <p class="note">Two things you should know: the server sees when a computer sends, how much, and from which address. And this page comes from it, so you trust whoever runs it not to change the page. <a href="https://github.com/suwandre/tazuna/blob/main/docs/SYNC.md">How it all works</a>, and how to run your own.</p></>;
}

/** Six words to write down. They count from the moment you say that you have them. */
export function Words({ acts, done, cancel }: { acts: Acts; done: () => void; cancel?: () => void }) {
  const [word, set] = useState(""), [copied, setCopied] = useState(false), { busy, wrong, run } = useDoing();
  useEffect(() => void newWords().then(set), []);
  if (!word) return null;
  return <><ol class="words">{word.split(" ").map((w, i) => <li key={i} style={{ animationDelay: `${i * 40}ms` }}>{w}</li>)}</ol><p class="btns"><button class="btn main" type="button" aria-busy={busy} onClick={() => void run(async () => { await acts.words(word); done(); })}>{busy ? "Saving" : "I have written them down"}</button><button class="btn quiet" type="button" onClick={() => { void navigator.clipboard?.writeText(word).then(() => setCopied(true), () => {}); }}>{copied ? "Copied" : "Copy"}</button>{cancel && <button class="btn quiet" type="button" disabled={busy} onClick={cancel}>Cancel</button>}</p><Wrong>{wrong}</Wrong></>;
}

export function Account({ me, acts }: { me: Me; acts: Acts }) {
  const [making, setMaking] = useState(false), box = useRef<HTMLElement>(null), close = () => { setMaking(false); box.current?.focus({ preventScroll: true }); };
  const save = async () => { const a = Object.assign(document.createElement("a"), { href: URL.createObjectURL(new Blob([JSON.stringify(acts.save(), null, 1)], { type: "application/json" })), download: "tazuna-usage.json" }); a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 10_000); };
  return <><h1 class="said mid">No email, no password. Your passkeys are the account.</h1><p class="note">We do not know who you are, so we cannot let you back in either. That is what a second passkey and the recovery key are for. If you lose them all, make a new account and link your computers again: they still have their numbers.</p>
    <div class="two even"><section><h2>Passkeys</h2><ul class="switches">{me.passkeys.map((p) => <li key={p.id}><div><b>{p.name}</b><p class="sub">Made {p.made}, used {p.used}{p.here && ". This browser came in with it"}</p>{!p.opens && <p class="sub old">Signs you in, but cannot open your numbers: a new browser asks for your recovery key too.</p>}</div>{me.passkeys.length > 1 ? <Sure word="Remove" ask="Remove it?" yes="Remove" during="Removing" on={() => acts.removePasskey(p.id)} /> : <span class="sub">Your only one</span>}</li>)}</ul><div class="edge"><Do on={acts.addPasskey} during="Asking for it">Add a passkey</Do></div></section>
      <section ref={box} tabIndex={-1}><h2>Recovery key</h2><p class="sub">{making ? "Write these six words down, in this order. They are shown only now." : me.words ? `Six words that open your account when no passkey is at hand. Made ${me.words}.` : "Six words that open your account when no passkey is at hand. You have none yet."}</p>{making ? <Words acts={acts} done={close} cancel={close} /> : <div class="edge">{me.words ? <Sure kind="quiet edge" word="Make a new one" ask="The old one stops working." yes="Go on" during="One moment" on={async () => setMaking(true)} /> : <button class="btn main" type="button" onClick={() => setMaking(true)}>Make one</button>}</div>}</section></div>
    <section class="wide"><h2>Your data</h2><ul class="switches"><li><div><b>Take it with you</b><p class="sub">Everything here as one JSON file, opened in this browser.</p></div><Do on={save} during="One moment">Download</Do></li><li><div><b>Sign out</b><p class="sub">Only this browser. Your computers go on sending.</p></div><Do on={acts.leave} during="One moment">Sign out</Do></li><li><div><b>Delete everything</b><p class="sub">Gone at once; the host's recovery copies follow within 30 days. tazuna on your computers keeps its own numbers.</p></div><Sure kind="bad" word="Delete" ask="This cannot be taken back." yes="Delete everything" during="Deleting" on={acts.erase} /></li></ul></section></>;
}
