// Pictures and files that go with a message: made ready here, kept until the computer has them (one written while it sleeps
// waits with its message), and a small picture of each kept after, so that what was sent from here is still seen as one.
import { drop, get, keys, put } from "./keep";

export type Att = { id: string; name: string; size: number; image: boolean };

const MOST = 30 << 20, SENT = 3.5 * (1 << 20), LONG = 2000, SMALL = 320, KEPT = 120;
const blobs = new Map<string, Blob>(), urls = new Map<string, string>();
const uid = () => [...crypto.getRandomValues(new Uint8Array(12))].map((x) => x.toString(36).padStart(2, "0")).join("");

/** Drawn no larger than `long` pixels. The place a photo was taken at and the like do not go along. */
async function drawn(from: ImageBitmap, long: number, type: string, quality?: number): Promise<Blob | null> {
  const s = Math.min(1, long / Math.max(from.width, from.height)), c = document.createElement("canvas");
  [c.width, c.height] = [Math.round(from.width * s), Math.round(from.height * s)];
  const x = c.getContext("2d")!;
  x.imageSmoothingQuality = "high";
  x.drawImage(from, 0, 0, c.width, c.height);
  const b = await new Promise<Blob | null>((ok) => c.toBlob(ok, type, quality));
  c.width = c.height = 0; // (Safari holds on to it otherwise)
  return b;
}

/** `f` as it goes: a picture at most as large as a model looks at it, a screenshot still as sharp as it is. */
export async function ready(f: File): Promise<Att> {
  const id = uid();
  let data: Blob = f, name = f.name || "file", image = false;
  if (/^image\/(?!svg|gif)/.test(f.type) || /\.(heic|heif)$/i.test(name)) {
    const b = await createImageBitmap(f).catch(() => null);
    if (b) {
      const png = f.type === "image/png" ? await drawn(b, LONG, "image/png") : null;
      const d = png && png.size <= SENT ? png : (await drawn(b, LONG, "image/jpeg", 0.88)), fits = d && d.size > SENT ? await drawn(b, LONG, "image/jpeg", 0.7) : d;
      if (fits) { data = fits; image = true; name = `${name.replace(/\.[^.]+$/, "")}.${fits.type === "image/png" ? "png" : "jpg"}`; }
      const small = await drawn(b, SMALL, "image/jpeg", 0.8);
      if (small) void keepSmall(id, small);
      b.close();
    }
  }
  if (data.size > MOST) throw new Error(`${name} is larger than ${MOST >> 20} MB.`);
  if (!data.size) throw new Error(`${name} is empty.`);
  blobs.set(id, data);
  await put(`file:${id}`, { type: data.type, data: await data.arrayBuffer() }).catch(() => {});
  return { id, name, size: data.size, image };
}

const kept = async (k: string): Promise<Blob | null> => { const v = await get<{ type: string; data: ArrayBuffer }>(k).catch(() => undefined); return v ? new Blob([v.data], { type: v.type }) : null; };
export const dataOf = async (id: string) => blobs.get(id) ?? (await kept(`file:${id}`));
/** The computer has it, or it is not to go: only the small picture stays. */
export function done(id: string) { blobs.delete(id); void drop(`file:${id}`).catch(() => {}); }

/** What was left behind by a page that ended at the wrong moment. */
export async function tidy(wanted: string[]) { for (const k of await keys("file:")) if (!wanted.includes(k.slice(5))) await drop(k); }

async function keepSmall(id: string, b: Blob) {
  urls.set(id, URL.createObjectURL(b));
  const all = [id, ...((await get<string[]>("smalls").catch(() => null)) ?? [])];
  await put(`small:${id}`, { type: b.type, data: await b.arrayBuffer() }).catch(() => {});
  await put("smalls", all.slice(0, KEPT)).catch(() => {});
  for (const old of all.slice(KEPT)) await drop(`small:${old}`).catch(() => {});
}
/** The small picture, where this phone has one: at once if it was shown before. */
export const shown = (id: string) => urls.get(id) ?? null;
export async function small(id: string): Promise<string | null> {
  if (!urls.has(id)) { const b = await kept(`small:${id}`); if (b && !urls.has(id)) urls.set(id, URL.createObjectURL(b)); }
  return shown(id);
}
/** Which one of this phone's a path on the computer is (src/phone/files.rs). */
export const idOf = (path: string) => /tazuna-images-([a-z0-9]{8,60})[\\/]/.exec(path)?.[1] ?? null;
