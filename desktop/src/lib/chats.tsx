// A chat named by its ID in words of yours or of the agent's: "as in chat k7m2p". The ID is what the core's `earlier` tool calls
// it (src/recall.rs `handle`), so the agent reads the one you mean, not one with a title like it. Copied from the chat's menu,
// it can stand in any message, several in one; in a message and in an answer it shows the chat's title and opens it.
import { MessageCircle } from "lucide-react";
import { createContext, Fragment, useContext, type ReactNode } from "react";

/** `when`: when it was last used, in words. `pc`: the other computer it is on. */
export type ChatRef = { handle: string; id: string; title: string; place: string; when: string; pc?: string };
/** The chats this window knows, by their IDs. */
export const ChatsCtx = createContext<ReadonlyMap<string, ChatRef>>(new Map());
/** Opens a chat by its ID, at its message `n` whose words are `asked` (App listens). */
export const OPEN_EARLIER = "tazuna-earlier";
export type OpenEarlier = { handle: string; n?: number; asked?: string };
export const openEarlier = (handle: string, n?: number, asked?: string) => window.dispatchEvent(new CustomEvent<OpenEarlier>(OPEN_EARLIER, { detail: { handle, n, asked } }));

/** What the menu copies. */
export const idText = (handle: string) => `chat ${handle}`;

// the core's alphabet has no l, o, 0 and 1. In a longer word it is none, and alone not in a path, an address or a file's name
const FIVE = "[a-kmnp-z2-9]{5}", NAMED = new RegExp(String.raw`(?<!\w)(?:(chat|conversation)[ \u00a0]+)?(\[?)(${FIVE})(?!\w)(\]?)`, "gi");

/** The IDs in a text, each with its chat. One that stands alone counts where it cannot be a word (it has a digit) and a chat has
 * it; after "chat" it needs none. `missing`: written as an ID, and no chat here has it. */
export function chatsIn(text: string, known: ReadonlyMap<string, ChatRef>): { from: number; to: number; handle: string; chat?: ChatRef }[] {
  const out: ReturnType<typeof chatsIn> = [];
  for (const m of text.matchAll(NAMED)) {
    const handle = m[3].toLowerCase(), chat = known.get(handle), digit = /\d/.test(handle), stop = m.index + m[0].length;
    if (!m[1] && (/[/.#@:-]/.test(text[m.index - 1] ?? "") || /^(?:[/-]|\.\w)/.test(text.slice(stop, stop + 2)))) continue;
    if (chat ? !m[1] && !digit : !m[1] || !digit || !/[a-z]/.test(handle)) continue;
    // a bracket that is not closed is the sentence's, not the ID's
    const open = m[2] && !m[4] ? m[0].indexOf("[") + 1 : 0, end = m[4] && !m[2] ? 1 : 0;
    out.push({ from: m.index + (open && !m[1] ? open : 0), to: stop - end, handle, chat });
  }
  return out;
}

/** A chat's title where its ID was written; a click opens it. Copied, it is its ID again. */
export function ChatName({ chat: c }: { chat: ChatRef }) {
  return (
    <button type="button" data-copy={idText(c.handle)} onClick={(e) => { e.stopPropagation(); openEarlier(c.handle); }} title={`${c.title}\n${[c.pc ? `on ${c.pc}` : c.place, c.when].filter(Boolean).join(", ")}. Click to open it`}
      className="tz-chat-name"><MessageCircle size={12} strokeWidth={1.75} aria-hidden="true" /><span>{c.title}</span></button>
  );
}

/** Words with the chats they name; `code`: they stood between backticks. */
export function Named({ text, code }: { text: string; code?: boolean }): ReactNode {
  const known = useContext(ChatsCtx), hits = chatsIn(text, known).filter((x) => x.chat);
  if (!hits.length) return code ? <code>{text}</code> : text;
  let at = 0;
  return <>{hits.map((x, i) => { const before = text.slice(at, x.from); at = x.to; return <Fragment key={i}>{before}<ChatName chat={x.chat!} /></Fragment>; })}{text.slice(at)}</>;
}
/** Whether a text may name one: most do not, and cost nothing more. */
export const CHAT_ID = /^(?:(?:chat|conversation) )?\[?[a-kmnp-z2-9]{5}\]?$/i;
export const mayName = (text: string) => /\b[a-kmnp-z2-9]{5}\b/i.test(text) && /\d|chat|conversation/i.test(text);

/** A check: `npx tsx -e 'import("./src/lib/chats.tsx").then(m => m.demo())'`. */
export function demo() {
  const c = (handle: string, title: string): [string, ChatRef] => [handle, { handle, id: handle, title, place: "x", when: "now" }];
  const known = new Map([c("k7m2p", "Fix the retry"), c("again", "A name like a word"), c("9xw3t", "Refund")]);
  const got = (t: string) => chatsIn(t, known).map((x) => `${t.slice(x.from, x.to)}=${x.chat ? x.handle : "?"}`).join("|");
  const want: [string, string][] = [["as in chat k7m2p.", "chat k7m2p=k7m2p"], ["Chat K7M2P and 9xw3t", "Chat K7M2P=k7m2p|9xw3t=9xw3t"], ["see [k7m2p] (and [9xw3t)", "[k7m2p]=k7m2p|9xw3t=9xw3t"], ["do it again", ""], ["chat again", "chat again=again"],
    ["chat about it", ""], ["chat style", ""], ["chat q8w3z", "chat q8w3z=?"], ["q8w3z", ""], ["src/k7m2p.ts a-k7m2p k7m2p.rs https://x.y/k7m2p #k7m2p xk7m2p", ""], ["k7m2p: that one, k7m2p?", "k7m2p=k7m2p|k7m2p=k7m2p"], ["chat 23456", ""], ["chat k7m2p/chat 9xw3t.Then", "chat k7m2p=k7m2p|chat 9xw3t=9xw3t"], ["asinchat k7m2p", "k7m2p=k7m2p"]];
  for (const [t, w] of want) if (got(t) !== w) throw new Error(`chatsIn(${t}): ${got(t)}, wanted ${w}`);
  console.log("chats ok");
}
