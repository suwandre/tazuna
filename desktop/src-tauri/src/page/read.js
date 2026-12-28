// What the agent gets of a page: its text in order, and each thing that can be used with a number. A number stays its element's
// for as long as the page is open, so that what did not change reads the same (the core sends only what did). Beside hand.js (`T`), in a world of
// its own (`tazuna`): the page can neither see nor change it. Text nobody would see (hidden, tiny, in its background's colour) is
// left out: a page could speak to the agent there past the user.
const out = []; let line = "";
for (const [k, r] of T.els) if (!r.deref()?.isConnected) T.els.delete(k);
const number = T.number;
const flush = () => { const t = line.replace(/\s+/g, " ").trim(); if (t) out.push(t); line = ""; };
// (what fades in once it is scrolled to is there for the user, who only has to scroll: not one that is see-through in sight)
const later = (e) => { for (let p = e; p; p = up(p)) { const c = getComputedStyle(p); if (c.opacity !== "0") continue; const r = p.getBoundingClientRect(); return /^(static|relative)$/.test(c.position) && r.height > 1 && (r.top >= innerHeight - 1 || r.bottom <= 0); } return false; };
const seen = (e) => { if (!e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && !(e.checkVisibility({ visibilityProperty: true }) && later(e))) return false; const r = e.getBoundingClientRect(); return r.width > 1 && r.height > 1; };
// a colour as the page draws it, whatever it is written in ("oklch(0.98 0 0)"): red, green, blue, and how solid it is
const pen = document.createElement("canvas").getContext("2d", { willReadFrequently: true }), paints = new Map();
const paint = (c) => { let v = paints.get(c); if (!v) { const m = c.match(/^rgba?\(([\d.]+), ([\d.]+), ([\d.]+)(?:, ([\d.]+))?\)$/); if (m) v = [+m[1], +m[2], +m[3], +(m[4] ?? 1)]; else { pen.clearRect(0, 0, 1, 1); pen.fillStyle = c; pen.fillRect(0, 0, 1, 1); const d = pen.getImageData(0, 0, 1, 1).data; v = [d[0], d[1], d[2], d[3] / 255]; } paints.set(c, v); } return v; };
const mix = (v, on) => [0, 1, 2].map((i) => v[i] * v[3] + on[i] * (1 - v[3])), alike = (x, y) => Math.abs(x[0] - y[0]) + Math.abs(x[1] - y[1]) + Math.abs(x[2] - y[2]) <= 24;
// what is behind an element: every colour up to the first solid one, together; null for a picture. Behind the page itself is
// the engine's own colour, white, or dark where the page follows the system
let own; const sheet = () => { if (!own) { const e = document.createElement("div"); e.style.cssText = "all:initial;color-scheme:inherit;display:none;background:Canvas"; document.documentElement.append(e); own = paint(getComputedStyle(e).backgroundColor); e.remove(); if (!own[3]) own = [255, 255, 255, 1]; } return own; };
const DRAWN = /^(img|video|canvas|svg)$/i, grounds = new WeakMap(), up = (e) => e.assignedSlot ?? e.parentElement ?? e.getRootNode().host ?? e.ownerDocument.defaultView?.frameElement;
const ground = (e) => { if (!e) return sheet(); if (grounds.has(e)) return grounds.get(e); const c = getComputedStyle(e), v = paint(c.backgroundColor); let g = null; if (c.backgroundImage === "none" && !DRAWN.test(e.tagName)) { g = v; if (v[3] < 1) { g = ground(up(e)); g &&= mix(v, g); } } grounds.set(e, g); return g; };
// (a headline over a picture that stands beside it in the page, not around it)
const layers = new Map(), over = (e, x) => { const root = e.getRootNode(); if (!layers.has(root)) layers.set(root, [...root.querySelectorAll("*")].filter((l) => { if (DRAWN.test(l.tagName)) return true; const c = getComputedStyle(l); return c.backgroundImage !== "none" || paint(c.backgroundColor)[3] > 0.5; }).map((l) => [l, l.getBoundingClientRect()]));
  const r = e.getBoundingClientRect(), X = r.left + r.width / 2, Y = r.top + r.height / 2; return layers.get(root).some(([l, q]) => q.left <= X && q.right >= X && q.top <= Y && q.bottom >= Y && !l.contains(e) && !e.contains(l) && !(ground(l) && alike(x, ground(l)))); };
