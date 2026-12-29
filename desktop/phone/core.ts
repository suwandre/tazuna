// In place of the window's lib/tazuna.ts: a phone has no core of its own beside it (vite.config.ts).
export const inTauri = false;
// (chats by their IDs, lib/chats.tsx: the computer is asked, app.ts)
type Chats = { ids: string[]; found: unknown[] };
let find: (ids: string[]) => Promise<unknown[]> = () => Promise.reject(new Error("no computer")), tell: (r: Chats) => void = () => {};
export const findChats = (f: typeof find) => { find = f; };
export const core = {
  openLink: (url: string) => void window.open(url, "_blank", "noopener"),
  chats: async (ids: string[]) => tell({ ids, found: await find(ids) }),
  onChats: async (f: typeof tell) => { tell = f; return () => {}; },
};
