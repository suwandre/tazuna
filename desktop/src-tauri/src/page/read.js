// What the agent gets of a page: its text in order, and each thing that can be used with a number. A number stays its element's
// for as long as the page is open, so that what did not change reads the same (the core sends only what did). Beside hand.js (`T`), in a world of
// its own (`tazuna`): the page can neither see nor change it. Text nobody would see (hidden, tiny, in its background's colour) is
// left out: a page could speak to the agent there past the user.
const out = []; let line = "";
for (const [k, r] of T.els) if (!r.deref()?.isConnected) T.els.delete(k);
const number = T.number;
const flush = () => { const t = line.replace(/\s+/g, " ").trim(); if (t) out.push(t); line = ""; };
const seen = (e) => { if (!e.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false; const r = e.getBoundingClientRect(); return r.width > 1 && r.height > 1; };
const rgb = (c) => (c.match(/[\d.]+/g) ?? []).map(Number), legible = new WeakMap();
const plain = (e) => { if (legible.has(e)) return legible.get(e); const c = getComputedStyle(e); let ok = parseFloat(c.fontSize) >= 5 && c.visibility === "visible"; if (ok) { let b = e; while (b && (rgb(getComputedStyle(b).backgroundColor)[3] ?? 1) === 0 && getComputedStyle(b).backgroundImage === "none") b = b.parentElement; if (!b || getComputedStyle(b).backgroundImage === "none") { const x = rgb(c.color), y = b ? rgb(getComputedStyle(b).backgroundColor) : [255, 255, 255]; ok = c.webkitBackgroundClip === "text" || Math.abs(x[0] - y[0]) + Math.abs(x[1] - y[1]) + Math.abs(x[2] - y[2]) > 24; } } legible.set(e, ok); return ok; };
const ROLES = "button link tab menuitem menuitemcheckbox menuitemradio checkbox radio option switch combobox slider spinbutton treeitem".split(" "), USE = `a[href],button,input:not([type=hidden]),textarea,select,summary,${ROLES.map((r) => `[role=${r}]`)},[contenteditable=''],[contenteditable=true]`, BLOCK = /^(block|flex|grid|list-item|table|table-row|flow-root)$/;
// a box that is pressed without saying so (no role, only the hand over it): the outermost one with words of its own, and with
// nothing in it that can be used by itself
const tile = (n, c) => c.cursor === "pointer" && n.parentElement && getComputedStyle(n.parentElement).cursor !== "pointer" && !n.closest("label") && !n.querySelector(USE) && !!T.name(n) && T.name(n, 400).length < 200;
const kind = (n) => { const t = n.tagName; return n.isContentEditable ? "text field" : t === "A" ? "link" : t === "SELECT" ? "choice" : t === "TEXTAREA" ? "text field" : t === "INPUT" ? (/^(checkbox|radio|file|range|color)$/.test(n.type) ? n.type : /^(submit|button|reset|image)$/.test(n.type) ? "button" : n.type === "password" ? "password" : "text field") : ({ combobox: "choice", menuitemcheckbox: "checkbox", menuitemradio: "radio" })[n.getAttribute("role")] ?? n.getAttribute("role") ?? "button"; };
// (a password is never read, not even that there is one of so many letters)
const words = (t) => t.replace(/\s+/g, " ").trim(), value = (n) => (n.type === "password" ? (n.value ? "filled in" : "") : n.isContentEditable ? n.innerText.trim() : n.tagName === "SELECT" ? n.selectedOptions[0]?.text : /^(checkbox|radio)$/.test(n.type) ? (n.checked ? "on" : "off") : ({ true: "on", false: "off" })[n.getAttribute("aria-checked")] ?? n.getAttribute("aria-valuetext") ?? n.getAttribute("aria-valuenow") ?? (n.value || (n.getAttribute("role") === "combobox" ? words(n.innerText) : "")));
// a label's words are its field's name already
const said = (p, t) => { const l = p.closest("label"), f = l?.control; return !!f && seen(f) && f.matches(USE) && words(t).length > 0 && T.name(f, 400).includes(words(t)); };
const walk = (n) => {
  if (n.nodeType === 3) { const p = n.parentElement ?? n.getRootNode().host; if (!n.data.trim()) line += " "; else if (plain(p) && !said(p, n.data)) line += n.data; return; }
  if (n.nodeType !== 1 || n === T.host || /^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|SVG|svg)$/.test(n.tagName)) return;
  // not drawn at all, with all that is in it; one without a size of its own may still hold what is seen
  const c = getComputedStyle(n); if (c.display === "none" || c.opacity === "0" || (c.display !== "contents" && (!n.checkVisibility() || (!seen(n) && !n.shadowRoot && c.overflow !== "visible")))) return;
  if (n.tagName === "BR") return flush();
  const block = BLOCK.test(c.display), apart = c.display.startsWith("inline-"); if (block) flush(); else if (apart) line += " ";
  // (a table's cells stay apart, an empty one keeps its place)
  if (c.display === "table-cell" && n.previousElementSibling) line += " | ";
  // (a tick or a file field that is not drawn itself: its label is what is pressed)
  const of = n.localName === "label" && n.control && !seen(n.control) && /^(checkbox|radio|file)$/.test(n.control.type) ? n.control : n;
  if ((of !== n || n.matches(USE) || tile(n, c)) && seen(n)) { const k = kind(of), v = value(of), called = T.name(n); line += ` [${number(n)} ${k}${called && ` "${called}"`}${v && !/^(button|link|tab|menuitem)$/.test(k) && v !== called ? ` = ${JSON.stringify(v.slice(0, 400))}` : ""}${n.disabled || n.getAttribute("aria-disabled") === "true" ? " (off)" : ""}${n.getAttribute("aria-pressed") === "true" ? " (on)" : ""}${n.getAttribute("aria-expanded") === "true" ? " (open)" : ""}${n.getAttribute("aria-selected") === "true" || n.getAttribute("aria-current") ? " (here)" : ""}] `; if (block) flush(); return; }
  if (n.tagName === "IFRAME") { flush(); let d = null; try { d = n.contentDocument; } catch {} if (d?.body) walk(d.body); else { let h = ""; try { h = new URL(n.src || "about:blank", location).host; } catch {} if (h && n.getBoundingClientRect().height > 20) out.push(`[a frame of ${h}: not readable, take a picture to see it]`); } return; }
  if (n.tagName === "IMG") { if (n.alt) line += ` (picture: ${n.alt.slice(0, 120)}) `; return; } if (n.tagName === "CANVAS" && n.getBoundingClientRect().height > 60) { flush(); out.push("(drawn by script: take a picture to see it)"); return; }
  if (/^H[1-6]$/.test(n.tagName)) line += "#".repeat(+n.tagName[1]) + " "; for (const x of n.localName === "slot" && n.assignedNodes().length ? n.assignedNodes() : (n.shadowRoot ?? n).childNodes) walk(x); if (block) flush(); else if (apart) line += " ";
};
// a dialog over the page is what can be used now: first, and said so
const over = [...document.querySelectorAll("dialog[open], [role=dialog], [role=alertdialog], [aria-modal=true]")].filter(seen).pop(); if (over) { out.push("(over the page:)"); walk(over); flush(); out.push("(under it:)"); }
walk(document.body); flush();
const room = Math.round(document.documentElement.scrollHeight - innerHeight), says = document.querySelector("input[type=password]") && [...document.querySelectorAll("input[type=password]")].some(seen);
return { title: document.title, url: location.href, at: room > 40 ? `${Math.round((scrollY / room) * 100)}% down` : "", login: !!says, lines: out };
