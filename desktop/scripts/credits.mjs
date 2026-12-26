// THIRD-PARTY-LICENSES.txt: whose code is in tazuna's downloads, and each one's license. Read from what is built, not from
// what is installed: Rust's dependency list of the terminal and the desktop app (every system, nothing that only builds),
// and the modules that end up in the app's window and the phone's page.
//   node desktop/scripts/credits.mjs           writes the file
//   node desktop/scripts/credits.mjs --check   fails when it is out of date (release.sh)
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const desktop = join(dirname(fileURLToPath(import.meta.url)), "..");
const root = join(desktop, "..");
const out = join(root, "THIRD-PARTY-LICENSES.txt");
const cargo = (...a) => execFileSync("cargo", a, { encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "inherit"] });

const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

/** The license files of a package, and of what it carries from others (third_party/, src/): where MIT is one of several to
 * choose from, only that one; notices always. */
function texts(dir, license, deep = true) {
  const all = readdirSync(dir, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1));
  const files = all.filter((f) => f.isFile() && /^(un)?licen[cs]e|^copying|^copyright|^notice|^third.?party/i.test(f.name) && !/\.(rs|js|ts|html)$/i.test(f.name)).map((f) => f.name);
  const notice = files.filter((f) => /^(notice|third)/i.test(f)), rest = files.filter((f) => !notice.includes(f));
  const mit = /\bMIT\b/.test(license) && /\bOR\b|\//.test(license) || !deep ? rest.filter((f) => /mit/i.test(f)) : [];
  const inside = (d) => readdirSync(d, { withFileTypes: true }).filter((f) => f.isDirectory()).flatMap((f) => [...texts(join(d, f.name), "", false), ...inside(join(d, f.name))]);
  return [...[...(mit.length ? mit : rest), ...notice].map((f) => readFileSync(join(dir, f), "utf8")),
    ...(deep ? all.filter((f) => f.isDirectory() && /^(src|third_party)$/.test(f.name)).flatMap((f) => inside(join(dir, f.name))) : [])];
}

const found = new Map(); // "name version" -> { license, url, texts }
function add(name, version, license, url, who, list) {
  const key = `${name} ${version}`;
  if (!found.has(key)) found.set(key, { license, url, texts: list.length ? list : [], who });
}

// Rust
for (const [manifest, features] of [[join(root, "Cargo.toml"), ["--features", "page"]], [join(desktop, "src-tauri", "Cargo.toml"), []]]) {
  const meta = new Map(JSON.parse(cargo("metadata", "--format-version", "1", "--locked", "--manifest-path", manifest)).packages.map((p) => [`${p.name} v${p.version}`, p]));
  const tree = cargo("tree", "--locked", "--manifest-path", manifest, ...features, "-e", "normal,no-proc-macro", "--target", "all", "--prefix", "none", "-f", "{p}");
  for (const id of new Set(tree.split("\n").map((l) => l.split(" ").slice(0, 2).join(" ")).filter(Boolean))) {
    const p = meta.get(id);
    if (!p) throw new Error(`cargo metadata doesn't know ${id}`);
    if (!p.source) continue; // tazuna itself
    add(p.name, p.version, p.license ?? "", p.repository ?? p.homepage ?? "", p.authors, texts(dirname(p.manifest_path), p.license ?? ""));
  }
}

// the window and the phone's page
const { build, loadConfigFromFile } = await import("vite");
process.chdir(desktop);
const dirs = new Set([join(desktop, "node_modules", "tailwindcss")]); // its base styles are in both
for (const configFile of ["vite.config.ts", "phone/vite.config.ts"]) {
  const plugins = [{ name: "credits", generateBundle(_, bundle) {
    const ids = [...this.getModuleIds(), ...Object.values(bundle).flatMap((b) => b.originalFileNames ?? [])];
    for (const id of ids) {
      const m = id.replaceAll("\\", "/").replace(/^(\.\.\/)+/, "").match(/^(?:\0)?(.*\/)?node_modules\/((?:@[^/]+\/)?[^/?]+)/);
      if (m) dirs.add(m[1]?.startsWith("/") || /^[A-Z]:/.test(m[1] ?? "") ? `${m[1]}node_modules/${m[2]}` : join(desktop, m[1] ?? "", "node_modules", m[2]));
    }
  } }];
  // (without the step that writes the phone's files after its build)
  const { config } = await loadConfigFromFile({ command: "build", mode: "production" }, configFile);
  await build({ ...config, configFile: false, plugins: [...config.plugins.flat(9).filter((p) => p && p.name !== "service-worker"), ...plugins], logLevel: "error", build: { ...config.build, write: false } });
}
for (const dir of [...dirs].sort()) {
  if (!existsSync(join(dir, "package.json"))) throw new Error(`no package.json in ${dir}`);
  const p = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
  const url = typeof p.repository === "string" ? p.repository : p.repository?.url ?? p.homepage ?? "";
  const own = texts(dir, String(p.license ?? ""));
  // the font's package names Google, who hands it out, and not whose it is (github.com/google/fonts, ofl/sourceserif4)
  if (p.name === "@fontsource-variable/source-serif-4") own[0] = own[0].replace(/^Google Inc\./, "Copyright 2014 The Source Serif 4 Project Authors (https://github.com/adobe-fonts/source-serif)");
  add(p.name, p.version, String(p.license ?? ""), url, [typeof p.author === "string" ? p.author : p.author?.name].filter(Boolean), own);
}

