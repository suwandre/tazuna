/** What folders are called where several are named. Two called "app" read alike in the sidebar, on every row, in Move to and
 * in the header, and a folder inside another one looked like any other (design review 32). */

export const base = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

/** One of tazuna's worktrees (src/worktree.rs: <data>/worktrees/<repository>/wt-<name>). */
export const isWorktree = (path: string) => /[\\/]worktrees[\\/][^\\/]+[\\/]wt-[a-z0-9]+$/.test(path);

/** `place`: its name, with as many of its parents as tell it from the others' ("client-a/app"); a worktree's has its
 * repository's. In a list of folders, `before` goes before `name`, quieter: those parents, or the listed folder it is in
 * ("api/packages/" of "ui"). */
export type FolderName = { place: string; before: string; name: string };

/** The folders by name, one inside another right after it. */
export function folderNames(paths: string[]): Map<string, FolderName> {
  const bits = new Map(paths.map((p) => { const b = p.split(/[\\/]/).filter(Boolean); return [p, isWorktree(p) ? [b.slice(-2).join(" / ")] : b]; }));
  const tail = (p: string, n: number) => bits.get(p)!.slice(-n).join("/");
  // the nearest listed folder it is in
  const over = (p: string) => paths.reduce<string | undefined>((best, q) => (q !== p && /^[\\/]/.test(p.slice(q.length)) && p.startsWith(q) && q.length > (best?.length ?? 0) ? q : best), undefined);
  const key = (p: string): string[] => { const o = isWorktree(p) ? undefined : over(p); return o ? [...key(o), ...bits.get(p)!.slice(bits.get(o)!.length)] : [tail(p, 1), p]; };
  const named = paths.map((p): [string, FolderName, string[]] => {
    const all = bits.get(p)!, name = tail(p, 1), o = isWorktree(p) ? undefined : over(p);
    let n = 1;
    while (n < all.length && paths.some((q) => q !== p && tail(q, n).toLowerCase() === tail(p, n).toLowerCase())) n++;
    const place = tail(p, n);
    return [p, { place, name, before: o ? `${[tail(o, 1), ...all.slice(bits.get(o)!.length, -1)].join("/")}/` : place.slice(0, place.length - name.length) }, key(p)];
  });
  const by = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
  named.sort(([, , a], [, , b]) => { for (let i = 0; i < a.length && i < b.length; i++) { const c = by.compare(a[i], b[i]); if (c) return c; } return a.length - b.length; });
  return new Map(named.map(([p, n]) => [p, n]));
}

/** A check: `npx tsx -e 'import("./src/lib/folders.ts").then(m => m.demo())'`. */
export function demo() {
  const is = (paths: string[], want: string) => { const got = [...folderNames(paths)].map(([, f]) => `${f.place}|${f.before}${f.name}`).join(", "); if (got !== want) throw new Error(`folderNames: ${got}, wanted ${want}`); };
  is(["/x/zebra", "/x/api", "/x/api/packages/ui", "/x/api-old"], "api|api, ui|api/packages/ui, api-old|api-old, zebra|zebra");
  is(["/x/b/app", "/x/a/app", "/y/a/app", "/x/App2"], "x/a/app|x/a/app, b/app|b/app, y/a/app|y/a/app, App2|App2");
  is(["C:\\w\\app", "C:\\w\\app\\ui", "/d/worktrees/app/wt-ab1"], "app|app, ui|app/ui, app / wt-ab1|app / wt-ab1");
  is(["/app", "/x/app"], "app|app, x/app|x/app");
}
