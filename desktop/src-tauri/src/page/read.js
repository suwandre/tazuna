// What the agent gets of a page: its text in order, and each thing that can be used with a number. A number stays its element's
// for as long as the page is open, so that what did not change reads the same (the core sends only what did). Beside hand.js (`T`), in a world of
// its own (`tazuna`): the page can neither see nor change it. Text nobody would see (hidden, tiny, in its background's colour) is
// left out: a page could speak to the agent there past the user.
const out = []; let line = "";
for (const [k, r] of T.els) if (!r.deref()?.isConnected) T.els.delete(k);
const number = (e) => { let k = T.ids.get(e); if (!k) { k = ++T.n; T.ids.set(e, k); } if (!T.els.has(k)) T.els.set(k, new WeakRef(e)); return k; };
const flush = () => { const t = line.replace(/\s+/g, " ").trim(); if (t) out.push(t); line = ""; };
const seen = (e) => { if (!e.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false; const r = e.getBoundingClientRect(); return r.width > 1 && r.height > 1; };
const rgb = (c) => (c.match(/[\d.]+/g) ?? []).map(Number), legible = new WeakMap();
const plain = (e) => { if (legible.has(e)) return legible.get(e); const c = getComputedStyle(e); let ok = parseFloat(c.fontSize) >= 5; if (ok) { let b = e; while (b && (rgb(getComputedStyle(b).backgroundColor)[3] ?? 1) === 0 && getComputedStyle(b).backgroundImage === "none") b = b.parentElement; if (!b || getComputedStyle(b).backgroundImage === "none") { const x = rgb(c.color), y = b ? rgb(getComputedStyle(b).backgroundColor) : [255, 255, 255]; ok = c.webkitBackgroundClip === "text" || Math.abs(x[0] - y[0]) + Math.abs(x[1] - y[1]) + Math.abs(x[2] - y[2]) > 24; } } legible.set(e, ok); return ok; };
const USE = "a[href],button,input:not([type=hidden]),textarea,select,summary,[role=button],[role=link],[role=tab],[role=menuitem],[role=checkbox],[role=option],[role=switch],[contenteditable=''],[contenteditable=true]", BLOCK = /^(block|flex|grid|list-item|table|table-row|flow-root)$/;
const kind = (n) => { const t = n.tagName; return n.isContentEditable ? "text field" : t === "A" ? "link" : t === "SELECT" ? "choice" : t === "TEXTAREA" ? "text field" : t === "INPUT" ? (/^(checkbox|radio|file|range|color)$/.test(n.type) ? n.type : /^(submit|button|reset|image)$/.test(n.type) ? "button" : n.type === "password" ? "password" : "text field") : n.getAttribute("role") ?? "button"; };
// (a password is never read, not even that there is one of so many letters)
const value = (n) => (n.type === "password" ? (n.value ? "filled in" : "") : n.isContentEditable ? n.innerText.trim() : n.tagName === "SELECT" ? n.selectedOptions[0]?.text : /^(checkbox|radio)$/.test(n.type) ? (n.checked ? "on" : "off") : n.getAttribute("aria-checked") ?? (n.value || ""));
const walk = (n) => {
  if (n.nodeType === 3) { if (n.data.trim() && plain(n.parentElement ?? n.getRootNode().host)) line += n.data; return; }
  if (n.nodeType !== 1 || n === T.host || /^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|SVG|svg)$/.test(n.tagName) || (!seen(n) && !n.shadowRoot && getComputedStyle(n).display !== "contents" && getComputedStyle(n).overflow !== "visible")) return;
  const block = BLOCK.test(getComputedStyle(n).display); if (block) flush();
  if (n.matches(USE) && seen(n)) { const k = kind(n), v = value(n), called = T.name(n); line += ` [${number(n)} ${k}${called && ` "${called}"`}${v && !/^(button|link|tab|menuitem)$/.test(k) && v !== called ? ` = ${JSON.stringify(v.slice(0, 400))}` : ""}${n.disabled || n.getAttribute("aria-disabled") === "true" ? " (off)" : ""}${n.getAttribute("aria-selected") === "true" || n.getAttribute("aria-current") ? " (here)" : ""}] `; if (block) flush(); return; }
  if (n.tagName === "IFRAME") { flush(); let d = null; try { d = n.contentDocument; } catch {} if (d?.body) walk(d.body); else { let h = ""; try { h = new URL(n.src || "about:blank", location).host; } catch {} if (h && n.getBoundingClientRect().height > 20) out.push(`[a frame of ${h}: not readable, take a picture to see it]`); } return; }
  if (n.tagName === "IMG") { if (n.alt) line += ` (picture: ${n.alt.slice(0, 120)}) `; return; } if (n.tagName === "CANVAS" && n.getBoundingClientRect().height > 60) { out.push("(drawn by script: take a picture to see it)"); return; }
  if (/^H[1-6]$/.test(n.tagName)) line += "#".repeat(+n.tagName[1]) + " "; for (const c of n.localName === "slot" && n.assignedNodes().length ? n.assignedNodes() : (n.shadowRoot ?? n).childNodes) walk(c); if (block) flush();
};
// a dialog over the page is what can be used now: first, and said so
const over = [...document.querySelectorAll("dialog[open], [role=dialog], [role=alertdialog], [aria-modal=true]")].filter(seen).pop(); if (over) { out.push("(over the page:)"); walk(over); flush(); out.push("(under it:)"); }
walk(document.body); flush();
const room = Math.round(document.documentElement.scrollHeight - innerHeight), says = document.querySelector("input[type=password]") && [...document.querySelectorAll("input[type=password]")].some(seen);
return { title: document.title, url: location.href, at: room > 40 ? `${Math.round((scrollY / room) * 100)}% down` : "", login: !!says, lines: out };
