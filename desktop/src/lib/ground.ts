// One's own picture behind the window (Settings, Appearance: Background). Kept on this computer only, in the page's own store,
// not with the small choices of localStorage (5 MB in all, and the drafts are in it). Made smaller once, as it is chosen.
const DB = "tazuna-looks", STORE = "pictures", KEY = "ground", LONGEST = 2560;
export const GROUND_PICTURE = "tz-ground-picture";

const store = <T,>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>) => new Promise<T>((ok, no) => {
  const open = indexedDB.open(DB, 1);
  open.onupgradeneeded = () => { open.result.createObjectStore(STORE); };
  open.onerror = () => no(open.error);
  open.onsuccess = () => { const db = open.result, t = db.transaction(STORE, mode), r = f(t.objectStore(STORE)); t.oncomplete = () => { db.close(); ok(r.result); }; t.onerror = t.onabort = () => { db.close(); no(t.error); }; };
});

/** The picture as data (the app's content policy takes no blob: for one), or nothing. Read from the store each time: only the
 * page's background holds it. */
export const groundPicture = () => store<string | undefined>("readonly", (s) => s.get(KEY)).catch(() => undefined);

/** A file chosen: read, no larger than a large screen needs, kept. Says what is wrong by throwing. */
export async function keepGround(file: File) {
  const pic = await createImageBitmap(file).catch(() => { throw new Error("tazuna can't read this file as a picture"); });
  const k = Math.min(1, LONGEST / Math.max(pic.width, pic.height)), c = document.createElement("canvas");
  c.width = Math.max(1, Math.round(pic.width * k)); c.height = Math.max(1, Math.round(pic.height * k));
  const g = c.getContext("2d")!; g.imageSmoothingQuality = "high"; g.drawImage(pic, 0, 0, c.width, c.height); pic.close();
  // (a picture with see-through parts keeps them: as a JPEG they were black)
  const clear = /png|webp|gif|avif/.test(file.type) && (() => { const d = g.getImageData(0, 0, c.width, c.height).data; for (let i = 3; i < d.length; i += 4 * 97) if (d[i] < 250) return true; return false; })();
  await store("readwrite", (s) => s.put(c.toDataURL(clear ? "image/png" : "image/jpeg", 0.86), KEY)).catch(() => { throw new Error("This computer didn't let tazuna keep the picture"); });
  window.dispatchEvent(new Event(GROUND_PICTURE));
}
export const dropGround = () => store("readwrite", (s) => s.delete(KEY)).then(() => { window.dispatchEvent(new Event(GROUND_PICTURE)); }, () => {});
