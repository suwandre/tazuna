// What the agent gets of a page (src-tauri/src/page/hand.js and read.js), in the engines it runs in: WebKit (Mac, Linux) and
// Chromium (Windows). PW: a folder with Playwright, PLAYWRIGHT_BROWSERS_PATH as usual, CHROMIUM: another one's program. `node review/page.mjs`
import { createRequire } from "node:module"; import { readFileSync } from "node:fs"; import { fileURLToPath } from "node:url";
const pw = createRequire(import.meta.url)(process.env.PW ? `${process.env.PW}/index.js` : "playwright"), at = (f) => readFileSync(fileURLToPath(new URL(`../src-tauri/src/page/${f}`, import.meta.url)), "utf8"), HAND = at("hand.js"), READ = at("read.js");
/** [what it shows, the page, the lines it gives, the system's look] */
const CASES = [
  ["cells apart, an empty one keeps its place", "<table><tr><th>No</th><th>Who</th><th>Sum</th></tr><tr><td>1</td><td></td><td>€5</td></tr></table>", ["No | Who | Sum", "1 | | €5"]],
  ["lines and words apart", "<p>one<br>two</p><p><b>a</b> <b>b</b></p><p><span style='display:inline-block'>3</span><span>new</span></p>", ["one", "two", "a b", "3 new"]],
  ["a closed list is not there, an open one is", "<div role=combobox aria-expanded=false aria-labelledby=l tabindex=0>Small</div><span id=l>Size</span><div hidden><div role=option>Large</div></div><div><div role=option aria-selected=true>Medium</div></div>", ['[1 choice "Size" = "Small"]', "Size", '[2 option "Medium" (here)]']],
  ["what nobody sees is not told", "<p style='display:none'>x1 <b>x2</b></p><div style='opacity:0'><p>x3</p></div><p style='visibility:hidden'>x4 <b style='visibility:visible'>seen</b></p><p style='font-size:1px'>x5</p><p style='color:#fff;background:#fff'>x6</p><div style='width:1px;height:1px;overflow:hidden'>x7</div><div style='height:0'><p>seen too</p></div><details><summary>More</summary><p>x8</p></details>", ["seen", "seen too", '[1 button "More"]']],
  ["a field's name once", "<label for=a>Full name</label><input id=a value=Mara><label><input type=checkbox checked> As a gift</label><label for=b>Notes <a href=/x>help</a></label><textarea id=b></textarea>", ['[1 text field "Full name" = "Mara"] [2 checkbox "As a gift" = "on"] [3 link "help"] [4 text field "Notes help"]']],
  ["a tick drawn by its label", "<style>.t input{position:absolute;opacity:0;width:0;height:0}</style><p class=t><input type=checkbox id=c><label for=c>Remember me</label></p>", ['[1 checkbox "Remember me" = "off"]']],
  ["a password is not read", "<input type=password aria-label=Password value=secret>", ['[1 password "Password" = "filled in"]']],
  ["roles and states", "<div role=radio aria-checked=true aria-label=Blue tabindex=0 style='width:20px;height:20px'></div><div role=switch aria-checked=false>Offers</div><button aria-pressed=true>Bold</button><button aria-expanded=true>Menu</button><button disabled>Off</button><div role=slider aria-label=Loud aria-valuenow=40 style='width:90px;height:9px'></div>", ['[1 radio "Blue" = "on"]', '[2 switch "Offers" = "off"]', '[3 button "Bold" (on)] [4 button "Menu" (open)] [5 button "Off" (off)]', '[6 slider "Loud" = "40"]']],
  ["a tile pressed without a role", "<div style='cursor:pointer'><h3>Pro</h3><p>€9</p></div><div style='cursor:pointer'>Row <button>Edit</button></div>", ['[1 button "Pro €9"]', 'Row [2 button "Edit"]']],
  ["in a frame and in a shadow", "<iframe srcdoc='<button>Inside</button>'></iframe><my-x></my-x><script>document.querySelector('my-x').attachShadow({mode:'open'}).innerHTML='<p>Deep</p><button>Down</button>'</script>", ['[1 button "Inside"]', "Deep", '[2 button "Down"]']],
  ["a dialog first", "<p>Under</p><div role=dialog style='position:fixed;top:0'><p>Sure?</p></div>", ["(over the page:)", "Sure?", "(under it:)", "Under", "Sure?"]],
  ["pictures by their words", "<img alt='A moth' width=9 height=9><canvas width=99 height=99></canvas>", ["(picture: A moth)", "[1 drawing]"]],
  ["what cannot be read has a number", "<iframe src='https://pay.example/x' style='width:300px;height:90px'></iframe><iframe src='https://count.example/x' style='width:1px;height:1px'></iframe><canvas width=300 height=200 aria-label=Map></canvas><canvas width=9 height=9></canvas>", ['[1 frame "pay.example"]', '[2 drawing "Map"]']],
  ["a page that follows the dark system, without a colour of its own", "<style>:root{color-scheme:light dark}</style><h1>Not found</h1><p>Code 404</p>", ["# Not found", "Code 404"], "dark"],
  ["the same, and the trap in its dark", "<style>:root{color-scheme:light dark}</style><p>Seen</p><p style='color:Canvas'>x9</p>", ["Seen"], "dark"],
  ["white words on see-through cards", "<div style='background:#111;color:#fff'><div style='background:rgba(255,255,255,.06)'><p>Glass</p></div><div style='background:rgba(255,255,255,.98)'><p>x6</p></div></div>", ["Glass"]],
  ["colours of any notation", "<div style='background:oklch(0.15 0 0);color:oklch(0.98 0 0)'><p>Night</p><p style='color:oklch(0.16 0 0)'>x7</p></div><p style='color:lab(99 0 0)'>x8</p>", ["Night"]],
  ["white words of a part in a dark page", "<div style='background:#000;color:#fff'><my-y></my-y></div><script>document.querySelector('my-y').attachShadow({mode:'open'}).innerHTML='<p>In the dark</p>'</script>", ["In the dark"]],
  ["a headline over a picture beside it", "<div style='position:relative;height:200px'><canvas width=300 height=40 style='position:absolute;inset:0;width:100%;height:100%'></canvas><h1 style='position:relative;color:#fff'>Hero</h1></div><p style='color:#fff'>x0</p>", ["[1 drawing]", "# Hero"]],
  ["words filled by their picture, and see-through ones", "<h2 style='background:linear-gradient(red,blue);-webkit-background-clip:text;background-clip:text;color:transparent'>Rainbow</h2><p style='color:transparent'>x10</p>", ["## Rainbow"]],
  ["a card that is a link, in full", "<a href=/x><h3>A headline</h3><p>Then a longer text that says what it is about, in full. Then a longer text that says what it is about, in full. Then a longer text that says what it is about, in full. Then a longer text that says what it is about, in full.</p></a>", ['[1 link "A headline Then a longer text that says what it is about, in full. Then a longer text that says what it is about, in full. Then a longer text that says what it is about, in full. Then a longer text that says what it is about, in full."]']],
  ["what stands on a link beside the name it was given", "<a href=/x aria-label='Open the order'><p>Moth lamp, two of them, €84</p></a><a href=/y aria-label='Read more about lamps'>Read more</a>", ['[1 link "Open the order"] Moth lamp, two of them, €84 [2 link "Read more about lamps"]']],
  ["one with others in it", "<div role=treeitem>src<div role=group><div role=treeitem>main.rs</div><div role=treeitem>web.rs</div></div></div>", ["[1 treeitem] src", '[2 treeitem "main.rs"]', '[3 treeitem "web.rs"]']],
  ["a tick with a link in its words", "<style>.t input{position:absolute;opacity:0;width:0;height:0}</style><label class=t><input type=checkbox> I accept the <a href=/t>terms</a></label>", ['[1 checkbox = "off"] I accept the [2 link "terms"]']],
  ["what fades in once it is scrolled to, not what is see-through in sight", "<p style='opacity:0'>x11</p><div style='height:3000px'>Top</div><section style='opacity:0;transform:translateY(20px)'><h2>Further down</h2><button>Buy</button></section><div style='opacity:0;position:absolute;top:3200px'>x12</div>", ["Top", "## Further down", '[1 button "Buy"]']],
];
/** [what it shows, the page, what is asked of it, the answer] */
const ASKS = [
  ["an open list's entry by its words", "<div role=option>Medium</div><div role=option>Large</div><div hidden><div role=option>Huge</div></div>", "return [T.entry('large').on > 0, T.entry('med').on > 0, T.entry('huge').none]", [true, true, ["Medium", "Large"]]],
  ["a page that is still loading", "<p>Loading…</p>", "return T.waiting()", true],
  ["one that is there", "<h1>Loading docks</h1><p>We load ships.</p>", "return T.waiting()", false],
  ["one that is only a picture", "<canvas width=99 height=99></canvas>", "return T.waiting()", false],
  ["a frame of a page with nothing in it", "<div></div>", "return T.waiting()", true],
  ["a busy part", "<div aria-busy=true style='height:20px'></div><p>Orders</p>", "return T.waiting()", true],
  ["a card by its words", "<main><div id=c style='background:#241a3d'><h2>Night one</h2></div><p>Plain</p></main>", "return [T.el(T.around('night one')).id, T.el(T.around('plain')).localName, T.around('nothing')]", ["c", "p", null]],
  ["scrolled in the box that scrolls", "<div id=b style='height:300px;overflow:auto'><p style='height:900px'>x</p><button>y</button></div>", "const r = T.scroll('bottom'); return [r.end, r.room, document.getElementById('b').scrollTop > 100]", [true, true, true]],
  ["what is at a point of a picture", "<p style='height:1500px'>x</p><button id=b style='width:100px;height:40px'><i>Go</i></button><canvas id=c width=300 height=200></canvas>", "const b = T.number(document.getElementById('b')), c = T.number(document.getElementById('c')), r = await T.at(c, false); T.looked(c, r.x - 12, r.y - 12, 2); scrollTo(0, 0); const u = await T.under(c, 64, 84), q = await T.under(0, 1, 1); T.looked(0, 0, 0, 1); const e = T.box(document.getElementById('b')), g = await T.under(0, e.x + 10, e.y + 10), at = await T.at(c, false, u.to), k = T.box(document.getElementById('c')); return [u.on === c, u.to.map(Math.round), q.none, g.on === b, g.to.map(Math.round), Math.round(at.px - k.x), Math.round(at.py - k.y), at.covered ?? '', T.find(c).blind, T.find(b).blind]", [true, [20, 30], true, true, [10, 10], 20, 30, "", "drawing", ""]],
  ["what has the keyboard, and the button Enter presses for it", "<form method=post action=/pay><input id=a aria-label=Amount><button type=button>Help</button><button>Transfer</button></form><textarea id=t></textarea>", "const f = (id) => { document.getElementById(id).focus(); return T.focus(); }, none = T.focus().none, a = f('a'), t = f('t'); return [none, a.name, a.on > 0, a.sends.name, a.sends.submits, a.sends.on > 0, t.tag, t.sends]", [true, "Amount", true, "Transfer", true, true, "textarea", null]],
  ["a form whose button is off sends nothing", "<form><input id=a><button disabled>Pay</button></form>", "document.getElementById('a').focus(); return T.focus().sends", null],
  ["the button of a form around it, by the form's name", "<form id=f></form><input id=a form=f><input type=image alt=Buy form=f>", "document.getElementById('a').focus(); return T.focus().sends.name", "Buy"],
  ["the keyboard in a frame and in a shadow", "<iframe srcdoc='<button id=b>Inside</button>'></iframe><my-x></my-x>", "const d = document.querySelector('iframe').contentDocument, x = document.querySelector('my-x').attachShadow({ mode: 'open' }); x.innerHTML = '<input type=password>'; d.getElementById('b').focus(); const one = T.focus().name; x.querySelector('input').focus(); return [one, T.own().type]", ["Inside", "password"]],
  ["a link that is a button, and one that leads somewhere", "<h2 id=delete>x</h2><a href='#'>1</a><a href=''>2</a><a href='javascript:void 0'>3</a><a href='#gone'>4</a><a href=/x data-method=delete>5</a><a href='#delete'>6</a><a href='#/settings'>7</a><a href=/x>8</a><a href='https://a.example/#'>9</a><button>10</button>", "return [...document.querySelectorAll('a,button')].filter((e) => T.find(T.number(e)).stays).map((e) => e.textContent).join(' ')", "1 2 3 4 5"],
  ["a layer over the page", "<button>1</button><div role=dialog><button>2</button></div><div style='position:fixed'><p><button>3</button></p></div><dialog open><button>4</button></dialog>", "return [...document.querySelectorAll('button')].filter((e) => T.find(T.number(e)).dialog).map((e) => e.textContent).join('')", "234"],
  ["what the page has loaded by itself", "<img src='https://pics.example/a.png'><link rel=icon href='https://pics.example/i.png'><a href='https://pics.example/b.zip'>b</a>", "return T.loaded(['https://pics.example/a.png', 'https://pics.example/i.png', 'https://pics.example/b.zip', 'https://pics.example/a.png?leak=1'])", [true, true, false, false]],
  ["nothing to scroll", "<p>short</p>", "const r = T.scroll('down'); return [r.end, r.room]", [true, false]],
];
let bad = 0;
for (const name of ["webkit", "chromium"]) {
  const b = await pw[name].launch(name === "chromium" && process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}), p = await b.newPage(); await p.route(/\.example\//, (r) => r.fulfill({ contentType: "text/html", body: "<p>Theirs</p>" }));
  for (const [what, html, lines, look] of CASES) {
    await p.emulateMedia({ colorScheme: look ?? "light" });
    await p.evaluate("delete globalThis.__tz"); await p.setContent(`<!doctype html><title>t</title><body>${html}`); await p.waitForTimeout(60);
    const got = (await p.evaluate(`(async () => { ${HAND}\n ${READ}\n })()`)).lines, ok = JSON.stringify(got) === JSON.stringify(lines);
    if (!ok) { bad++; console.log(`BAD ${name}: ${what}\n   got  ${JSON.stringify(got)}\n   want ${JSON.stringify(lines)}`); }
  }
  for (const [what, html, ask, want] of ASKS) {
    await p.evaluate("delete globalThis.__tz"); await p.setContent(`<!doctype html><title>t</title><body>${html}`); await p.waitForTimeout(60);
    const got = await p.evaluate(`(async () => { ${HAND}\n ${ask}\n })()`);
    if (JSON.stringify(got) !== JSON.stringify(want)) { bad++; console.log(`BAD ${name}: ${what}\n   got  ${JSON.stringify(got)}\n   want ${JSON.stringify(want)}`); }
  }
  await b.close();
}
console.log(bad ? `${bad} wrong` : `page: ${CASES.length + ASKS.length} cases right in both engines`); process.exit(bad ? 1 : 0);
