// What this phone keeps, in the browser's own database: its key (which cannot be read out of it), the computers it is
// connected to, what was open here last (to read while the computer sleeps), and messages that wait for it.
let open: Promise<IDBDatabase> | undefined;
const db = () => (open ??= new Promise((ok, no) => {
  const r = indexedDB.open("tazuna", 1);
  r.onupgradeneeded = () => r.result.createObjectStore("kept");
  r.onsuccess = () => ok(r.result);
  r.onerror = () => no(r.error);
}));
async function on<T>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const t = (await db()).transaction("kept", mode), r = f(t.objectStore("kept"));
  return new Promise((ok, no) => { t.oncomplete = () => ok(r.result); t.onerror = t.onabort = () => no(t.error); });
}
export const get = <T>(k: string) => on<T | undefined>("readonly", (s) => s.get(k));
export const put = (k: string, v: unknown) => on("readwrite", (s) => s.put(v, k));
export const drop = (k: string) => on("readwrite", (s) => s.delete(k));
/** Old entries have no destination. Keep them for manual recovery, where an older page cannot send them. */
export const keepOutbox = (v: unknown, migrate = false) => on("readwrite", (s) => {
  if (migrate) s.delete("queue");
  return s.put(v, "outbox");
});
export const keys = async (start: string) => (await on("readonly", (s) => s.getAllKeys(IDBKeyRange.bound(start, `${start}\uffff`)))) as string[];

/** Conversations kept to read without the computer. */
const MOST = 20;
export async function putTalk(pc: string, c: string, talk: unknown) {
  const at = `talk:${pc}:`, list = ((await get<string[]>(`talks:${pc}`)) ?? []).filter((x) => x !== c);
  await put(at + c, talk);
  await put(`talks:${pc}`, [c, ...list].slice(0, MOST));
  for (const old of [c, ...list].slice(MOST)) await drop(at + old);
}
/** All of a computer's, gone with it. */
export async function forget(pc: string) {
  for (const k of [...(await keys(`talk:${pc}:`)), `talks:${pc}`, `home:${pc}`]) await drop(k);
}
