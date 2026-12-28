// The way in: a passkey, a new account, or the six words.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { RIBBON, silk, type View } from "../silk.ts";
import { Foot, HOME, Key, Look, Mark, useDoing } from "./parts.tsx";

/** What the door asks for: who you are, or (somebody signed in whose passkey cannot open the numbers) the words alone. */
export type Ways = { signIn: () => Promise<void>; signUp: () => Promise<void>; words: (t: string) => Promise<void>; leave?: () => Promise<void> };
export function Door({ ways, note, sealed = false, shut = false }: { ways: Ways; note: string; sealed?: boolean; /** new accounts are not open, and nobody invited this browser */ shut?: boolean }) {
  const cloth = useRef<HTMLDivElement>(null), at = useRef<HTMLButtonElement>(null), field = useRef<HTMLTextAreaElement>(null), [words, setWords] = useState(sealed), [which, setWhich] = useState(""), { busy, wrong, setWrong, run } = useDoing(), first = useRef(true);
  useEffect(() => silk(cloth.current!.querySelector("canvas")!, (): View => { const r = at.current!.getBoundingClientRect(), w = innerWidth, h = innerHeight, y = r.top + r.height / 2, small = w < 700;
    return { a: RIBBON, b: RIBBON, t: 0, alpha: 1, n: 620, guide: small ? [-60, h * 0.1, w * 0.7, -h * 0.04, w * 0.4, h * 0.36, w * 1.3, h * 0.16] : [r.right - 4, y, r.right + w * 0.3, y, w * 0.62, h * 0.1, w * 1.14, h * 0.42], wide: small ? [h * 0.3, h * 0.05, h * 0.3] : [2, h * 0.17, h * 0.62] }; }, (e) => e.button === 0 && e.pointerType === "mouse" && !(e.target as Element).closest("a, button, p, h1, label, textarea, aside")).stop, []);
  useLayoutEffect(() => { if (!first.current || sealed) (words ? field.current : at.current)?.focus({ preventScroll: true }); first.current = false; }, [words]);
  const go = (w: "in" | "up" | "words") => { setWhich(w); void run(async () => { try { await (w === "in" ? ways.signIn() : w === "up" ? ways.signUp() : ways.words(field.current!.value)); } catch (e) { if (w === "words") field.current?.focus(); if (w === "in" && (e as Error).message === "No passkey was used." && !shut) throw new Error("No passkey was used. If you have none for tazuna yet, make an account."); throw e; } }); }, turn = (on: boolean) => { setWords(on); setWrong(""); };
  return <div class="door" ref={cloth}><canvas aria-hidden="true" /><header><a class="name" href={HOME}><Mark />tazuna</a><span class="gap" /><Look /></header>
    <div class="in-here">{note && <p class="done" role="status">{note}</p>}<h1>{sealed ? "Almost in" : "Sign in"}</h1>
      {sealed && <p class="what">Your numbers are sealed, and the passkey you came in with cannot open them. Your recovery key can, once in this browser.</p>}
      {words ? <label class="six"><span>Your recovery key, six words</span><textarea ref={field} rows={2} autocomplete="off" autocapitalize="none" spellcheck={false} aria-invalid={!!wrong} aria-describedby="wrong" onInput={() => setWrong("")} onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); go("words"); } else if (e.key === "Escape" && !sealed) turn(false); }} /></label> : <p class="what">What all your computers used, in one place. Your fingerprint, face or PIN opens it: no email, no password.</p>}
      <div class="ways"><button class="btn thread" type="button" ref={at} aria-busy={busy} onClick={() => go(words ? "words" : "in")}>{!words && <Key />}{busy && which !== "up" ? "Opening" : words ? "Open my account" : "Continue with a passkey"}</button>
        {!words && !shut && <button class="btn line new" type="button" aria-busy={busy} onClick={() => go("up")}>{busy && which === "up" ? "Making it" : "New here? Make an account"}</button>}</div>
      <p class="first" id="wrong" role={wrong ? "alert" : undefined}>{wrong || (words && !sealed ? "Then add a new passkey, and make a new key." : shut && !sealed ? "New accounts are not open to everyone yet." : "")}</p>
      {sealed ? <button class="as" type="button" onClick={() => void run(ways.leave!)}>Sign out</button> : <button class="as" type="button" onClick={() => turn(!words)}>{words ? "Back to the passkey" : "No passkey at hand? Use your recovery key"}</button>}</div><Foot /></div>;
}
