// What changes place or size in an answer does it in sight (desktop/DESIGN.md, Motion): the change is made at once, and what
// moved glides there from where it was. Nothing moves under reduced motion.
import { flushSync } from "react-dom";
import { still } from "./live";

const EASE = "cubic-bezier(0.2, 0, 0, 1)";

/** `change` puts something else in `box`: the box goes to its new height, what is in it fades in. */
export function glide(box: HTMLElement | null, change: () => void) {
  const from = box?.offsetHeight ?? 0;
  flushSync(change);
  if (!box || !from || still()) return;
  const to = box.offsetHeight;
  if (from !== to) {
    box.style.overflow = "clip";
    const a = box.animate({ height: [`${from}px`, `${to}px`] }, { duration: 180, easing: EASE });
    a.onfinish = a.oncancel = () => { box.style.overflow = ""; };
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
