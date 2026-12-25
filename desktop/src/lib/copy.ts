// What a copy from the conversation holds: the words selected as they read on the page. The browser's own left out what is
// drawn and not written (a list's numbers and bullets, a ticked box), broke a formula into a line for each letter, ran one
// answer into the next question, and took a code block's "Wrap" and "Copy" along (review 31). As text: numbers, bullets,
// [x], TeX between $, a table's cells with tabs between them (they paste into a sheet's; its chart is copied as them too), a
// diagram's source, a picture's words, an empty line between paragraphs.
// As HTML for a mail or a document: the same words in plain tags, none of the window's fonts and colours.

type Said = { text: string; html: string };
const NOTHING: Said = { text: "", html: "" };
const TAGS = /^(?:P|H[1-6]|UL|OL|LI|PRE|CODE|STRONG|EM|DEL|BLOCKQUOTE|TABLE|THEAD|TBODY|TR|TH|TD|SUB|SUP|KBD)$/;
const escape = (t: string) => t.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

/** The line ends an element keeps between itself and what is beside it: 2 is an empty line. */
function apart(n: Node): number {
  if (!(n instanceof Element)) return 0;
  if (/^(?:P|H[1-6]|PRE|BLOCKQUOTE|TABLE|HR|FIGURE)$/.test(n.tagName) || n.matches("[data-msg], .code-block, .table-wrap, .tz-table, .math-block, .prose-answer")) return 2;
  if (/^[UO]L$/.test(n.tagName)) return n.parentElement?.tagName === "LI" ? 1 : 2;
  return n instanceof HTMLElement && !/^T[HD]$/.test(n.tagName) && !/^(?:inline|contents|none)/.test(getComputedStyle(n).display) ? 1 : 0;
}

function said(n: Node, r: Range): Said {
  if (!r.intersectsNode(n)) return NOTHING;
  if (n instanceof Text) {
    const css = getComputedStyle(n.parentElement!);
    if ((css.webkitUserSelect || css.userSelect) === "none") return NOTHING; // (WebKit's unprefixed one says "auto")
    const text = n.data.slice(n === r.startContainer ? r.startOffset : 0, n === r.endContainer ? r.endOffset : undefined);
    return { text, html: n.parentElement!.closest("pre") ? escape(text) : escape(text).replace(/\n/g, "<br>") };
  }
  if (!(n instanceof Element)) return NOTHING;
  if (n.tagName === "BR") return { text: "\n", html: "<br>" };
  if (n.tagName === "HR") return { text: "---", html: "<hr>" };
  const tex = n.getAttribute("data-tex");
  if (tex != null) { const mark = n.closest(".math-block") ? "$$" : "$", text = mark + tex + mark; return { text, html: escape(text) }; }
  const as = n.getAttribute("data-copy"); // what is drawn from text is copied as that text
  if (as != null) return { text: as, html: `<pre>${escape(as)}</pre>` };
  let text = "", html = "", before = 0;
  for (const c of n.childNodes) {
    const s = said(c, r), gap = apart(c);
    if (!s.text) continue;
    if (text) {
      if (n.tagName === "TR") text += "\t";
      else { const want = Math.max(gap, before), has = /\n*$/.exec(text)![0].length; text += "\n".repeat(Math.max(0, want - has)); }
    }
    text += s.text; html += s.html; before = gap;
  }
  if (!text) return NOTHING;
  if (/^T[HD]$/.test(n.tagName)) text = text.replace(/\s*\n\s*/g, " ");
  if (n.tagName === "PRE") text = text.replace(/\n$/, "");
  if (n.tagName === "LI") {
    // its number or bullet, unless the selection starts inside its words (a part of one item is only those words)
    const inside = n.contains(r.startContainer), list = n.parentElement as HTMLOListElement, at = [...list.children].indexOf(n) + (list.start || 1);
    const box = n.querySelector(":scope > .task-box, :scope > p:first-child > .task-box"), done = box?.getAttribute("aria-label") === "done";
    const mark = `${list.tagName === "OL" ? `${at}.` : "-"} ${box ? (done ? "[x] " : "[ ] ") : ""}`;
    if (!inside || (r.startOffset === 0 && r.startContainer === firstWords(n) && !n.contains(r.endContainer))) text = mark + text.replace(/\n(?=[^\n])/g, `\n${" ".repeat(list.tagName === "OL" ? `${at}. `.length : 2)}`);
    return { text, html: `<li${list.tagName === "OL" ? ` value="${at}"` : ""}>${box ? (done ? "[x] " : "[ ] ") : ""}${html}</li>` };
  }
  if (n.tagName === "A") { const to = n.getAttribute("href") ?? ""; return { text, html: /^https?:/.test(to) ? `<a href="${escape(to)}">${html}</a>` : html }; }
  const tag = n.tagName.toLowerCase();
  return { text, html: TAGS.test(n.tagName) ? `<${tag}>${html}</${tag}>` : apart(n) && !n.closest("pre") && !n.querySelector("p,div,ul,ol,table,pre") ? `<div>${html}</div>` : html };
}
const firstWords = (e: Element) => document.createTreeWalker(e, NodeFilter.SHOW_TEXT).nextNode();

/** A selection in the conversation's words as text and as HTML; null for one anywhere else (a diff, a field). */
export function copied(s: Selection | null): Said | null {
  if (!s || s.isCollapsed || !s.rangeCount) return null;
  const r = s.getRangeAt(0), c = r.commonAncestorContainer, el = c instanceof Element ? c : c.parentElement;
  const words = el?.closest(".prose-answer") ?? (el?.querySelector(".prose-answer") ? el : null);
  if (!words) return null;
  const out = said(words, r);
  return out.text.trim() ? { text: out.text.replace(/^\n+|\n+$/g, ""), html: out.html } : null;
}

export function installCopy() {
  document.addEventListener("copy", (e) => {
    if ((e.target as Element | null)?.closest?.("input, textarea, [contenteditable]")) return;
    const c = copied(getSelection());
    if (!c || !e.clipboardData) return;
    e.preventDefault();
    e.clipboardData.setData("text/plain", c.text);
    e.clipboardData.setData("text/html", c.html);
  });
}
