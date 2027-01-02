// The conversations of the user's other computers, end to end, for nothing: two home folders on this machine stand for two
// computers of one account (its server is a stand-in), each with the real binary, its windows and its phone host. Prints what
// failed, exits 1.
//
//     cargo build && node bench/computers_check.mjs [target/debug/tazuna]
import fs from "node:fs";
import path from "node:path";
import { accountServer, asked, LONG, MODEL, ok, pictures, sleep, stage, until as waits, wrong } from "./phone_stage.mjs";

// (what never comes ends it: the rest stands on it)
const until = async (what, f, ms = 8000) => { const v = await waits(what, f, ms); if (!v) throw new Error(`stopped at "${what}"`); return v; };
const exe = process.argv[2] ?? "target/debug/tazuna", account = await accountServer(), web = { TAZUNA_SYNC: account.url };
const mac = await stage(exe, null, { ...web, VLLM_API_KEY: "the-mac" }, "site"), pc = await stage(exe, null, web, "shop"), PC = account.link(pc), MAC = account.link(mac);
const w = pc.openWindow(), m = mac.openWindow(), windows = {};
/** How the other computer stands in this window, and the last answer to `req`. */
const other = (x) => x.heard.computers?.list.find((c) => !c.here), texts = (x) => x.blocks.filter((b) => b.kind === "text").map((b) => b.text), done = (x) => x.blocks.at(-1)?.kind === "done", say = (x, text, more = {}) => x.say({ op: "send", text, ...more });
const notes = (x) => x.blocks.filter((b) => b.kind === "notice").map((b) => b.text).join(" | ");
const far = path.join(mac.home, ".local/share/tazuna/far", PC), keptOf = (id) => path.join(far, `${id}.json`);
/** The Mac's window on a conversation of the PC's. */
const farWindow = (dir) => (windows[dir + Math.random()] = mac.openWindow({ TAZUNA_FAR: `@${PC}|${dir}` }, mac.home));
const sessions = async (x, dir) => { x.heard.sessions = null; x.say({ op: "sessions", dirs: [dir] }); return (await until("a list", () => x.heard.sessions)).dirs[0]; };

