// What the agent gets of a page (src-tauri/src/page/hand.js and read.js), in the engines it runs in: WebKit (Mac, Linux) and
// Chromium (Windows). PW: a folder with Playwright, PLAYWRIGHT_BROWSERS_PATH as usual. `node review/page.mjs`
import { createRequire } from "node:module"; import { readFileSync } from "node:fs"; import { fileURLToPath } from "node:url";
const pw = createRequire(import.meta.url)(process.env.PW ? `${process.env.PW}/index.js` : "playwright"), at = (f) => readFileSync(fileURLToPath(new URL(`../src-tauri/src/page/${f}`, import.meta.url)), "utf8"), HAND = at("hand.js"), READ = at("read.js");
/** [what it shows, the page, the lines it gives] */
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
  ["pictures by their words", "<img alt='A moth' width=9 height=9><canvas width=99 height=99></canvas>", ["(picture: A moth)", "(drawn by script: take a picture to see it)"]],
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
  ["nothing to scroll", "<p>short</p>", "const r = T.scroll('down'); return [r.end, r.room]", [true, false]],
];
let bad = 0;
for (const name of ["webkit", "chromium"]) {
  const b = await pw[name].launch(), p = await b.newPage();
  for (const [what, html, lines] of CASES) {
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
