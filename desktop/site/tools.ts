// For an AI agent in the visitor's own browser (WebMCP): the website's search, and how to get tazuna. Both only read. A browser without WebMCP has
// neither place to put them, and nothing happens. The specification is a draft: `toolManager` is its present form, `modelContext` what Chrome has so far.
type Tool = { name: string; title: string; description: string; inputSchema: object; outputSchema: object; execute: (input: Record<string, unknown>) => Promise<object> };
type Place = { registerTool(tool: object): unknown };
const text = { type: "string" }, annotations = { readOnlyHint: true };

export function tools(systems: string[], mine: string, get: (system: string) => object) {
  const all: Tool[] = [
    { name: "search_site", title: "Search tazuna.fyi", description: "Finds passages of this website about tazuna, as Markdown. Keywords find more than whole sentences.",
      inputSchema: { type: "object", properties: { query: { ...text, description: "Keywords, for example: memory", maxLength: 8000 } }, required: ["query"] }, outputSchema: { type: "object", properties: { markdown: text }, required: ["markdown"] },
      execute: async ({ query }) => { const a = await fetch(`/.well-known/search?q=${encodeURIComponent(String(query ?? ""))}`); if (!a.ok) throw new Error(`The search does not answer (${a.status}).`); return { markdown: await a.text() }; } },
    { name: "get_tazuna", title: "How to get tazuna", description: "The terminal's install command and the desktop app's file for a system. It installs and downloads nothing.",
      inputSchema: { type: "object", properties: { system: { ...text, enum: systems, description: "Without it: the visitor's own" } } }, outputSchema: { type: "object", properties: { system: text, terminal: text, desktop: text, note: text, guide: text }, required: ["system", "terminal", "desktop", "guide"] },
      execute: async ({ system = mine }) => { if (!systems.includes(String(system))) throw new Error(`There is tazuna for ${systems.join(", ")}.`); return { system, ...get(String(system)) }; } },
  ];
  const now = (window as { toolManager?: Place }).toolManager, before = (document as { modelContext?: Place }).modelContext ?? (navigator as { modelContext?: Place }).modelContext;
  for (const { description, inputSchema, outputSchema, ...tool } of all) {
    // (a browser that refuses one goes without it: the page is for people first)
    const put = async () => (now ? now.registerTool({ ...tool, annotations, naturalLanguageProperties: { description, inputSchema, outputSchema } }) : before?.registerTool?.({ ...tool, annotations, description, inputSchema }));
    put().catch(() => {});
  }
}