try {
  await until("both windows are up", () => w.view && m.view);
  // a conversation on the PC from before anything was shown
  w.say({ op: "model", ...MODEL }); w.say({ op: "mode", mode: "auto" });
  say(w, "Say hello, before");
  await until("the PC's window has its answer", () => done(w));
  const id = w.view.session_id;

  // each hears of the other, and nothing is shown
  ok("nothing listens before another computer is there", !pc.host() && !mac.host());
  for (const x of [w, m, w, m]) { x.say({ op: "sync", do: "send" }); await sleep(250); }
  w.say({ op: "computers", do: "look" }); m.say({ op: "computers", do: "look" });
  // (one that looked a moment before the other had said who it is looks again by itself: after 8 seconds, then 16)
  await until("each knows the other, and that it can be asked", () => other(w)?.able && other(m)?.able, 45000);
  ok("nothing is shown yet", other(m).may === "off" && other(w).may === "off" && other(m).ours === "off" && !other(m).folders.length && !fs.existsSync(far), other(m));
  m.say({ op: "computers", do: "ours", id: PC, may: "write" });
  await until("nor allowed unasked", () => /asks for them there first/.test(other(m).note));
  ok("which changes nothing", other(m).ours === "off", other(m));

  // asked, no
  m.say({ op: "computers", do: "ask", id: PC });
  await until("both show a number", () => other(m).number && w.heard.computers.asks);
  ok("the same one", other(m).number === w.heard.computers.asks.number && /^\d{3} \d{3}$/.test(other(m).number), [other(m).number, w.heard.computers.asks]);
  w.say({ op: "computers", do: "answer", ask: w.heard.computers.asks.ask, yes: false });
  await until("a no is heard", () => other(m).may === "off" && /said no/.test(other(m).note) && !w.heard.computers.asks);
  ok("and shows nothing", !fs.existsSync(far));
  // asked again, yes
  m.say({ op: "computers", do: "ask", id: PC });
  await until("asked again", () => other(m).number && w.heard.computers.asks);
  w.say({ op: "computers", do: "answer", ask: w.heard.computers.asks.ask, yes: true, may: "write" });
  await until("it is there", () => other(m).on && other(m).may === "write" && other(m).folders.length === 1);
  await until("the PC says so", () => other(w).ours === "write" && other(w).may === "off");

  // its list, and one of its conversations: all of it
  // (the window takes a folder's name from the computer's own list: on Windows with forward slashes)
  const dir = other(m).folders[0], l = await sessions(m, dir);
  ok("its folder is the one there", path.resolve(dir.slice(PC.length + 2)) === path.resolve(pc.repo), dir);
  ok("its conversations are listed as this one's", l.dir === dir && l.list.length === 1 && l.list[0].id === id && l.list[0].first.includes("before"), l);
  const f = farWindow(pc.repo);
  await until("its page is there at once", () => f.view, 3000);
  const from = Date.now();
  f.say({ op: "resume", id });
  await until("the conversation is there", () => texts(f).includes("Hello from the stand-in."));
  ok("quickly", Date.now() - from < 1500, `${Date.now() - from} ms`);
  // (a time's last digit may turn on the way)
  const plain = (x) => JSON.stringify(x.blocks, (_, v) => (typeof v === "number" ? Number(v.toPrecision(12)) : v)), same = (a, b) => plain(a) === plain(b);
  await until("every block as over there", () => same(f, w));
  ok("with its model, mode and folder", f.view.model === w.view.model && f.view.mode === "auto" && f.view.cwd === pc.repo, [f.view.model, f.view.mode, f.view.cwd]);
  ok("and what it used", JSON.stringify(f.view.usage ?? null) === JSON.stringify(w.view.usage ?? null) && f.view.cost_usd === w.view.cost_usd);
  ok("nothing of it runs here", f.heard.resumed?.id === id, f.heard.resumed);

  // sent from here, seen in both as it comes
  let steps = 0; const was = asked.length;
  say(f, "LONG one from the Mac");
  await until("the words come one after the other", () => { const t = texts(f).at(-1) ?? ""; if (t.startsWith("word0") && t.length < LONG.length) steps += 1; return texts(f).at(-1) === LONG && done(f); }, 20000);
  ok("(many times)", steps > 3, steps);
  await until("the PC's window has it too", () => done(w) && same(f, w));
  ok("asked once", asked.slice(was).filter((x) => x.at(-1).content === "LONG one from the Mac").length === 1, asked.slice(was).map((x) => x.at(-1).content));
  // a question, answered here
  f.say({ op: "mode", mode: "ask" });
  await until("the mode is changed there", () => w.view.mode === "ask" && f.view.mode === "ask");
  say(f, "WRITE it");
  const q = await until("it asks here too", () => f.view.asking?.id && f.view.asking);
  ok("with what it would do", JSON.stringify(q).includes("made.txt"), q);
  f.say({ op: "answer", id: q.id, allow: true });
  await until("the answer is taken", () => done(f) && texts(f).at(-1) === "Made one file.");
  ok("and it was done there", fs.existsSync(path.join(pc.repo, "made.txt")) && !fs.existsSync(path.join(mac.repo, "made.txt")));
  // its changes, and a turn undone
  f.heard.review = null;
  f.say({ op: "review", scope: "uncommitted" });
  await until("what changed there is shown here", () => f.heard.review?.text?.includes("made.txt"));
  ok("and only to who asked", !w.heard.review, w.heard.review);
  f.say({ op: "models" });
  await until("the models of the PC are listed", () => f.heard.models);
  f.say({ op: "undo", turn: w.view.changes.at(-1).turn });
  await until("undone from here", () => !fs.existsSync(path.join(pc.repo, "made.txt")));
  f.say({ op: "redo", turn: w.view.changes.at(-1).turn });
  await until("and again", () => fs.existsSync(path.join(pc.repo, "made.txt")));
  // stopped from here
  f.say({ op: "mode", mode: "auto" });
  say(f, "SLOW one");
  await until("it works", () => w.view.busy !== false && f.blocks.some((b) => JSON.stringify(b).includes("sleep 60")));
  await until("the Mac's windows see that", () => m.heard.computers.live.some((c) => c.id === id && c.state === "working" && c.dir === dir));
  f.say({ op: "interrupt" });
  await until("and stops", () => done(f) || /stopped|interrupt/i.test(JSON.stringify(f.blocks.at(-1))));
  await until("which its windows see", () => !m.heard.computers.live.length);
  // what only the PC does
  f.say({ op: "mode", mode: "full" });
  await until("full access is chosen there", () => /Full is chosen on/.test(notes(f)));
  ok("(it is not)", w.view.mode === "auto");
  f.say({ op: "git", do: "commit" });
  await until("as is a commit", () => /only done on/.test(notes(f)));

  // a file of the Mac's goes along
  const pic = path.join(mac.tmp, "two words.png"), bytes = Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), Buffer.alloc(700_000, 7)]);
  fs.writeFileSync(pic, bytes);
  say(f, `Say hello to this "${pic}"`);
  await until("the message arrives with its file", () => w.blocks.some((b) => b.kind === "prompt" && b.text.includes("Say hello to this")) && done(w));
  const there = /"(.+?)"/.exec(w.blocks.findLast((b) => b.kind === "prompt").text)?.[1];
  ok("which lies there now", there && there !== pic && there.startsWith(pc.home) && fs.readFileSync(there).equals(bytes), there);
  await until("the Mac has its answer", () => done(f) && same(f, w));

  // the pictures of an answer come from there, in pieces, and no other file does
  pictures(pc.repo);
  say(f, "SHOWN please");
  await until("an answer with pictures", () => /The start page/.test(texts(f).at(-1) ?? "") && done(f));
  let reqs = 100;
  const get = async (path, at = 0, req = ++reqs) => { f.heard.pic = null; f.say({ op: "pic", req, path, at }); await until(`an answer for ${path}`, () => f.heard.pic?.req === req); return f.heard.pic; };
  const large = fs.readFileSync(path.join(pc.repo, "shots", "large.bmp")), got = [];
  for (let at = 0; at < large.length;) { const p = await get("shots/large.bmp", at); if (!p.ok) { ok("the picture comes", false, p.error); break; } got.push(Buffer.from(p.part.data, "base64")); at = p.part.at; }
  ok("the picture is the same", got.length > 1 && Buffer.concat(got).equals(large), got.length);
  const bell = await get("shots/bell.wav"); ok("a sound it shows comes too", bell.ok && bell.part.type === "audio/wav" && bell.part.of === fs.statSync(path.join(pc.repo, "shots", "bell.wav")).size, bell);
  for (const [p, why] of [["shots/gone.png", /no file/], ["retry.ts", /does not show/]]) { const r = await get(p); ok(`${p} does not come`, r.ok === false && why.test(r.error), r); }

  // the search, a name, taken off the list
  m.say({ op: "search_sessions", query: "LONG one", dirs: [dir] });
  await until("the search finds it there", () => m.heard.session_search?.pc === PC && m.heard.session_search.hits[0]?.dir === dir);
  m.say({ op: "computers", do: "rename", id: PC, c: id, title: "The shop's import", req: 41 });
  await until("it has another name", () => m.heard.moved?.req === 41);
  ok("(it was taken)", m.heard.moved.ok, m.heard.moved);
  await until("in both lists", async () => (await sessions(m, dir)).list[0].first === "The shop's import");
  m.say({ op: "computers", do: "rename", id: PC, c: "nobody", title: "x", req: 42 });
  await until("one that is not there has none", () => m.heard.moved?.req === 42 && m.heard.moved.ok === false && /not on/.test(m.heard.moved.error));
  m.say({ op: "computers", do: "hide", id: PC, c: id, hidden: true, req: 43 });
  await until("taken off its list", async () => m.heard.moved?.req === 43 && m.heard.moved.ok && !(await sessions(m, dir)).list.length);
  m.say({ op: "computers", do: "hide", id: PC, c: id, hidden: false, req: 44 });
  await until("and put back", async () => m.heard.moved?.req === 44 && m.heard.moved.ok && (await sessions(m, dir)).list[0]?.first === "The shop's import");
  m.say({ op: "computers", do: "hide", id: PC, c: "nobody", hidden: false, req: 45 });
  await until("not one that was never there", () => m.heard.moved?.req === 45 && m.heard.moved.ok === false);

  // a new one there, from here
  const n = farWindow(pc.repo);
  await until("a new page", () => n.view);
  n.say({ op: "model", ...MODEL }); // (this window's own choice: the PC has the same)
  say(n, "Say hello, new from the Mac");
  await until("it answers", () => texts(n).at(-1) === "Hello from the stand-in." && done(n), 30000);
  ok("in the PC's folder", n.view.cwd === pc.repo && asked.at(-1).some((x) => JSON.stringify(x).includes("new from the Mac")), n.view.cwd);
  await until("and is in its list", async () => (await sessions(m, dir)).list.length === 2);
  n.p.kill();
  const bad = farWindow("/etc");
  await until("not in a folder tazuna never saw there", () => /has not worked in that folder/.test(notes(bad)));
  bad.p.kill();

  // the PC goes away: what was opened can be read, and nothing is sent
  await until("it is kept", () => fs.existsSync(keptOf(id)), 8000);
  ok("for this user only", process.platform === "win32" || ((fs.statSync(keptOf(id)).mode | fs.statSync(path.join(far, "list.json")).mode) & 0o77) === 0);
  const all = JSON.stringify(f.blocks);
  w.p.kill(); process.kill(pc.host());
  await until("the Mac sees that it is away", () => !other(m).on);
  ok("the list says which can be read", other(m).kept.includes(id), other(m));
  say(f, "Are you there?");
  await until("nothing is sent to nobody", () => f.back?.text === "Are you there?" && /cannot be reached/.test(notes(f)));
  const r = farWindow(pc.repo);
  r.say({ op: "resume", id });
  await until("it can be read anew", () => r.heard.resumed && r.blocks.length > 5);
  ok("all of it", JSON.stringify(r.blocks.filter((b) => b.kind !== "notice")) === JSON.stringify(JSON.parse(all).filter((b) => b.kind !== "notice")));
  // and is back
  const w2 = pc.openWindow();
  await until("the PC is back", () => other(m).on, 20000);
  say(r, "Say hello again");
  await until("and goes on", () => r.blocks.some((b) => b.text === "Say hello again") && done(r) && texts(r).at(-1) === "Hello from the stand-in.", 30000);
  ok("where it was", JSON.stringify(asked.at(-1)).includes("LONG one from the Mac"));

  // only reading
  w2.say({ op: "computers", do: "look" });
  await until("the PC's window lists the Mac", () => other(w2)?.known);
  w2.say({ op: "computers", do: "ours", id: MAC, may: "read" });
  await until("the Mac may only read", () => other(m).may === "read");
  say(r, "Is this taken?");
  await until("and it says so", () => r.back?.text === "Is this taken?" && /only read/.test(notes(r)));
  // the other way: compared once is enough
  m.say({ op: "computers", do: "ours", id: PC, may: "write" });
  await until("the PC sees the Mac's without a second number", () => other(w2).may === "write" && other(w2).on);
  // not shown any more, by who looks: the copies go, the yes stays
  m.say({ op: "computers", do: "leave", id: PC });
  await until("nothing of it is left on the Mac", () => other(m).may === "off" && !fs.existsSync(far));
  m.say({ op: "computers", do: "ask", id: PC });
  await until("which needs no new yes", () => other(m).may === "read" && other(m).on);
  await until("(its list is there again)", () => fs.existsSync(path.join(far, "list.json")));
  // and taken back by the PC
  w2.say({ op: "computers", do: "ours", id: MAC, may: "off" });
  await until("taken back there, it is gone here", () => other(m).may === "off" && !fs.existsSync(far));
  await until("the open window says so", () => { say(r, "x"); return /does not show its chats/.test(notes(r)); });

  ok("the Mac asked no model anything", asked.length > 5 && asked.every((x) => x.key === "Bearer x"), asked.map((x) => x.key));

  // one that is unlinked
  const conf = () => JSON.parse(fs.readFileSync(path.join(pc.kept, "phone.json"))).pcs;
  ok("(the PC knows the Mac)", conf().length === 1);
  account.all.find((c) => c.id === MAC).gone = Date.now();
  w2.say({ op: "sync", do: "send" });
  await until("an unlinked one is forgotten", () => !other(w2) && !conf().length);
  await until("and the host has nobody to be there for", () => !fs.existsSync(path.join(pc.kept, "pcs")));
} catch (e) {
  ok("the check runs through", false, e.stack);
} finally {
  account.stop();
  await mac.stop(); await pc.stop();
}
console.log(wrong.length ? `${wrong.length} wrong` : "all right");
process.exit(wrong.length ? 1 : 0);
