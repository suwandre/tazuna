// Being told while nobody looks (Web Push). The browser gives an address at its maker's push service, and this phone makes the
// key that signs for it; each computer gets both, sealed as everything else, and writes to it by itself (src/phone/push.rs).
import { app } from "./app";
import { get, put } from "./keep";
import { b64, unb64 } from "./seal.ts";

export type Want = { asks: boolean; done: boolean; low: boolean };
type Keys = { pub: string; d: string };

const ALL: Want = { asks: true, done: true, low: true }, NONE: Want = { asks: false, done: false, low: false };
const kept = (): Want => { try { return { ...NONE, ...JSON.parse(localStorage.getItem("want") ?? "{}") }; } catch { return NONE; } };
const any = (w: Want) => w.asks || w.done || w.low;
/** Whether this browser can; and whether the user said no to it once (only the phone's settings take that back). */
export const can = () => "serviceWorker" in navigator && "PushManager" in window && "Notification" in window;
export const denied = () => can() && Notification.permission === "denied";
/** What this phone is told of now. */
export const want = (): Want => (can() && Notification.permission === "granted" ? kept() : NONE);

async function keys(): Promise<Keys> {
  const had = await get<Keys>("push").catch(() => undefined);
  if (had) return had;
  const k = await crypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, true, ["sign", "verify"]);
  const made = { pub: b64(new Uint8Array(await crypto.subtle.exportKey("raw", k.publicKey))), d: (await crypto.subtle.exportKey("jwk", k.privateKey)).d! };
  await put("push", made);
  return made;
}

/** The address, asked for where there is none (any more). */
async function address(): Promise<object | null> {
  if (!any(want())) return null;
  const k = await keys(), reg = await navigator.serviceWorker.ready;
  const make = () => reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: unb64(k.pub) });
  const s = (await reg.pushManager.getSubscription()) ?? (await make().catch(async () => { await (await reg.pushManager.getSubscription())?.unsubscribe(); return make(); }));
  const { endpoint, keys: its } = s.toJSON();
  return { endpoint, p256dh: its!.p256dh, auth: its!.auth, ...k };
}

/** The computer hears how this phone is told, at each connection: it may have found the old address gone. */
export async function tellHow(): Promise<void> {
  if (can()) await app.ask({ op: "push", push: await address(), want: want() });
}

/** Switches `w` on or off. The first one asks the user, so nothing may be waited for before it. Why it did not work, or "". */
export async function set(w: Partial<Want>): Promise<string> {
  const next = { ...want(), ...w };
  if (any(next) && Notification.permission !== "granted" && (await Notification.requestPermission()) !== "granted") return denied() ? "" : "It was not allowed.";
  localStorage.setItem("want", JSON.stringify(next));
  app.draw();
  if (app.state !== "on") return "";
  return tellHow().then(() => "", (e) => { localStorage.setItem("want", JSON.stringify(NONE)); app.draw(); return `Notifications cannot be switched on here: ${(e as Error).message}`; });
}
export const setAll = () => set(ALL);

/** A computer that was not here when it was taken off this phone still has the address: a new one, and it is told nothing. */
export async function anew(): Promise<void> {
  if (!can()) return;
  await (await (await navigator.serviceWorker.ready).pushManager.getSubscription())?.unsubscribe();
}

/** What waits is on the screen now: its notifications go, and the number on the icon is right again. */
export function looked(waits: number) {
  if (!can() || document.visibilityState === "hidden") return;
  void navigator.serviceWorker.ready.then((r) => r.getNotifications()).then((all) => all.forEach((n) => n.close()), () => {});
  const n = navigator as Navigator & { setAppBadge?: (n: number) => Promise<void>; clearAppBadge?: () => Promise<void> };
  void (waits ? n.setAppBadge?.(waits) : n.clearAppBadge?.())?.catch(() => {});
}