// what no package list names
add("The Rust standard library", "", "MIT OR Apache-2.0", "https://github.com/rust-lang/rust", [], [`Copyright (c) The Rust Project Contributors\n\n${MIT}`]);
add("models.dev (the list of models)", "", "MIT", "https://github.com/anomalyco/models.dev", [], [`Copyright (c) 2025 models.dev\n\n${MIT}`]);

// The same license is printed once, under it everyone who uses it with their own copyright lines.
const flat = (s) => s.replace(/[\s*#>]+/g, " ").replace(/[“”]/g, '"').trim().toLowerCase();
const isCopyright = (l) => /^\W*(copyright\b(?!.*(notice|holder|owner|license|law|statement|and related|interest))|\(c\)|©)/i.test(l.trim());
const title = (l) => /^\W*(the )?(mit|isc|bsd|apache|mozilla|zlib|unlicense)?[\w\s.,()"'-]{0,40}licen[cs]e(\s*\(.*\))?\W*$/i.test(l.trim());
const groups = new Map();
const bare = [];
for (const [key, p] of [...found].sort((a, b) => a[0].toLowerCase().localeCompare(b[0].toLowerCase(), "en"))) {
  if (!p.texts.length) {
    // the package names a license and brings no text: MIT's in full where it allows that, with the authors it names
    // else the text of another package of the same project, and the Mozilla license is the same for everyone
    const other = [...found.values()].find((o) => o !== p && o.license === p.license && o.texts.length && ((p.url && o.url === p.url) || p.license === "MPL-2.0"));
    if (other) p.texts = other.texts;
    else if (!/\bMIT\b/.test(p.license)) { bare.push([key, p]); continue; }
    else p.texts = [`Copyright (c) ${p.who?.length ? p.who.join(", ").replace(/\s*<[^>]*>/g, "") : `the authors of ${key.split(" ")[0]}`}\n\n${MIT}`];
  }
  for (const t of p.texts) {
    const lines = t.replace(/\r/g, "").replace(/^\uFEFF/, "").split("\n");
    const long = lines.length > 60; // a long license's own "Copyright [yyyy]" lines belong to it
    const marks = long ? [] : lines.filter(isCopyright).map((l) => l.trim());
    const body = (long ? lines : lines.filter((l, i) => !isCopyright(l) && !(i < 4 && title(l)))).join("\n").replace(/^\s*\n/, "").replace(/\n{3,}/g, "\n\n").trim();
    if (!body && !marks.length) continue;
    const g = groups.get(flat(body)) ?? groups.set(flat(body), { body, users: [] }).get(flat(body));
    g.users.push({ key, license: p.license, url: p.url, marks });
  }
}
if (bare.length) throw new Error(`no license text for: ${bare.map(([k, p]) => `${k} (${p.license || "none named"})`).join(", ")}`);

const clean = (u) => u.replace(/^git\+/, "").replace(/^git:/, "https:").replace(/\.git$/, "");
const line = "=".repeat(100);
let text = `tazuna is built on the work of others. This is their code in tazuna's downloads, and the license of each. These licenses are
theirs and go with their parts only; tazuna's own is in LICENSE.

The list covers the terminal, the desktop app and the phone's page, on every system, so one download holds a part of it.
The AppImage for Linux also carries libraries of the Ubuntu it is built on (GTK, WebKitGTK and what they need), unchanged,
under their own licenses, most of them the LGPL. Their sources and copyright notices: https://packages.ubuntu.com

${found.size} parts. Written by desktop/scripts/credits.mjs.
`;
for (const g of [...groups.values()].sort((a, b) => b.users.length - a.users.length || a.users[0].key.localeCompare(b.users[0].key, "en"))) {
  text += `\n${line}\n\n`;
  for (const u of g.users) text += `${u.key.trim()} (${u.license || "see below"})${u.url ? `  ${clean(u.url)}` : ""}\n${u.marks.map((m) => `    ${m}\n`).join("")}`;
  text += `\n${g.body}\n`;
}
text = text.replace(/[ \t]+$/gm, "");

if (process.argv.includes("--check")) {
  const same = existsSync(out) && readFileSync(out, "utf8").replace(/\r/g, "") === text;
  console.log(same ? "THIRD-PARTY-LICENSES.txt is up to date" : "THIRD-PARTY-LICENSES.txt is out of date: node desktop/scripts/credits.mjs");
  process.exit(same ? 0 : 1);
}
writeFileSync(out, text);
console.log(`${found.size} parts, ${groups.size} license texts, ${Math.round(text.length / 1024)} KB`);
