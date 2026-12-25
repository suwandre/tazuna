// Settings > Phone: what the phone host (the core's phone/host.rs) says about this computer's phones.
import { timeSaid } from "./automations";

export type Phone = { id: string; name: string; /** when it was here last (seconds) */ seen: number; may: "write" | "read"; /** connected now */ here: boolean };
export type PhoneState = {
  /** a phone is set up, or a code is shown: before that nothing of it runs */
  on: boolean; phones: Phone[];
  /** a phone that knew the code, and the number it shows */
  asks?: { id: number; name: string; number: string } | null;
  code?: { code: string; link: string | null; /** what is waited for while there is none */ wait?: string | null; /** the link as a picture, a row of 0 and 1 each */ qr: string[] | null; secs: number } | null;
  way?: "relay" | "tailscale";
  /** a relay is set (`tazuna phone relay`): there is a way to choose */
  relay?: boolean;
  /** what Tailscale still needs before a phone can come: a step of `TAILSCALE`, from 1 */
  step?: number | null;
  /** a phone was just allowed, and nothing keeps this computer reachable once tazuna is closed: asked once */
  offer?: boolean;
  /** what that way is: who is in between, and whose page the phone opens */
  about?: string;
  /** null: phones can come; else why not ("": it is just being opened) */
  off?: string | null;
  /** phones that come the way chosen before: they were not here since */
  still?: string[];
  closed?: boolean; awake?: boolean;
};

/** When a phone was here: "today 14:07", "yesterday", "on 3 Dec". */
export function seenSaid(sec: number, now = new Date()): string {
  const d = new Date(sec * 1000), day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime(), days = Math.round((day(now) - day(d)) / 86_400_000);
  return days <= 0 ? `today ${timeSaid(d)}` : days === 1 ? "yesterday" : `on ${d.toLocaleDateString(undefined, { day: "numeric", month: "short", ...(d.getFullYear() !== now.getFullYear() && { year: "numeric" }) })}`;
}

/** The dark fields of a picture to scan as one path, `quiet` fields around it. */
export const qrPath = (rows: string[], quiet = 2) => rows.map((r, y) => [...r.matchAll(/1+/g)].map((m) => `M${m.index + quiet} ${y + quiet}h${m[0].length}v1h-${m[0].length}z`).join("")).join("");

/** What Tailscale needs, in the order it is done: as src/ui/phone.rs `STEPS` has it. `at`: the page it is done on. */
export const TAILSCALE: { say: string; at?: string; url?: string }[] = [
  { say: "Install it here and on your phone", at: "Get Tailscale", url: "https://tailscale.com/download" },
  { say: "Sign in on both, with the same account" },
  { say: "Switch on MagicDNS and HTTPS Certificates, under DNS in its admin console. That lists this computer's name publicly.", at: "Open the console", url: "https://console.tailscale.com/admin/dns" },
];
