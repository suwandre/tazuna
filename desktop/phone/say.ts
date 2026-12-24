// What a question is called: on its card (ask.tsx) and in its notification (sw.ts).
export const own = (tool: string) => tool.replace(/^mcp__\w+?__/, "");
export const isShell = (tool: string) => /^(bash|powershell)$/i.test(own(tool));
export const writes = (tool: string) => /^(multi_?edit|edit|write|notebookedit)$/i.test(own(tool));
export const asks = (tool: string, question?: string | null, plan?: boolean) => question || (plan ? "Go ahead with this plan?" : isShell(tool) ? "Allow a shell command?" : writes(tool) ? "Allow this edit?" : `Allow ${own(tool)}?`);

/** Where a tap on a notification leads: a conversation of the computer that knows this phone as `p`, or its usage. */
export type Goes = { p?: string; c?: string; d?: string; use?: boolean };
