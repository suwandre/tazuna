import { useCallback, useEffect, useRef, useState } from "react";

let covers = 0;

/** Where what floats over the window goes: the body, or the modal dialog open over it (the sidebar in a narrow window), under
 * which the body's own can be neither seen nor pressed (its rows' menus could not, review 55). */
export const floatsOn = () => [...document.querySelectorAll<HTMLElement>("dialog[open]")].pop() ?? document.body;

export const FOCUSABLE = 'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])';

/** A modal panel's keyboard behaviour (accessibility pass, 0.1.34): focus moves into it when it opens (unless something
 * inside took it already, such as a search box), Tab and Shift-Tab stay inside it, and focus goes back where it was when
 * it closes; focus taken behind it comes back. The panel's ref, beside role="dialog", aria-modal, a label and tabIndex -1; each panel keeps its own Escape. */
export function useDialog() {
  const cleanup = useRef<(() => void) | undefined>(undefined);
  // where focus was when the panel opened: read at its first render, before a search box inside takes focus
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  // the window under it is out of sight behind frosted glass: what turns and shimmers there waits (styles.css). Every frame
  // of it had the glass drawn anew (review 37)
  useEffect(() => { covers++; document.documentElement.toggleAttribute("data-covered", true); return () => { if (!--covers) document.documentElement.toggleAttribute("data-covered", false); }; }, []);
  return useCallback((el: HTMLElement | null) => {
    cleanup.current?.();
    cleanup.current = undefined;
    if (!el) return;
    if (!el.contains(document.activeElement)) el.focus();
    const trap = (e: KeyboardEvent) => {
      if (e.key !== "Tab") return;
      const items = [...el.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((x) => !x.hasAttribute("disabled") && x.offsetParent !== null);
      if (!items.length) { e.preventDefault(); return; }
      const first = items[0], last = items[items.length - 1], at = document.activeElement;
      if (e.shiftKey && (at === first || at === el)) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && at === last) { e.preventDefault(); first.focus(); }
    };
    el.addEventListener("keydown", trap);
    // focus taken behind the panel (a conversation opening there focuses its message box) comes back; another dialog over
    // this one keeps it, and so does a menu it opened (PopMenu sits on the body: the usage page's range)
    const back = (e: FocusEvent) => { if (!el.contains(e.target as Node) && !(e.target as HTMLElement).closest?.("[role=dialog], [role=alertdialog], [role=menu]")) el.focus(); };
    document.addEventListener("focusin", back);
    // focus goes back once the panel is really gone (React's development mode detaches and attaches it once on opening)
    // and only when nothing else took it (an action that moved on, such as New chat into the composer, keeps its focus).
    // What opened it may be gone with its menu (the model picker's "Sign in from Settings"; in WebKit nothing has the focus
    // by then): to the message box, or what is typed next went nowhere (review 55); not over a selection, which it would
    // clear, nor out of a review
    cleanup.current = () => {
      el.removeEventListener("keydown", trap);
      document.removeEventListener("focusin", back);
      setTimeout(() => {
        if (el.isConnected || !before || (document.activeElement && document.activeElement !== document.body)) return;
        if (before.isConnected && before !== document.body) before.focus();
        else if (getSelection()?.isCollapsed !== false && !document.querySelector("[role=dialog]:not(.tz-out), [role=alertdialog]:not(.tz-out), section[aria-label='Review changes']"))
          document.querySelector<HTMLElement>("textarea[aria-label=Message]")?.focus();
      });
    };
  }, [before]);
}