const legible = new WeakMap(), plain = (e) => { if (legible.has(e)) return legible.get(e); const c = getComputedStyle(e); let ok = parseFloat(c.fontSize) >= 5 && c.visibility === "visible";
  if (ok && !/text/.test(c.webkitBackgroundClip)) { const v = paint(c.webkitTextFillColor || c.color), g = ground(e); ok = v[3] > 0.05; if (ok && g) { const x = mix(v, g); ok = !alike(x, g) || over(e, x); } } legible.set(e, ok); return ok; };
const ROLES = "button link tab menuitem menuitemcheckbox menuitemradio checkbox radio option switch combobox slider spinbutton treeitem".split(" "), USE = `a[href],button,input:not([type=hidden]),textarea,select,summary,${ROLES.map((r) => `[role=${r}]`)},[contenteditable=''],[contenteditable=true]`, BLOCK = /^(block|flex|grid|list-item|table|table-row|flow-root)$/;
// a box that is pressed without saying so (no role, only the hand over it): the outermost one with words of its own, and with
// nothing in it that can be used by itself
const tile = (n, c) => c.cursor === "pointer" && n.parentElement && getComputedStyle(n.parentElement).cursor !== "pointer" && !n.closest("label") && !n.querySelector(USE) && !!T.name(n) && T.name(n, 400).length < 200;
const kind = (n) => { const t = n.tagName; return n.isContentEditable ? "text field" : t === "A" ? "link" : t === "SELECT" ? "choice" : t === "TEXTAREA" ? "text field" : t === "INPUT" ? (/^(checkbox|radio|file|range|color)$/.test(n.type) ? n.type : /^(submit|button|reset|image)$/.test(n.type) ? "button" : n.type === "password" ? "password" : "text field") : ({ combobox: "choice", menuitemcheckbox: "checkbox", menuitemradio: "radio" })[n.getAttribute("role")] ?? n.getAttribute("role") ?? "button"; };
// (a password is never read, not even that there is one of so many letters)
const cut = (t, n) => (t.length > n ? `${t.slice(0, n - 1)}…` : t), words = (t) => t.replace(/\s+/g, " ").trim(), value = (n) => (n.type === "password" ? (n.value ? "filled in" : "") : n.isContentEditable ? n.innerText.trim() : n.tagName === "SELECT" ? n.selectedOptions[0]?.text : /^(checkbox|radio)$/.test(n.type) ? (n.checked ? "on" : "off") : ({ true: "on", false: "off" })[n.getAttribute("aria-checked")] ?? n.getAttribute("aria-valuetext") ?? n.getAttribute("aria-valuenow") ?? (n.value || (n.getAttribute("role") === "combobox" ? words(n.innerText) : "")));
const news = (t, l) => { const has = new Set(l.toLowerCase().match(/[\p{L}\p{N}]+/gu)); return (t.toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? []).filter((w) => !has.has(w)).length > 2; };
// a label's words are its field's name already
const said = (p, t) => { const l = p.closest("label"), f = l?.control; return !!f && seen(f) && f.matches(USE) && words(t).length > 0 && T.name(f, 400).includes(words(t)); };
const walk = (n) => {
  if (n.nodeType === 3) { const p = n.parentElement ?? n.getRootNode().host; if (!n.data.trim()) line += " "; else if (plain(p) && !said(p, n.data)) line += n.data; return; }
  if (n.nodeType !== 1 || n === T.host || /^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|SVG|svg)$/.test(n.tagName)) return;
  // not drawn at all, with all that is in it; one without a size of its own may still hold what is seen
  const c = getComputedStyle(n); if (c.display === "none" || (c.opacity === "0" && !later(n)) || (c.display !== "contents" && (!n.checkVisibility() || (!seen(n) && !n.shadowRoot && c.overflow !== "visible")))) return;
  if (n.tagName === "BR") return flush();
  const block = BLOCK.test(c.display), apart = c.display.startsWith("inline-"); if (block) flush(); else if (apart) line += " ";
  // (a table's cells stay apart, an empty one keeps its place)
  if (c.display === "table-cell" && n.previousElementSibling) line += " | ";
  // (a tick or a file field that is not drawn itself: its label is what is pressed)
  const of = n.localName === "label" && n.control && !seen(n.control) && /^(checkbox|radio|file)$/.test(n.control.type) ? n.control : n;
  // (a link's words are the page's: all of them, and what is written on it beside the name it was given; one with others in it,
  // a branch of a tree or a card with buttons, has its number and goes on)
  if ((of !== n || n.matches(USE) || tile(n, c)) && seen(n)) { const k = kind(of), v = value(of), text = k === "link" || k === "button" || of !== n ? words(n.innerText ?? "") : "", label = T.name(n, 2000), more = !!text && !label.includes(text) && news(text, label), inside = !/field|choice/.test(k) && [...n.querySelectorAll(USE)].some(seen), called = inside && !n.hasAttribute("aria-label") ? "" : label;
    line += ` [${number(n)} ${k}${called && ` "${called}"`}${v && !/^(button|link|tab|menuitem)$/.test(k) && v !== called ? ` = ${JSON.stringify(v.slice(0, 400))}` : ""}${n.disabled || n.getAttribute("aria-disabled") === "true" ? " (off)" : ""}${n.getAttribute("aria-pressed") === "true" ? " (on)" : ""}${n.getAttribute("aria-expanded") === "true" ? " (open)" : ""}${n.getAttribute("aria-selected") === "true" || n.getAttribute("aria-current") ? " (here)" : ""}] `; if (!inside) { if (more) line += `${cut(text, 2000)} `; if (block) flush(); return; } }
  // (a frame of another site, something drawn by script: no words of it can be had, but it has a number, to be looked at and pressed)
  if (n.tagName === "IFRAME" || n.tagName === "CANVAS") { const r = n.getBoundingClientRect(), what = T.blind(n); if (what || n.tagName === "CANVAS") flush(); if (!what) { flush(); if (n.contentDocument?.body) walk(n.contentDocument.body); } else if (r.height > (what === "frame" ? 20 : 60) && r.width > 20 && seen(n)) { const l = T.title(n); out.push(`[${number(n)} ${what}${l && ` "${l}"`}]`); } return; }
  if (n.tagName === "IMG") { if (n.alt) line += ` (picture: ${cut(n.alt, 400)}) `; return; }
  if (/^H[1-6]$/.test(n.tagName)) line += "#".repeat(+n.tagName[1]) + " "; for (const x of n.localName === "slot" && n.assignedNodes().length ? n.assignedNodes() : (n.shadowRoot ?? n).childNodes) walk(x); if (block) flush(); else if (apart) line += " ";
};
// a dialog over the page is what can be used now: first, and said so
const top = [...document.querySelectorAll("dialog[open], [role=dialog], [role=alertdialog], [aria-modal=true]")].filter(seen).pop(); if (top) { out.push("(over the page:)"); walk(top); flush(); out.push("(under it:)"); }
walk(document.body); flush();
const room = Math.round(document.documentElement.scrollHeight - innerHeight), says = document.querySelector("input[type=password]") && [...document.querySelectorAll("input[type=password]")].some(seen);
return { title: document.title, url: location.href, at: room > 40 ? `${Math.round((scrollY / room) * 100)}% down` : "", login: !!says, lines: out };
