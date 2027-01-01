// What tazuna does on a page, beside reading it (read.js) and its design (design.js): it finds a thing by its number, shows its
// pointer there, marks a place it asks about, lets the user pick something, and tells what the user does. The presses and the
// typing themselves are the system's own events (web.rs). In a world of its own (`tazuna`), put in again after each page load;
// drawn without a stylesheet of the page's, so that no site's rules (its CSP) can refuse it.
const T = globalThis.__tz ??= (() => {
  const T = { ids: new WeakMap(), els: new Map(), n: 0, mine: 0, tell: null }, wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const AT = "a[href],button,input,textarea,select,summary,label,[role=button],[role=link],[role=tab],[role=menuitem],[role=checkbox],[role=radio],[role=switch],[role=combobox],[role=option],[contenteditable='']", calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const words = (s, n = 120) => { const t = (s ?? "").replace(/\s+/g, " ").trim(); return t.length > n ? `${t.slice(0, n - 1)}…` : t; };
  // The labels of a field or a button. (Not `e.labels`: on a Mac its live list can outlast the page, and WebKit then ends the next
  // page's process as it clears the old one away: nothing answers there until yet another page is opened.)
  const labels = (e) => /^(button|input|meter|output|progress|select|textarea)$/.test(e.localName) ? [...new Set([e.closest("label"), ...(e.id ? e.getRootNode().querySelectorAll(`label[for="${CSS.escape(e.id)}"]`) : [])])].filter((l) => l?.control === e) : [];
  T.name = (e, n) => words(e.getAttribute("aria-label") || (e.getAttribute("aria-labelledby") ?? "").split(/\s+/).map((i) => i && e.getRootNode().getElementById?.(i)?.innerText).filter(Boolean).join(" ") || labels(e)[0]?.innerText || e.placeholder || e.innerText || e.title || e.alt || (e.localName === "input" && /^(submit|button|reset)$/.test(e.type) && e.value) || e.querySelector?.("img[alt]")?.alt || e.querySelector?.("svg title")?.textContent, n);
  T.el = (k) => { const e = T.els.get(+k)?.deref(); return e?.isConnected ? e : null; };
  /** Where it lies in the window, whatever frame of the same site it is in. */
  T.box = (e) => { let r = (e.getClientRects()[0] ?? e.getBoundingClientRect()), x = r.x, y = r.y; for (let f = e.ownerDocument.defaultView?.frameElement; f; f = f.ownerDocument.defaultView?.frameElement) { const q = f.getBoundingClientRect(); x += q.x + f.clientLeft; y += q.y + f.clientTop; } return { x, y, w: r.width, h: r.height }; };
  T.said = (e) => `${e.localName}${e.id ? `#${e.id}` : ""}${[...e.classList].slice(0, 3).map((c) => `.${c}`).join("")}`;
  /** What can only be seen, not read: "frame" (another site's), "drawing" (by script); "" for all else. And what it is called. */
  T.blind = (e) => { if (e.localName === "canvas") return "drawing"; if (e.localName !== "iframe") return ""; try { if (e.contentDocument) return ""; } catch {} return "frame"; };
  T.title = (e) => { if (e.localName !== "iframe") return T.name(e, 60); try { return new URL(e.src || "about:blank", location).host; } catch { return ""; } };
  /** Whether it lies in a layer over the page: a dialog, by its role or by how it is laid. */
  const layer = (e) => { for (let p = e; p; p = p.parentElement ?? p.getRootNode().host) if (p.matches("dialog,[role=dialog],[role=alertdialog],[aria-modal=true],[popover]") || getComputedStyle(p).position === "fixed") return true; return false; };
  /** Whether a link leads to no other page: a button drawn as one ("#" and a script), or one that sends (data-method). */
  const stays = (e) => {
    if (!/^(a|area)$/.test(e.localName)) return false; if (e.matches("[data-method],[data-turbo-method],[hx-post],[hx-put],[hx-patch],[hx-delete]")) return true;
    const h = (e.getAttribute("href") ?? "").trim(); if (/^(#!?)?$|^javascript:/i.test(h)) return true; let to, id; try { to = new URL(e.href, e.ownerDocument.baseURI); id = decodeURIComponent(to.hash.slice(1)); } catch { return false; }
    // (a place on this page, or a view of an app that keeps its address behind the #, is somewhere to go)
    return to.href.split("#")[0] === e.ownerDocument.location.href.split("#")[0] && !!to.hash && !/^!?\//.test(id) && !e.ownerDocument.getElementById(id) && !e.ownerDocument.getElementsByName(id).length;
  };
  /** What has the keyboard, in frames of the same site and in shadow roots too. */
  T.own = () => { let e = document.activeElement; for (let i; e; e = i) { i = e.shadowRoot?.activeElement ?? (e.localName === "iframe" && !T.blind(e) ? e.contentDocument.activeElement : null); if (!i) break; } return e && e !== e.ownerDocument.body && e !== e.ownerDocument.documentElement ? e : null; };
  /** The same of it as `find` says, with its number, and the button Enter presses for it (`sends`). */
  T.focus = () => {
    const e = T.own(); if (!e) return { none: true }; const f = e.form, b = f && [...e.getRootNode().querySelectorAll("button,input")].find((x) => x.form === f && /^(submit|image)$/.test(x.type));
    return { ...T.what(e), on: T.number(e), sends: b && !b.disabled ? { ...T.what(b), on: T.number(b) } : null };
  };
  /** Which of these addresses the page has loaded by itself. */
  T.loaded = (all) => {
    const has = new Set(performance.getEntriesByType("resource").map((r) => r.name)), add = (u) => { try { has.add(new URL(u, document.baseURI).href); } catch {} };
    for (const e of document.querySelectorAll("[src],[poster],link[href]")) { if (e.src) add(e.src); if (e.currentSrc) add(e.currentSrc); if (e.poster) add(e.poster); if (e.localName === "link") add(e.href); }
    return all.map((u) => has.has(u));
  };
  /** What a number names, before anything is done to it: its words, what it is, where it leads, what stands around it. */
  T.find = (k) => { const e = T.el(k); return e ? T.what(e) : { gone: true }; };
  T.what = (e) => {
    const over = e.closest("dialog,[role=dialog],[role=alertdialog],[aria-modal=true],form"), t = e.localName, type = t === "input" ? e.type : "";
    return { dialog: layer(e), stays: stays(e), name: T.blind(e) ? T.title(e) : T.name(e), blind: T.blind(e), tag: t, type, role: e.getAttribute("role") ?? "", edits: e.isContentEditable, href: e.href?.baseVal ?? e.href ?? "", method: e.form?.method ?? "", submits: !!e.form && (type === "submit" || type === "image" || (t === "button" && e.type === "submit")), around: over ? words(over.innerText, 400) : "", off: !!e.disabled || e.getAttribute("aria-disabled") === "true" };
  };
  /** What a press at a point of the window reaches, in frames of the same site and in shadow roots too. */
  const hits = (x, y) => { let h = document.elementFromPoint(x, y); for (let f; h?.localName === "iframe" && !T.blind(h) && (f = h.contentDocument); ) { const q = h.getBoundingClientRect(); x -= q.x; y -= q.y; h = f.elementFromPoint(x, y); } while (h?.shadowRoot) { const i = h.shadowRoot.elementFromPoint(x, y); if (!i || i === h) break; h = i; } return h; };
  /** A picture was taken of thing `k` (0: of the page) from this point of the window on, so many of its pixels for one here. */
  const looks = new Map(); T.looked = (k, x, y, s) => { const r = k && T.el(k) ? T.box(T.el(k)) : { x: -scrollX, y: -scrollY }; looks.set(k, { x: x - r.x, y: y - r.y, s }); return true; };
  /** What is at a point of that picture: its number, and the point from its own corner on. */
  T.under = async (k, px, py) => {
    const l = looks.get(k); if (!l) return { none: true }; if (k && !T.el(k)) return { gone: true };
    if (k) await T.at(k, false); const at = () => { const r = k ? T.box(T.el(k)) : { x: -scrollX, y: -scrollY }; return [r.x + l.x + px / l.s, r.y + l.y + py / l.s]; }; let [x, y] = at();
    if (y < 0 || y >= innerHeight) { scrollBy({ top: y - innerHeight / 2, behavior: "instant" }); await wait(32); [x, y] = at(); }
    const h = hits(x, y), e = h && (h.closest(AT) ?? h); if (!e || e === T.host) return { out: true }; const r = T.box(e); return { on: T.number(e), to: [x - r.x, y - r.y] };
  };
  /** Brought into sight, and a point on it that a press would really reach (a bar over it, a label beside it); `to`: this one,
   * from its corner on. */
  T.at = async (k, slow, to) => {
    const e = T.el(k); if (!e) return { gone: true };
    let r = T.box(e); const H = innerHeight, W = innerWidth, out = () => r.y < 64 || r.y + Math.min(r.h, H - 140) > H - 64 || r.x < 0 || r.x + Math.min(r.w, W) > W + 1;
    if (out()) { e.scrollIntoView({ block: "center", inline: "nearest", behavior: slow && !calm ? "smooth" : "instant" }); for (let last = NaN, n = 0; n < 24; n++) { await wait(slow ? 40 : 16); r = T.box(e); if (r.y === last) break; last = r.y; } }
    if (!r.w || !r.h) return { ...r, name: T.name(e), covered: "it has no size on the page right now" };
    const its = labels(e), mine = (h) => { for (let p = h; p; p = p.parentNode ?? p.host) if (p === e || its.includes(p)) return true; return h ? e.contains(h) : false; };
    if (to) { for (let n = 0; n < 2 && (r.y + to[1] < 0 || r.y + to[1] > H); n++) { scrollBy({ top: r.y + to[1] - H / 2, behavior: "instant" }); await wait(32); r = T.box(e); } const x = r.x + to[0], y = r.y + to[1], h = hits(x, y); return { ...r, w: 0, h: 0, px: x, py: y, name: T.name(e), ...(mine(h) ? {} : { covered: h ? T.said(h) : "it is out of sight" }) }; }
    let over = null; for (const [a, b] of [[0.5, 0.5], [0.2, 0.5], [0.8, 0.5], [0.5, 0.2], [0.5, 0.8]]) { const x = r.x + r.w * a, y = r.y + r.h * b; if (x < 0 || y < 0 || x > W || y > H) continue; const h = hits(x, y); if (mine(h)) return { ...r, px: x, py: y, name: T.name(e) }; over ??= h; }
    return { ...r, px: r.x + r.w / 2, py: r.y + r.h / 2, name: T.name(e), covered: over ? `${T.said(over)}${T.name(over, 60) && ` “${T.name(over, 60)}”`}` : "" };
  };
  /** The page has come to rest: nothing changed for `quiet` ms, or `most` ms are over (a page that never rests). */
  T.settle = (quiet = 200, most = 2500) => new Promise((r) => { let t = 0; const from = performance.now(), end = () => { clearTimeout(t); clearTimeout(z); o.disconnect(); r({ ms: Math.round(performance.now() - from), loaded: document.readyState }); }, o = new MutationObserver((l) => { if (l.every((m) => m.target === T.host)) return; clearTimeout(t); t = setTimeout(end, quiet); }), z = setTimeout(end, most); t = setTimeout(end, quiet); o.observe(document, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ["hidden", "open", "disabled", "aria-hidden", "aria-busy", "aria-expanded", "src"] }); });
  T.ready = (e) => { e.focus({ preventScroll: true }); if (e.select && !/^(checkbox|radio|file|range|color)$/.test(e.type)) { try { e.select(); } catch {} } else if (e.isContentEditable) { const s = e.ownerDocument.getSelection(); s.selectAllChildren(e); } return true; };
  T.value = (e) => (e.type === "password" ? "" : e.isContentEditable ? e.innerText : e.value ?? "");
  /** A choice's option by its words or its value; the list the system would open for it is never opened. */
  T.choose = (k, text) => { const e = T.el(k); if (e?.localName !== "select") return { gone: true }; const t = text.trim().toLowerCase(), all = [...e.options], o = all.find((x) => x.text.trim().toLowerCase() === t) ?? all.find((x) => x.value.toLowerCase() === t) ?? all.find((x) => x.text.toLowerCase().includes(t)); if (!o) return { none: all.slice(0, 40).map((x) => x.text.trim()) }; const set = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set; set.call(e, o.value); o.selected = true; for (const n of ["input", "change"]) e.dispatchEvent(new Event(n, { bubbles: true })); return { chose: o.text.trim() }; };
  /** The page, or the box thing `k` scrolls in; where the page itself does not scroll, the largest box in it that does. */
  T.scroll = (to, k) => {
    const h = document.scrollingElement, can = (e) => e.scrollHeight - e.clientHeight > 40 && /auto|scroll/.test(getComputedStyle(e).overflowY); let box = null;
    for (let p = k && T.el(k); p && p !== document.body && p !== h; p = p.parentElement ?? p.getRootNode().host) if (can(p)) { box = p; break; }
    box ??= h.scrollHeight - innerHeight < 4 ? [...document.querySelectorAll("*")].filter((e) => e.clientHeight > innerHeight / 3 && can(e)).pop() ?? h : h;
    const y = (box === h ? innerHeight : box.clientHeight) * 0.85, by = { down: y, up: -y }[to];
    if (by) box.scrollBy({ top: by, behavior: "instant" }); else box.scrollTo({ top: to === "top" ? 0 : box.scrollHeight, behavior: "instant" });
    return { end: box.scrollTop + (box === h ? innerHeight : box.clientHeight) >= box.scrollHeight - 3, high: box.scrollHeight, room: box.scrollHeight - box.clientHeight > 4 };
  };
  /** The part of the page some words are in: the nearest box around them with a look of its own (a card, a bar). */
  T.around = (t) => { const w = t.toLowerCase(), i = document.createTreeWalker(document.body, 4); for (let n; (n = i.nextNode()); ) { const p = n.parentElement; if (!n.data.toLowerCase().includes(w) || !p?.checkVisibility()) continue; let e = p; for (; e.parentElement && e.parentElement !== document.body; e = e.parentElement) { const c = getComputedStyle(e); if (!/^(rgba\(0, 0, 0, 0\)|transparent)$/.test(c.backgroundColor) || c.backgroundImage !== "none" || c.boxShadow !== "none" || parseFloat(c.borderTopWidth) + parseFloat(c.borderLeftWidth) > 0) return T.number(e); } return T.number(p); } return null; };
  T.number = (e) => { let k = T.ids.get(e); if (!k) { k = ++T.n; T.ids.set(e, k); } T.els.set(k, new WeakRef(e)); return k; };
  /** An open list's entry by its words (a drop-down made of boxes); none: what it has instead. */
  T.entry = (t) => { const w = t.trim().toLowerCase(), all = [...document.querySelectorAll("[role=option],[role=menuitemradio],[role=treeitem]")].filter((e) => e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && e.getBoundingClientRect().height > 1), said = (e) => T.name(e, 200).toLowerCase(), e = all.find((e) => said(e) === w) ?? all.find((e) => said(e).startsWith(w)) ?? all.find((e) => said(e).includes(w)); return e ? { on: T.number(e) } : { none: all.slice(0, 40).map((e) => T.name(e, 60)) }; };
  /** Whether what is in sight says it is still loading. */
  T.waiting = () => { const near = (e) => { const r = e.getBoundingClientRect(); return e.checkVisibility() && r.height > 0 && r.top < innerHeight && r.bottom > 0; }; return [...document.querySelectorAll("[aria-busy=true],[role=progressbar]:not([aria-valuenow])")].some(near) || (document.body.innerText.trim().length < 3 && !document.querySelector("canvas,img,video,svg,input,button,iframe")) || (document.body.innerText.length < 300 && /(^|\n)\s*(loading|please wait|lädt|laden|wird geladen|chargement|cargando|caricamento|carregando)([^\n]{0,24}(…|\.\.\.))?[ \t]*(\n|$)/i.test(document.body.innerText)); };
  /** The next change of the page, or `most` ms. */
  T.change = (most) => new Promise((r) => { const end = () => { clearTimeout(z); o.disconnect(); r(true); }, o = new MutationObserver((l) => { if (!l.every((m) => m.target === T.host)) end(); }), z = setTimeout(end, most); o.observe(document, { subtree: true, childList: true, characterData: true }); });
  T.words = (t) => { const w = t.toLowerCase(), i = document.createTreeWalker(document.body, 4); for (let n; (n = i.nextNode()); ) if (n.data.toLowerCase().includes(w) && n.parentElement?.checkVisibility()) { n.parentElement.scrollIntoView({ block: "center", behavior: "instant" }); return true; } return false; };

  // ── its pointer, and the mark on a place it asks about ──
  const css = (e, s) => { for (const k in s) e.style.setProperty(k, s[k], "important"); return e; }, div = (s) => css(document.createElement("div"), { position: "absolute", left: "0", top: "0", display: "block", "box-sizing": "border-box", ...s });
  const LIVE = "47,127,180", WARN = "201,138,27", rgb = (c, a = 1) => `rgba(${c},${a})`;
  T.hand = () => {
    if (T.host?.isConnected) return T.host; T.host = div({ position: "fixed", inset: "0", width: "auto", height: "auto", "z-index": "2147483647", "pointer-events": "none", margin: "0", padding: "0", border: "0", background: "none", transform: "none", opacity: "1", visibility: "visible", filter: "none" }); T.host.setAttribute("aria-hidden", "true");
    const s = T.host.attachShadow({ mode: "closed" }), N = "http://www.w3.org/2000/svg", g = document.createElementNS(N, "svg"), p = document.createElementNS(N, "path");
    T.ring = div({ "border-radius": "9px", opacity: "0", transition: "opacity .16s" }); T.tip = div({ width: "24px", height: "26px", filter: "drop-shadow(0 2px 4px rgba(0,0,0,.33))", opacity: "0" }); T.wave = div({ left: "-13px", top: "-13px", width: "30px", height: "30px", "border-radius": "50%", background: rgb(LIVE), opacity: "0" });
    for (const [k, v] of [["width", 24], ["height", 26], ["viewBox", "0 0 24 26"]]) g.setAttribute(k, v); css(g, { position: "relative", display: "block" }); for (const [k, v] of [["d", "M3 2.2 20.2 11.4 12.6 13.7 8.9 21z"], ["fill", rgb(LIVE)], ["stroke", "#fff"], ["stroke-width", 2], ["stroke-linejoin", "round"]]) p.setAttribute(k, v);
    g.append(p); T.tip.append(T.wave, g); s.append(T.ring, T.tip); document.documentElement.append(T.host); T.x ??= innerWidth / 2; T.y ??= innerHeight * 0.4; css(T.tip, { transform: `translate(${T.x}px,${T.y}px)` }); return T.host;
  };
  T.round = (r, c) => css(T.ring, { transform: `translate(${r.x - 5}px,${r.y - 5}px)`, width: `${r.w + 10}px`, height: `${r.h + 10}px`, border: `2px solid ${rgb(c)}`, background: rgb(c, 0.11), "box-shadow": c === WARN ? `0 0 0 4px ${rgb(WARN, 0.22)}` : "none", opacity: "1" });
  /** The pointer glides to a point, its target ringed; ends when it is there. `quick`: more follows in the same go. */
  T.go = async (r, quick) => { T.hand(); css(T.tip, { opacity: "1" }); const ms = calm ? 0 : Math.min(quick ? 170 : 280, 90 + Math.hypot(r.px - T.x, r.py - T.y) * 0.35), a = T.tip.animate([{ transform: `translate(${T.x}px,${T.y}px)` }, { transform: `translate(${r.px}px,${r.py}px)` }], { duration: ms, easing: "cubic-bezier(.3,.1,.1,1)" }); T.x = r.px; T.y = r.py; css(T.tip, { transform: `translate(${T.x}px,${T.y}px)` }); if (r.w) T.round(r, LIVE); await wait(ms + 20); a.cancel(); };
  /** Armed on `e` before it is pressed: `T.landed` is there once the page has the press, and says whether it leads to another
   * page or a file. (A press goes its own way to the page. What came of it was waited for from when it was sent, and on a slow
   * computer that was over before it came.) */
  T.arm = (e) => { const w = e?.ownerDocument.defaultView; T.landed = !w || /^(iframe|frame|object|embed)$/.test(e.localName) ? Promise.resolve(false) : new Promise((r) => {
    let z = 0; const end = (v) => { clearTimeout(z); w.removeEventListener("pointerdown", down, true); w.removeEventListener("click", on, true); r(v); }, down = () => { clearTimeout(z); z = setTimeout(end, 150, false); };
    const on = (x) => { const a = x.composedPath().find((n) => n.localName === "a" && n.href), to = a && /^(https?|blob|data):/.test(a.href) && !/^_(blank|new)$/.test(a.target) && a.href.split("#")[0] !== a.ownerDocument.location.href.split("#")[0]; setTimeout(() => end(!!to && !x.defaultPrevented)); };
    z = setTimeout(end, 800, false); w.addEventListener("pointerdown", down, true); w.addEventListener("click", on, true); }); };
  T.press = () => { T.wave?.animate([{ transform: "scale(.25)", opacity: 0.5 }, { transform: "scale(1.25)", opacity: 0 }], { duration: 420, easing: "ease-out" }); if (T.ring) setTimeout(() => { if (!T.on) css(T.ring, { opacity: "0" }); }, 160); };
  const spot = (r) => (T.to ? { x: r.x + T.to[0] - 14, y: r.y + T.to[1] - 14, w: 28, h: 28 } : r);
  const again = () => { const e = T.on?.deref(); if (e?.isConnected) { const r = spot(T.box(e)); T.round(r, WARN); css(T.tip, { transform: `translate(${(T.x = r.x + r.w / 2)}px,${(T.y = r.y + r.h / 2)}px)` }); } };
  /** The place a question is about: marked in amber, wherever the page is scrolled or however wide it is, until `mark(null)`; `to`: one point of it. */
  T.mark = async (k, to) => { removeEventListener("scroll", again, true); removeEventListener("resize", again); T.on = T.to = null; if (k == null) { if (T.ring) css(T.ring, { opacity: "0" }); return true; } T.to = to ?? null; const r = await T.at(k, true, to); if (r.gone) return false; T.hand(); css(T.tip, { opacity: "1" }); T.on = new WeakRef(T.el(k)); again(); addEventListener("scroll", again, { capture: true, passive: true }); addEventListener("resize", again); return { ...r, ...spot(T.box(T.el(k))) }; };
  T.show = (on) => { if (T.host) css(T.host, { visibility: on ? "visible" : "hidden" }); return true; };
  /** What moves is held where it is right now while a picture is taken, and goes on after it: WebKit draws a running animation
   * at its beginning in a picture, so that what fades in was not there at all. */
  let held = []; T.hold = (on) => { if (!on) { for (const a of held) try { a.play(); } catch {} held = []; return true; } for (const a of document.getAnimations()) if (a.playState === "running" && a.effect?.target?.getRootNode() !== T.tip?.getRootNode()) try { const t = a.currentTime; a.pause(); a.currentTime = t; held.push(a); } catch {} return held.length; };
  T.leave = () => { void T.mark(null); T.host?.remove(); T.host = T.ring = T.tip = T.wave = null; T.x = T.y = undefined; return true; };

  // ── the user picks something for a message ──
  T.pick = (on) => {
    T.unpick?.(); T.unpick = null; if (!on) return true;
    const o = div({ position: "fixed", "z-index": "2147483647", "pointer-events": "none", border: `2px solid ${rgb(LIVE)}`, background: rgb(LIVE, 0.12), "border-radius": "6px", display: "none" }), l = div({ left: "-2px", padding: "2px 7px", "border-radius": "5px", background: rgb(LIVE), color: "#fff", font: "11.5px/1.5 ui-monospace,Menlo,Consolas,monospace", "white-space": "nowrap" }), was = document.documentElement.style.cursor; o.setAttribute("aria-hidden", "true"); o.attachShadow({ mode: "closed" }).append(l); document.documentElement.append(o); document.documentElement.style.setProperty("cursor", "crosshair", "important");
    const at = (x) => { const e = x.composedPath()[0]; return e instanceof Element ? e.closest(AT) ?? e : null; }, skip = (e) => !e || e === document.documentElement || e === document.body;
    const move = (x) => { const e = at(x); if (skip(e)) return css(o, { display: "none" }); const r = T.box(e); css(o, { display: "block", left: `${r.x - 2}px`, top: `${r.y - 2}px`, width: `${r.w + 4}px`, height: `${r.h + 4}px` }); l.textContent = `${T.said(e)}  ${Math.round(r.w)} × ${Math.round(r.h)}`; css(l, { top: r.y + r.h + 34 > innerHeight ? "-28px" : "calc(100% + 6px)" }); };
    const stop = (x) => { x.preventDefault(); x.stopImmediatePropagation(); }, take = (x) => { stop(x); const e = at(x); if (skip(e)) return; const r = T.box(e), head = e.querySelector?.("h1,h2,h3,strong,b"); T.pick(false); T.say({ pick: { name: words(head?.textContent || T.name(e), 34) || e.localName, tag: T.said(e), size: [Math.round(r.w), Math.round(r.h)], url: location.href } }); }, key = (x) => { if (x.key === "Escape") { stop(x); T.pick(false); T.say({ pick: null }); } };
    const all = [["pointermove", move], ["click", take], ["pointerdown", stop], ["pointerup", stop], ["mousedown", stop], ["mouseup", stop], ["keydown", key]]; for (const [n, f] of all) addEventListener(n, f, true);
    T.unpick = () => { for (const [n, f] of all) removeEventListener(n, f, true); o.remove(); document.documentElement.style.cursor = was; }; return true;
  };

  // ── what the user does here: the shell waits for the next of it (`watch`), nothing asks in turns ──
  const queue = []; T.say = (m) => { if (T.tell) { const f = T.tell; T.tell = null; f(m); } else if (queue.length < 20) queue.push(m); };
  T.watch = () => { T.tell?.(null); return queue.length ? Promise.resolve(queue.shift()) : new Promise((r) => { T.tell = r; }); };
  let last = location.href; const moved = () => { if (location.href !== last) { last = location.href; T.say({ at: last }); } };
  const hands = (x) => { if (!x.isTrusted) return; setTimeout(moved, 350); if (!T.mine && !T.unpick) T.say({ touch: x.type }); };
  addEventListener("pointerdown", hands, { capture: true, passive: true }); addEventListener("keydown", hands, { capture: true, passive: true });
  for (const n of ["popstate", "hashchange"]) addEventListener(n, () => setTimeout(moved, 0)); globalThis.navigation?.addEventListener("currententrychange", moved);
  return T;
})();
