// The user's other computers and the conversations on them. Nothing is copied: each conversation stays on the computer it
// runs on, and is shown here live, as on the phone. A folder there is written `@ID|PATH`, and `@ID|~` for the plain chats.
import { createContext } from "react";
/** The computer that the conversation in front runs on, by its short name; null: this one. */
export const OnCtx = createContext<string | null>(null);

export type May = "off" | "asks" | "read" | "write";
export type Computer = { id: string; name: string; system: string; /** this one */ here?: boolean;
  /** reached now (null: it is being called); heard last (seconds) */ on: boolean | null; seen?: number;
  /** what may be done here with its conversations, as it says; `number`: both show it while it is asked */ may: May; number?: string | null;
  /** what it may do with the conversations on this one */ ours: Exclude<May, "asks">;
  /** its number was compared with this one's before: what it may do here can be chosen */ known: boolean;
  /** it said how it is reached; its tazuna is from before computers showed each other their conversations */ able: boolean; old?: boolean; /** why asking it came to nothing */ note?: string;
  /** a terminal there (absent: its tazuna has none to give yet), and why asking for one came to nothing; whether it may have one
   * here */ term?: "no" | "asks" | "yes"; term_note?: string; ours_term?: boolean;
  /** where it keeps its plain chats, and the folders it worked in */ home: string; folders: string[];
  /** conversations opened here before: they can be read while it is away */ kept: string[] };
/** One of its conversations that is at work or waits for an answer now. */
export type FarChat = { id: string; dir: string; title: string; state: "asking" | "working" };
export type Computers = { list: Computer[]; live: FarChat[];
  /** another one asks to see the conversations here, with the number that both show, or (`term`) for a terminal here */ asks?: { ask: number; id: string; name: string; number: string; term?: boolean } | null;
  /** this one is reached while tazuna is closed too */ closed?: boolean; /** counts up with every change of their lists */ rev?: number };

/** The computer a folder is on; null: this one. */
export const farOf = (dir?: string | null) => (dir ? /^@([^|]+)\|/.exec(dir)?.[1] ?? null : null);
export const farHome = (dir?: string | null) => !!dir && /^@[^|]+\|~$/.test(dir);
/** The folder as that computer writes it. */
export const bare = (dir: string) => dir.replace(/^@[^|]+\|/, "");
/** "Suwandre's MacBook Pro" is "MacBook Pro" where there is little room: whose it is says nothing among one's own. */
export const shortName = (name: string) => name.replace(/^\S+(?:['’]s?)\s+(?=\S)/u, "");
/** Out of reach, as far as that matters: one whose conversations are shown here. */
export const away = (c?: Computer | null) => !!c && !c.here && c.on === false;
export const opens = (c?: Computer | null): c is Computer => !!c && !c.here && (c.may === "read" || c.may === "write");

export function demo() {
  const is = (a: unknown, b: unknown) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`computers: ${JSON.stringify(a)}, wanted ${JSON.stringify(b)}`); };
  is([farOf("@pc1|C:\\api"), farOf("C:\\api"), farOf("/x"), farOf(null)], ["pc1", null, null, null]);
  is([farHome("@pc1|~"), farHome("@pc1|~/x"), bare("@pc1|C:\\api")], [true, false, "C:\\api"]);
  is([shortName("Suwandre's MacBook Pro"), shortName("PC 1"), shortName("Anna’s iMac")], ["MacBook Pro", "PC 1", "iMac"]);
}
