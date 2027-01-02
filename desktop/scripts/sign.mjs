#!/usr/bin/env node
// Signs a release's files with tazuna's key and checks each signature against the public half that installed copies carry
// (.github/workflows/sign.yml): `node desktop/scripts/sign.mjs TAG FOLDER`. A tag vX.Y.Z has the terminal's archives, whose
// signature `tazuna upgrade` asks for (src/versions.rs); a tag desktop-vX.Y.Z the three packages of the desktop's updater,
// for which latest.json is written too. The key comes from TAURI_SIGNING_PRIVATE_KEY and goes to Tauri's signer alone. Each
// signature names the file and the version it is for: an older build cannot be passed off as a newer one.
import { execFileSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const [tag = "", folder = ""] = process.argv.slice(2), desktop = join(dirname(fileURLToPath(import.meta.url)), "..");
const stop = (why) => { console.error(`sign: ${why}`); process.exit(1); };
const [, kind, version] = /^(desktop-)?v(\d+\.\d+\.\d+)$/.exec(tag) ?? stop(`"${tag}" is no release's tag`);
if (!existsSync(folder)) stop(`no folder "${folder}"`);
if (!process.env.TAURI_SIGNING_PRIVATE_KEY) stop("TAURI_SIGNING_PRIVATE_KEY is not set");

const files = readdirSync(folder).filter((f) => !f.endsWith(".sig")), one = (is, what) => {
  const found = files.filter(is);
  return found.length === 1 ? found[0] : stop(`${found.length ? `more than one ${what} (${found.join(", ")})` : `no ${what}`} in ${tag}`);
};
/** What must be there: a release that lacks one is not published. */
const wanted = kind
  ? [["darwin-aarch64", ".app.tar.gz"], ["linux-x86_64", ".AppImage"], ["windows-x86_64", "-setup.exe"]].map(([on, end]) => [on, one((f) => f.endsWith(end) && (on === "darwin-aarch64" || f.includes(`_${version}_`)), `*${end}`)])
  : ["aarch64-apple-darwin.tar.gz", "x86_64-apple-darwin.tar.gz", "aarch64-unknown-linux-gnu.tar.gz", "x86_64-unknown-linux-gnu.tar.gz", "x86_64-pc-windows-msvc.zip"].map((t) => [t, one((f) => f === `tazuna-${t}`, `tazuna-${t}`)]);

// minisign's key: two bytes "Ed", its id, and the key itself
const pub = Buffer.from(Buffer.from(process.env.TAZUNA_PUBLIC_KEY ?? JSON.parse(readFileSync(join(desktop, "src-tauri/tauri.conf.json"), "utf8")).plugins.updater.pubkey, "base64").toString().trim().split("\n").at(-1), "base64");
const key = createPublicKey({ format: "jwk", key: { kty: "OKP", crv: "Ed25519", x: pub.subarray(10).toString("base64url") } });
function check(file, sig) {
  const [, line, said, whole] = Buffer.from(sig, "base64").toString().split("\n"), raw = Buffer.from(line, "base64"), note = said.replace(/^trusted comment: /, "");
  return raw.subarray(0, 2).toString() === "ED" && raw.subarray(2, 10).equals(pub.subarray(2, 10)) && note.split("\t").includes(`version:${version}`)
    && verify(null, createHash("blake2b512").update(readFileSync(file)).digest(), key, raw.subarray(10))
    && verify(null, Buffer.concat([raw.subarray(10), Buffer.from(note)]), key, Buffer.from(whole, "base64"));
}

const platforms = {};
for (const [on, name] of wanted) {
  const file = join(folder, name);
  execFileSync(process.execPath, [join(desktop, "node_modules/@tauri-apps/cli/tauri.js"), "signer", "sign", "--app-version", version, file],
    { env: { ...process.env, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "" }, stdio: ["ignore", "ignore", "inherit"] });
  const signature = readFileSync(`${file}.sig`, "utf8").trim();
  if (!check(file, signature)) stop(`the signature of ${name} is not one that installed copies accept: is it the right key?`);
  console.log(`signed ${name}`);
  platforms[on] = { signature, url: `https://github.com/${process.env.GITHUB_REPOSITORY ?? "suwandre/tazuna"}/releases/download/${tag}/${name}` };
}
if (kind) {
  writeFileSync(join(folder, "latest.json"), JSON.stringify({ version, notes: `tazuna desktop ${version}`, pub_date: new Date().toISOString().replace(/\.\d+Z$/, "Z"), platforms }, null, 1));
  console.log(`latest.json: ${version} for ${Object.keys(platforms).join(", ")}`);
}
