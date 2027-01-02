// The pictures tazuna is shown with elsewhere: the one a shared link carries (public/share.jpg), and the README's in both looks: the banner, the three
// drawings beside the numbers, the desktop app, and the terminal at work (the recording of film.mjs, frame by frame), as windows without a ground of their own. Everything in them is the page itself (`npm run site`) and the built window (`npm run site:window`).
//   PW=playwright node desktop/site/share.mjs OUT, then uv run --with pillow python3 desktop/site/share.py OUT DOCS_IMG
import fs from "node:fs"; import path from "node:path"; import { createRequire } from "node:module";
const pw = createRequire(import.meta.url)(process.env.PW ?? "playwright"), OUT = path.resolve(process.argv[2] ?? "out/site"), SITE = process.env.SITE ?? "http://localhost:1422/", sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(OUT, { recursive: true }); const b = await pw.chromium.launch(); let bad = 0;
const open = async (url, look, width, height, scale, calm) => {
  const c = await b.newContext({ viewport: { width, height }, deviceScaleFactor: scale, reducedMotion: calm ? "reduce" : "no-preference", userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36" }), p = await c.newPage();
  p.on("pageerror", (e) => { bad++; console.log(look, e.message); }); await p.addInitScript((l) => { try { localStorage.setItem("look", l); } catch { /* the default then */ } }, look); await p.goto(url); return p;
};
/** A picture as a window: its corners, a hairline and a shadow, on nothing. */
const framed = async (png, look, width, name) => {
  const p = await open("about:blank", look, width + 52, 1200, 2), dark = look === "dark";
  await p.setContent(`<style>body { margin: 0; background: none; } div { padding: 8px 26px 40px; width: ${width}px; } img { display: block; width: 100%; border-radius: 12px; box-shadow: 0 0 0 1px ${dark ? "#ffffff24" : "#0000002b"}, 0 12px 28px -6px ${dark ? "#000000b0" : "#00000038"}; }</style><div><img src="data:image/png;base64,${png.toString("base64")}"></div>`);
  await p.locator("img").evaluate((i) => i.decode()); await p.locator("div").screenshot({ path: path.join(OUT, `${name}-${look}.png`), omitBackground: true });
};
const app = async (look) => {
  const p = await open(`${SITE}window/index.html?look=${look}`, look, 1240, 800, 2, true); await p.evaluate(() => window.tazuna.ready); await p.evaluate(() => window.tazuna.go("talk")); await sleep(1200);
  await p.mouse.move(620, 799); await p.evaluate(() => document.activeElement?.blur()); await sleep(250); await framed(await p.screenshot(), look, 1240, "app");
};
/** The terminal at work, a picture for every frame and how long each stands (`terminal-LOOK/times.json`): a little slower than it was, since nobody
 *  has read it before; it waits at its question as a person would, goes on with "allow", and stands at the end before it starts again. */
const film = JSON.parse(fs.readFileSync(new URL("./film.json", import.meta.url), "utf8"));
const terminal = async (look) => {
  const W = 940, p = await open(SITE, look, 1440, 1000, 2, true), dir = path.join(OUT, `terminal-${look}`), dark = look === "dark"; fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir, { recursive: true }); await p.waitForSelector(".ask.on");
  await p.evaluate(([w, d]) => { const g = document.querySelector(".glass"), box = document.createElement("div"); box.id = "alone"; document.body.replaceChildren(box); box.append(g); document.documentElement.style.background = document.body.style.background = "none"; box.style.cssText = `width:${w + 52}px;padding:8px 26px 40px;container-type:inline-size`; g.style.cssText = `height:auto;border-radius:12px;box-shadow:0 0 0 1px ${d ? "#ffffff24" : "#0000002b"},0 12px 28px -6px ${d ? "#000000b0" : "#00000038"}`; g.querySelector("pre").style.fontSize = `${(w - 52) / 52.86}px`; }, [W, dark]);
  const box = p.locator("#alone"), times = []; await p.evaluate(() => document.querySelectorAll(".film div").forEach((d) => (d.innerHTML = "")));
  const part = async (reel, slow, last) => { for (const [i, f] of reel.entries()) { await p.evaluate(([f, lines]) => { const rows = document.querySelector(".film").children; for (let k = 1; k < f.length; k += 2) rows[f[k]].innerHTML = lines[f[k + 1]]; }, [f, film.lines]); await box.screenshot({ path: path.join(dir, `${String(times.length).padStart(3, "0")}.png`), omitBackground: true }); times.push(i + 1 < reel.length ? Math.max(30, Math.round(reel[i + 1][0] * slow)) : last); } };
  await part(film.ask, 1.7, 2600); await part(film.yes, 1.5, 5200); fs.writeFileSync(path.join(dir, "times.json"), JSON.stringify(times));
};
/** The README's banner: the name, the thread and the motto, nothing else. */
const banner = async (look) => {
  const p = await open(SITE, look, 1280, 400, 2); await p.addStyleTag({ content: "header :is(nav, .look, .hub, .btn), .open, .device, .means, #why { display: none !important; } header { padding: 34px 60px 0 !important; } header .name { background: none !important; box-shadow: none !important; backdrop-filter: none !important; font-size: 30px !important; gap: 14px !important; } header .mark { width: 46px !important; height: 46px !important; border-radius: 11px !important; } .ride { --h1: 208px !important; min-height: 330px; padding: 0 60px !important; } h1 { padding: 34px 0 0 !important; margin: 0 0 0 -.045em !important; }" });
  await p.evaluate(() => { document.querySelector(".stack").getBoundingClientRect = () => new DOMRect(570, 420, 700, 10); }); // (the thread ends where the window would be)
  await p.waitForFunction(() => document.querySelector("h1.out")); await sleep(1900); await p.screenshot({ path: path.join(OUT, `banner-${look}.png`) });
};
/** The three drawings beside the numbers, on nothing. */
const drawings = async (look) => {
  const p = await open(SITE, look, 1200, 900, 3, true); await p.addStyleTag({ content: ".silk { display: none !important; } html, body { background: none !important; } .come { opacity: 1 !important; transform: none !important; filter: none !important; } .mini { width: 250px !important; height: 66px !important; margin: 0 !important; padding: 4px; --c: 12.4px !important; box-sizing: content-box; }" });
  await p.evaluate(() => document.querySelector("#why").scrollIntoView()); await sleep(900);
  for (const n of ["cents", "gone", "tens"]) await p.locator(`.mini.${n}`).screenshot({ path: path.join(OUT, `${n}-${look}.png`), omitBackground: true });
};
/** 1200 by 630, what every place that shows a link takes: the page's first screen, with only what can still be read when it is a few centimetres wide. */
const link = async () => {
  const p = await open(SITE, "dark", 1200, 630, 1); await p.addStyleTag({ content: `
    header :is(nav, .look, .hub, .btn), .get, .duo, .means, .ask :is(kbd, code) { display: none !important; } header { padding: 34px 60px 0 !important; } header .name { background: none !important; box-shadow: none !important; backdrop-filter: none !important; font-size: 30px !important; gap: 14px !important; } header .mark { width: 46px !important; height: 46px !important; border-radius: 11px !important; }
    .ride { --h1: 182px !important; padding-inline: 60px !important; } h1 { padding-top: 6px !important; margin-bottom: 24px !important; } .open .lead { max-width: none !important; font-size: 33px !important; line-height: 1.34 !important; }
    /* the terminal runs out of the picture to the right and below, with two of its lines: what was asked, and what waits for an answer */
    .device { width: 1560px !important; margin: 32px 0 0 !important; } .glass pre { padding: 21px 24px !important; font-size: 22.4px !important; } .glass pre div:not(:nth-child(3), :nth-child(12)) { display: none; } .glass pre div:nth-child(12) { margin-top: 5px; }
    .ask { position: fixed !important; right: 56px; bottom: 20px !important; margin: 0 !important; font-size: 25px !important; min-height: 80px !important; gap: 30px !important; padding: 11px 11px 11px 30px !important; border-radius: 23px !important; } .ask .btn { min-height: 58px !important; padding: 0 28px !important; font-size: 25px !important; border-radius: 14px !important; } .ask span { gap: 10px !important; }` });
  await p.waitForSelector(".ask.on"); await p.waitForFunction(() => document.querySelector("h1.out")); await sleep(1700); await p.screenshot({ path: path.join(OUT, "share.png") });
};
await Promise.all([link(), ...["dark", "light"].flatMap((l) => [app(l), terminal(l), banner(l), drawings(l)])]); await b.close(); console.log(bad ? `${bad} wrong` : "all right"); process.exit(bad ? 1 : 0);
