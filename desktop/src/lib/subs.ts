import { createContext, lazy } from "react";

/** A subagent's Watch or Open in the transcript: its detail in the Subagents tab (App provides it; none where the tab cannot
 * show: a side chat holds the column, or the transcript is a side chat's or a subagent's own). Apart from Transcript.tsx,
 * so the subagents' own module (loaded later) and its check load without it. */
export const SubOpen = createContext<((id: string) => void) | undefined>(undefined);

/** The subagents' parts (components/Subagents.tsx), loaded the first time one shows: one lazy component for all of them, so
 * once one has drawn the others draw at once (a second lazy of the same module showed plain step rows for ~2 s first). */
export const SubPart = lazy(() => import("../components/Subagents").then(({ Part }) => ({ default: Part })));
