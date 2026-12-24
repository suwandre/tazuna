// Mermaid, for the diagrams an answer writes (components/Diagram.tsx), read from the app only once one is there to draw.
// Six kinds, each its own piece: what answers write, a third of the size of all of them. A diagram comes back as a picture:
// an SVG in an <img> can run nothing and load nothing, whatever its text asks for.
import { initialize, registerPlugins, render } from "mermaid/slim";

const kinds = registerPlugins([
  { id: "flowchart", loader: () => import("@mermaid-js/diagram-flowchart") },
  { id: "sequence", loader: () => import("@mermaid-js/diagram-sequence") },
  { id: "state", loader: () => import("@mermaid-js/diagram-state") },
  { id: "class", loader: () => import("@mermaid-js/diagram-class") },
  { id: "er", loader: () => import("@mermaid-js/diagram-er") },
  { id: "gantt", loader: () => import("@mermaid-js/diagram-gantt") },
]);

export type Drawing = { src: string; w: number; h: number };
let n = 0;
// A sequence between seven parts was 1,700 px wide, half of it out of sight: one wider than the column shows at its least
// size (Diagram.tsx) is drawn closer, long messages in lines (2026-12-24, what models wrote: bench/drawings). Said at the
// source's end, so a mistake keeps its line and what comes before a diagram stays before it.
const FITS = 888, CLOSER = `\n%%{init: ${JSON.stringify({ sequence: { actorMargin: 20, width: 95, wrap: true, messageMargin: 28 } })}}%%`;
const wide = (svg: string) => Number(/viewBox="[-\d.]+ [-\d.]+ ([\d.]+)/.exec(svg)?.[1]) > FITS;

/** `source` drawn in `colours`, the window's of now (Diagram.tsx `COLOURS`). Fails with Mermaid's own error: a mistake names its line. */
export async function draw(source: string, colours: string[]): Promise<Drawing> {
  await kinds;
  const [main, card, field, ink, muted, soft, line, live, note, bad] = colours;
  // every colour is said: what Mermaid works out for itself is yellow and white in dark, and in a CSS older systems cannot read
  const words = Object.fromEntries(["primary", "node", "actor", "signal", "label", "note", "flowchartEdgeLabel", "stateEdgeLabel", "classEdgeLabel", "erEdgeLabel", "erRowOdd", "erRowEven", "loop"].map((k) => [`${k}TextColor`, ink]));
  initialize({
    startOnLoad: false, securityLevel: "strict", theme: "base",
    flowchart: { padding: 10, nodeSpacing: 30, rankSpacing: 30 }, sequence: { mirrorActors: false, actorMargin: 90, messageMargin: 34, height: 40 },
    er: { entityPadding: 8, nodeSpacing: 40, diagramPadding: 8 }, // (its rows no closer than Mermaid's own 80: the names covered the lines' ends, "zero or many" read "many")
    gantt: { useWidth: 680, fontSize: 12, sectionFontSize: 12, axisFormat: "%d %b" }, // (a column's width: at its own 1,200 the dates were 8 px)
    themeVariables: {
      ...words, darkMode: document.documentElement.classList.contains("dark"), fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif", fontSize: "14px",
      textColor: ink, titleColor: ink, flowchartEdgeLabelColor: ink, stateEdgeLabelColor: ink, classEdgeLabelColor: ink, erEdgeLabelColor: ink,
      background: card, primaryColor: field, primaryBorderColor: line, secondaryColor: card, tertiaryColor: card, mainBkg: field, nodeBorder: line, lineColor: muted, edgeLabelBackground: card,
      clusterBkg: main, clusterBorder: line, compositeBackground: main, erMarkerFill: card, actorBkg: field, actorBorder: line, actorLineColor: line, signalColor: muted, activationBkgColor: line, activationBorderColor: line,
      noteBkgColor: note, noteBorderColor: line, sectionBkgColor: field, altSectionBkgColor: card, gridColor: soft, todayLineColor: live,
      taskBkgColor: line, taskBorderColor: line, taskTextColor: ink, taskTextDarkColor: ink, taskTextLightColor: ink, taskTextOutsideColor: ink, activeTaskBkgColor: note, activeTaskBorderColor: live, doneTaskBkgColor: field, doneTaskBorderColor: line, critBkgColor: field, critBorderColor: bad,
    },
  });
  let { svg, diagramType } = await render(`tz-d${n++}`, source);
  if (diagramType === "sequence" && wide(svg)) ({ svg } = await render(`tz-d${n++}`, source + CLOSER));
  const el = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement, [, , w, h] = (el.getAttribute("viewBox") ?? "0 0 600 300").split(/[\s,]+/).map(Number);
  el.setAttribute("width", String(w)); el.setAttribute("height", String(h));
  el.style.removeProperty("max-width"); // (its colours are variables in the same attribute)
  for (const box of el.querySelectorAll('rect[rx="6"][stroke-width="1"]')) box.setAttribute("stroke", "none"); // (a line's label is words, not one more box)
  // (a Gantt's axis over a few days names each of them once, not at every quarter of it)
  let day = "";
  for (const t of el.querySelectorAll("g.tick > text")) if (t.textContent === day) t.remove(); else day = t.textContent ?? "";
  return { src: `data:image/svg+xml,${encodeURIComponent(new XMLSerializer().serializeToString(el))}`, w: Math.round(w), h: Math.round(h) };
}
