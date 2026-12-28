// What changes place or size does it in sight (desktop/DESIGN.md, Motion): the change is made at once, and what moved glides
// there from where it was. Nothing moves under reduced motion.
import { flushSync } from "react-dom";
import { still } from "./live";

export const EASE = "cubic-bezier(0.2, 0, 0, 1)";

/** `change` puts something else in `box`: the box goes to its new height, what is in it fades in. */
export function glide(box: HTMLElement | null, change: () => void) {
  const from = box?.offsetHeight ?? 0;
  flushSync(change);
  grow(box, from);
}
/** The same where the change was already made: from the height it had. */
export function grow(box: HTMLElement | null, from: number) {
  if (!box || !from || still()) return;
  // (one still on its way goes on from where it is)
  const going = () => box.getAnimations().filter((a) => a.id === "tz-grow");
  for (const a of going()) a.cancel();
  const to = box.offsetHeight;
  if (from !== to) {
    box.style.overflow = "clip";
    const a = box.animate({ height: [`${from}px`, `${to}px`] }, { id: "tz-grow", duration: 180, easing: EASE });
    a.onfinish = a.oncancel = () => { if (!going().length) box.style.overflow = ""; };
  }
  box.firstElementChild?.animate({ opacity: [0, 1] }, { duration: 160, easing: "ease-out" });
}

/** `change` puts the children of `list` in another order: each glides from where it stood. */
export function reorder(list: HTMLElement | null, change: () => void) {
  const was = new Map([...(list?.children ?? [])].map((e) => [e, (e as HTMLElement).offsetTop]));
  flushSync(change);
  if (still()) return;
  for (const [e, top] of was) {
    const by = e.isConnected ? top - (e as HTMLElement).offsetTop : 0;
    if (by) e.animate({ transform: [`translateY(${by}px)`, "none"] }, { duration: 220, easing: EASE });
  }
}

/** The message box has two places, the start page's middle and a conversation's foot, and React draws a new one in each: the
 * new one starts where the old one stood, at its size, and glides to its own (review 55: it was in the middle in one frame
 * and at the foot in the next). `middle`: where this one stands. What it returns is called as the box goes. */
let left: { at: DOMRect; middle: boolean; when: number } | null = null;
export function boxGlide(box: HTMLElement, middle: boolean): () => void {
  const was = left;
  left = null;
  if (was && was.middle !== middle && performance.now() - was.when < 100 && !still()) {
    const to = box.getBoundingClientRect(), by = was.at.height - to.height;
    // (its margin gives back what its height has over: the room around it is as it will be, and nothing else moves. Over the
    // transcript's own fade while it passes)
    box.style.overflow = "clip"; box.style.zIndex = "2";
    const a = box.animate({ height: [`${was.at.height}px`, `${to.height}px`], marginTop: [`${-by}px`, "0px"], transform: [`translate(${was.at.left - to.left}px, ${was.at.bottom - to.bottom}px)`, "none"] }, { duration: 260, easing: EASE });
    a.onfinish = a.oncancel = () => { box.style.overflow = box.style.zIndex = ""; };
    for (const part of box.children) if (part.tagName !== "TEXTAREA") part.animate({ opacity: [0, 1] }, { duration: 200, easing: "ease-out" });
    // (a line under or over the box waits for it)
    for (const by of box.parentElement?.children ?? []) if (by !== box) by.animate({ opacity: [0, 1] }, { duration: 140, delay: 180, easing: "ease-out", fill: "backwards" });
  }
  return () => { left = { at: box.getBoundingClientRect(), middle, when: performance.now() }; };
}

/** What stood in the sheet stays a moment as a copy while the next thing comes in over it, so one gives way to the other and
 * no blank frame stands between them: `parts` of `root` that are in sight, each where it was, `up` as they go. Called while
 * they are still in the page. A very long answer goes at once: its copy would cost more than it shows. */
export function leaves(root: HTMLElement | null, parts: string, up = 0) {
  const sheet = root?.closest("main");
  if (!root || !sheet || still()) return;
  const m = sheet.getBoundingClientRect(), r = root.getBoundingClientRect(), copy = document.createElement("div");
  const seen = [...root.querySelectorAll<HTMLElement>(parts)].map((e) => [e, e.getBoundingClientRect()] as const).filter(([, b]) => b.height && b.bottom > r.top && b.top < r.bottom);
  if (!seen.length || seen.reduce((n, [e]) => n + e.getElementsByTagName("*").length, 0) > 4000) return;
  copy.inert = true;
  copy.setAttribute("aria-hidden", "true");
  copy.className = "tz-doc-edges tz-leaves";
  copy.style.cssText = `left:${r.left - m.left}px;top:${r.top - m.top}px;width:${r.width}px;height:${r.height}px`;
  for (const [e, b] of seen) {
    const c = e.cloneNode(true) as HTMLElement;
    c.style.cssText += `;position:absolute;margin:0;left:${b.left - r.left}px;top:${b.top - r.top}px;width:${b.width}px;height:${b.height}px`;
    c.removeAttribute("data-msg");
    for (const x of c.querySelectorAll("[role=menu], [role=dialog], [role=alert]")) x.removeAttribute("role");
    copy.append(c);
  }
  sheet.append(copy);
  const a = copy.animate({ opacity: [1, 0], transform: ["none", `translateY(${-up}px)`] }, { duration: up ? 160 : 110, easing: "ease-in", fill: "forwards" });
  a.onfinish = a.oncancel = () => copy.remove();
}
