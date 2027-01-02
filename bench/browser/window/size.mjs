// How large the page is on the screen itself (Windows, Linux: a picture of the screen), after the window was resized many times
// over while something lay over the page. On Windows it stayed twice as large, which no question to the page tells.
import { readFileSync } from "node:fs";
import { act, win, js, raw, later, ok, end, shot, until } from "./app.mjs";
const box = (o = {}) => ({ box: { x: 700, y: 120, w: 480, h: 500, r: 9, zoom: 1, covered: false, ...o } });
await js(`localStorage.setItem("tazuna.setup", "1"); return 1`); await win("place", box()); await win("go", { url: "http://localhost:4871/" }); await later(500);
await raw(`document.body.insertAdjacentHTML("beforeend", "<i style='position:fixed;left:0;top:40px;width:50%;height:80px;background:#f00;z-index:9999'></i>"); return 1`); await later(300);
/** The longest red line on the screen, in points, and what it should be. */
const red = async (name) => {
  const png = readFileSync(await shot(name)).toString("base64");
  await js(`window.__red = null; const i = new Image(); i.onload = () => { const c = document.createElement("canvas"); [c.width, c.height] = [i.width, i.height]; const x = c.getContext("2d"); x.drawImage(i, 0, 0); const d = x.getImageData(0, 0, i.width, i.height).data; let most = 0; for (let y = 0; y < i.height; y += 5) for (let k = 0, n = 0; k < i.width; k++) { const p = (y * i.width + k) * 4; n = d[p] > 200 && d[p + 1] < 60 && d[p + 2] < 60 ? n + 1 : 0; if (n > most) most = n; } window.__red = { wide: most / devicePixelRatio }; }; i.src = "data:image/png;base64,${png}"; return 1`, 20000);
  return [(await until(`return window.__red`, 15000))?.wide, (await raw("return document.documentElement.clientWidth / 2")).ok];
};
const right = ([seen, wants]) => Math.abs(seen - wants) <= 2;
// (a window's first drawing may take its time)
let r; for (let i = 0; i < 8 && !(r && right(r)); i++) { if (i) await later(700); r = await red("size-first"); }
ok("half of the page is half of it on the screen", right(r), r);
for (const [what, looks] of [["resized under something", false], ["resized while the agent looks", true]]) {
  const all = looks ? [act("look"), act("look"), act("look")] : [];
  for (let i = 0; i < 24; i++) { all.push(win("place", box({ w: 900 - i * 18, h: 700 - i * 9, covered: !looks }))); await later((i % 4) * 6); }
  await Promise.all(all); await win("place", box()); await later(500); r = await red(looks ? "size-looks" : "size-under"); ok(`${what}: still so`, right(r), r);
  const s = (await raw("return [innerWidth, innerHeight]")).ok; ok("and laid out as wide as its frame", s?.[0] === 480 && s[1] === 500, s); if (looks) await act("end");
}
await end();
