/** `f`, worked out once for each object it is asked about (and once more when `by`, its other word, is another). A finished
 * step is the same object from one piece of a reply to the next: the core sends only what changed (tazuna.ts, onView). In a
 * conversation of 3,800 parts every command was read again for each piece, up to 20 times a second (review 55). What is no
 * longer in any view goes with its object. */
export function once<K extends object, V>(f: (k: K, by?: string) => V): (k: K, by?: string) => V {
  const had = new WeakMap<K, { by?: string; v: V }>();
  return (k, by) => {
    const h = had.get(k);
    if (h && h.by === by) return h.v;
    const v = f(k, by);
    had.set(k, { by, v });
    return v;
  };
}

/** The first `n` characters as a text of their own: a `slice` of a text made on the way (a command rewritten for its title)
 * keeps all of that text alive behind it, 2 kB a step. */
export const start = (s: string, n: number) => s.slice(0, n).split("").join("");

/** A text as a number, to compare it by without keeping it (FNV-1a). */
export function mark(s: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 0x01000193);
  return h;
}

/** A check: once an object and other word, again for another of either. */
export function demoOnce() {
  let n = 0;
  const f = once((k: { a: string }, by?: string) => { n++; return k.a + (by ?? ""); }), x = { a: "x" }, got = [f(x), f(x), f(x, "1"), f(x, "1"), f(x), f({ a: "x" })].join();
  if (got !== "x,x,x1,x1,x,x" || n !== 4) throw new Error(`once: ${got}, ${n}`);
  if (start("a😀bcd", 4) !== "a😀b" || mark("ab") !== mark("a" + "b") || mark("ab") === mark("ba")) throw new Error("once: a start or a mark");
}
