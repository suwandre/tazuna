import { createContext, lazy } from "react";

/** A subagent's Watch or Open in the transcript: its detail in the Subagents tab (App provides it; none where the tab cannot
 * show: a side chat holds the column, or the transcript is a side chat's or a subagent's own). Apart from Transcript.tsx,
 * so the subagents' own module (loaded later) and its check load without it. */
export const SubOpen = createContext<((id: string) => void) | undefined>(undefined);

/** The subagents' parts (components/Subagents.tsx), loaded the first time one shows: one lazy component for all of them, so
 * once one has drawn the others draw at once (a second lazy of the same module showed plain step rows for ~2 s first). */
export const SubPart = lazy(() => import("../components/Subagents").then(({ Part }) => ({ default: Part })));

/** Which face a subagent has (Subagents.tsx): its place among its conversation's, the first started first, so it is the same one in
 * the card, the transcript and its tab, and again when the conversation is reopened. App tells of them before any is drawn. */
const places = new Map<string, number>();
export function meetSubs(subs: { id: string; started_at: number }[]) { if (subs.some((s) => !places.has(s.id))) [...subs].sort((a, b) => a.started_at - b.started_at || (a.id < b.id ? -1 : 1)).forEach((s, i) => places.set(s.id, i)); }
export const placeOfSub = (id: string) => places.get(id) ?? 0;
