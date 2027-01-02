// Markdown for model answers: code fences (coloured, with their language and a copy button), headings, lists (nested,
// numbered from where they start; "- [x]" task items with a drawn box), quotes (what is in one is read the same way),
// tables (aligned as their |:--:| line says), rules (---), paragraphs (a single newline is a line break, as chat apps have
// it), `code`, **bold**, *italic*, _italic_, ~~struck~~, links, footnote marks, <br>, <kbd>, <sub> and <sup>, TeX between
// $…$ (pandoc's rule), \(…\), $$…$$ or \[…\] (lib/math.tsx). React elements only, never raw HTML, so a reply cannot inject
// markup. A web link opens in the browser through the core's opener (http and https only), never inside the window (in a
// conversation on another computer: in the Browser tab, farpages.tsx); a link
// to a file here opens the read-only preview, or a page, PDF or picture its app. A picture stands where it is named
// (components/Pictures.tsx) and a sound plays there (Sounds.tsx), a ```mermaid block is drawn (Diagram.tsx), a table sorts, copies and charts (AnswerTable.tsx).
import { createContext, Fragment, memo, useContext, useState, type ReactNode } from "react";
import { Check, WrapText } from "lucide-react";
import { AnswerTable } from "../components/AnswerTable";
import { CopyWords, useCopy } from "../components/Copied";
import { Diagram } from "../components/Diagram";
import { Pictures, PicturesCtx } from "../components/Pictures";
import { Sounds } from "../components/Sounds";
import { CHAT_ID, mayName, Named } from "./chats";
import { elsewhere, SOUND } from "./elsewhere";
import { FarPagesCtx, linkSaid, PAGE, PageName } from "./farpages";
import { math } from "./math";
import { core, inTauri } from "./tazuna";
import { wide } from "./wide";

/** Provided by App/Transcript: Quick File Peek links only activate inside a project conversation (never dead links in
 * plain chats where `folder` is null; review 25, D6). */
export const MarkdownPeekCtx = createContext(false);

const open = (url: string) => (inTauri ? core.openLink(url) : window.open(url, "_blank", "noopener"));
/** A web link. In a conversation on another computer it opens in the Browser tab, where "localhost" is that computer. */
function WebLink({ url, children }: { url: string; children: ReactNode }) {
  const far = useContext(FarPagesCtx);
  return <a href={url} title={far ? linkSaid(url, far.name) : url} onClick={(e) => { e.preventDefault(); if (far) far.link(url, e.metaKey || e.ctrlKey); else open(url); }}>{children}</a>;
}

// TeX in a line, by pandoc's rule: $$…$$ first (taken as $…$ it left a "$" on each side, design review 12), then $…$ whose
// opening $ has no space after it and whose closing $ has none before it and no letter, digit or _ after it: "$O(k)$" and
// "$k$" are math, "$5 per month, or $12" stays money and `echo $HOME/$USER` text. Never over a code span's backtick: code
// comes first. Bold, italic, struck text and a link's words may run over a line's end (one paragraph is read whole).
const TEX = String.raw`\$\$[^$\n\`]+?\$\$|\$(?![\s$])[^$\n\`]*?(?<![\s\\])\$(?!\w)`;
// a URL one character (or one "(…)") at a time: as `(?:[^\s()]+|…)+` a link still streaming in, its ")" not yet there,
// tried every split of its path, twice the time for each character more, and the window froze mid-reply (2026-12-12)
// A link's target is any (a file's too), read the same way.
const LINK_TARGET = String.raw`(?:[^\s()]|\([^\s()]*\))+`;
const URL_BARE = String.raw`https?:\/\/(?:[^\s<>()]|\([^\s<>()]*\))*(?:[^\s<>().,;:!?'"]|\([^\s<>()]*\))`;
// bold and italic hold code spans whole and a star of their own ("**2 * 3 = 6**"); each way to go on starts with another
// character, so a mark left open is read once, not every way
const CODE = "```[^`\\n]+```|``(?!`)(?:[^`\\n]|`(?!`))+``|`[^`\\n]+`", BOLD = `\\*\\*\\*(?![\\s*])[^*\`]+?(?<!\\s)\\*\\*\\*|\\*\\*(?!\\s)(?:${CODE}|[^*\`]|\\*(?!\\*))+?(?<!\\s)\\*\\*`;
const ITALIC = `(?<![\\w*])\\*(?![\\s*])[^*]+?(?<![\\s*])\\*(?![\\w*])|(?<![\\w_])_(?![\\s_])(?:${CODE}|[^_\\n\`]|(?<=\\w)_(?=\\w))+?(?<![\\s_])_(?![\\w_])`;
const HTML = String.raw`<br\s*\/?>|<kbd>[^<\n]+<\/kbd>|<sub>[^<\n]+<\/sub>|<sup>[^<\n]+<\/sup>|&(?:amp|lt|gt|quot|apos|nbsp|#39);|\[\^[\w-]{1,20}\]`;
const ENTITY: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", "#39": "'", nbsp: "\u00a0" };
// a picture: its file's name may hold spaces (a Mac's screenshots do) and "(2)"; a title after it is not read. A badge is a
// picture in a link: its words, linked
const IMAGE = String.raw`!\[[^\]\n]*\]\((?:<[^<>\n]+>|(?:[^()\n]|\([^()\n]*\))*?\.[A-Za-z\d]{3,4}|${LINK_TARGET})(?:\s+"[^"\n]*")?\)`;
const BADGE = String.raw`\[!\[[^\]\n]*\]\([^()\s]+\)\]\(${LINK_TARGET}\)`;
const INLINE = new RegExp(String.raw`(\\[\\` + "`" + String.raw`*$~_\[\]<>#|&]|${CODE}|${TEX}|\\\(.+?\\\)|${IMAGE}|${BADGE}|${BOLD}|~~(?![\s~])[^~]+?(?<![\s~])~~|${ITALIC}|${HTML}|\[[^\]]+\]\(${LINK_TARGET}\)|${URL_BARE})`);

/** The words of a text still being written as they will read once its last mark is closed: "**some" is bold already, a code
 * word is code, a link its words; a formula waits until it is whole. The marks and the address showed for up to half of an
 * answer's updates and went (review 31). A `[` or a `*` that turns out to be only itself is back with the next words. */
export function closed(text: string): string {
  text = text.replace(/(?<!\$)\$\$(?![\s$])[^$\n]+\$$/, ""); // $$…$, half of its closing mark there
  const rest = (s: string) => s.split(INLINE).at(-1)!; // what follows the last whole mark
  const tail = rest(text), tick = /(`+)[^`\n]*$/.exec(tail);
  let t = text, code = "";
  if (tick) {
    if (tick[0] !== tick[1]) code = tick[0] + tick[1];
    t = t.slice(0, t.length - tick[0].length);
  } else {
    // TeX from its opening mark; a "$" that words follow is a shell's variable or money
    const tex = /\\\([^\n]*$|\$\$[^$\n]*$|(?<!\$)\$(?![\s$\d])([^$\n]*)$/.exec(tail), said = tex?.[1];
    if (tex && (said === undefined || said.length < 3 || /\\/.test(said) || (/[\^_{}=(+<>]/.test(said) && !/[a-z]{2} [a-z]{2}/.test(said)))) t = t.slice(0, t.length - tex[0].length);
    t = t.replace(/\\$|<(?:br? ?\/?)?$|(?<=^|\s)[~_]+$/, "");
  }
  // (a picture is there once it is whole)
  t = t.replace(/(?<=^|\s)!(?:\[[^\]\n]*(?:\](?:\((?:[^()\n]|\([^()\n]*\))*(?:\([^()\n]*)?)?)?)?$/, "").replace(/!?\[((?:`[^`\n]*`|[^\]`\n])*)(?:\](?:\([^)\s]*)?)?$/, "$1");
  // the last mark opened and not closed: a whole one was split off, so one left between those is open to the end
  const parts = t.split(INLINE);
  for (let i = parts.length - 1; i >= 0; i -= 2) for (const mark of ["***", "**", "~~", "*"]) {
    const at = parts[i].lastIndexOf(mark), inner = parts[i].slice(at + mark.length);
    if (at < 0 || /^\s/.test(inner) || (mark === "*" && !/^(?:$|[\p{L}\p{N}"'(“])/u.test(inner)) || /[\w*~]/.test(parts[i][at - 1] ?? "")) continue;
    // (half of the closing mark goes with it: "**some*")
    const said = (inner + parts.slice(i + 1).join("") + code).replace(/[*~]$/, "").trimEnd();
    return parts.slice(0, i).join("") + parts[i].slice(0, at) + (said && mark + said + mark);
  }
  return t + code;
}

/** A link to a file here (2026-12-17: `[Open the preview](file:///tmp/x/preview.html)` showed as its markdown): a path in
 * the project, an absolute path or a file:/// URL, with a :line or #L line if any. Never another scheme (javascript:,
 * data:), a host (//example.com, \\host\share, file://host/) or a step out with "..". */
function localTarget(target: string): { path: string; line?: string; abs: boolean } | null {
  let t = target;
  if (/^file:/i.test(t)) {
    if (!/^file:\/\/\//i.test(t)) return null;
    try { t = decodeURIComponent(t.slice(7)); } catch { return null; }
    if (/^\/[A-Za-z]:\//.test(t)) t = t.slice(1); // file:///C:/x is C:/x
  }
  const drive = /^[A-Za-z]:[\\/]/.test(t);
  if (elsewhere(t) || t.includes("..") || /[\0-\x1f]/.test(t) || (!drive && /^[A-Za-z][A-Za-z0-9+.-]*:/.test(t))) return null;
  const m = /^(.+?\.[A-Za-z0-9]{1,8})(?:(?::|#L)(\d{1,6})(?:[-:]L?\d{1,6})?)?$/.exec(t.replace(/^\.\//, ""));
  return m ? { path: m[1], line: m[2], abs: drive || m[1].startsWith("/") } : null;
}
/** What opens in its app rather than the preview: the browser for a page; never a program or a script (open_local). */
const VIEWER = /\.(?:html?|pdf|png|jpe?g|gif|webp)$/i;
const openLocal = (path: string) => window.dispatchEvent(new CustomEvent("tazuna-open-local", { detail: { path } }));

/** A picture or a sound that an answer shows. */
type Shown = { alt: string; target: string; sound?: boolean };
/** Its mark: its words and where it is, an image file or a sound file here, or a picture's web address; null for what is
 * neither (a sound on the web too: it is a link). */
function picture(mark: string): Shown | null {
  const m = /^!\[([^\]\n]*)\]\((?:<([^<>\n]+)>|([^]*?))(?:\s+"[^"\n]*")?\)$/.exec(mark), target = (m?.[2] ?? m?.[3] ?? "").trim();
  if (m && SOUND.test(target.replace(/[?#].*$/, ""))) return /^(?!file:\/\/\/)[a-z][a-z0-9+.-]+:/i.test(target) ? null : { alt: m[1].trim(), target, sound: true };
  return m && (/^https?:\/\/./i.test(target) || (/\.(?:png|jpe?g|gif|webp|svg|bmp|avif)$/i.test(target) && !/^(?!file:\/\/\/)[a-z][a-z0-9+.-]+:/i.test(target))) ? { alt: m[1].trim(), target } : null;
}
/** A line's (or an item's) pictures and sounds, which stand under it, and its words without them: "The chart: ![…](…)" ends at
 * its colon, and one within a sentence leaves its description there. A plain link to a sound that is all of the line plays there
 * too (an agent that was not told of the window writes it so); not while the line is `open`: more of it may come. */
function pictured(text: string, open = false): { words: string; pics: Shown[] } | null {
  const link = open ? null : /^(?:[*][*])?\[([^\]\n]+)\]\(((?:[^\s()]|\([^\s()]*\))+)\)(?:[*][*])?$/.exec(text.trim());
  if (link && SOUND.test(link[2]) && localTarget(link[2])) return { words: "", pics: [{ alt: plain(link[1]), target: link[2], sound: true }] };
  if (!text.includes("![")) return null;
  const parts = text.split(INLINE), pics: Shown[] = [];
  let said = parts[0];
  for (let i = 1; i < parts.length; i += 2) {
    const p = parts[i].startsWith("![") ? picture(parts[i]) : null;
    if (p) {
      pics.push(p);
      const last = !parts.slice(i + 1).filter((x, j) => j % 2 === 0 || !x.startsWith("![")).join("").trim();
      if (said.trim() && !(last && /[.:!?)]\s*$/.test(said))) said += p.alt;
    } else said += parts[i];
    said += parts[i + 1];
  }
  return pics.length ? { words: said.trim(), pics } : null;
}

/** What a line shows, in its order: pictures that follow each other side by side, sounds on one card. */
function Showing({ list, small, canPeek }: { list: Shown[]; small?: boolean; canPeek: boolean }) {
  const runs: Shown[][] = [];
  for (const s of list) if (runs.length && !runs.at(-1)![0].sound === !s.sound) runs.at(-1)!.push(s); else runs.push([s]);
  return <>{runs.map((r, i) => (r[0].sound ? <Sounds key={i} small={small} list={r} onOpen={canPeek ? peek : undefined} /> : <Pictures key={i} small={small} list={r} />))}</>;
}

/** A newline left in a paragraph's text is a line break (chat apps have it so; a haiku in a quote ran on as one line). */
const breaks = (p: string, key: number) => (p.includes("\n") ? p.split("\n").map((x, j) => <Fragment key={`${key}.${j}`}>{j > 0 && <br />}{named(x, j)}</Fragment>) : named(p, key));
// a chat named by its ID shows its title and opens it (lib/chats.tsx)
const named = (p: string, key: number) => (mayName(p) ? <Named key={`c${key}`} text={p} /> : p);

/** Inline code; hex colours (`#4282aa`) get a colour swatch, and project file references (`src/engine.rs:915`)
 * open Quick File Peek on click or Enter/Space only when inside a project folder (review 24 S1 + review 25 D6). */
// (a line, a range or a column after it: "a.ts:12-20", "a.ts:12:5", "a.ts#L12"; "[id]", "(shop)", "+page" and "$lib" are
// folders and files of the web frameworks; the ending has a letter, "1/2.5" is no file; a \ only on Windows)
const FILE_REF = /^([\w./@+$~()[\]\\-]+\.(?=\d*[A-Za-z])[A-Za-z0-9]{1,8})(?:(?::|#L)(\d{1,6})(?:(?::|[-–]L?)\d{1,6})?)?$/;
const onWindows = typeof navigator !== "undefined" && navigator.userAgent.includes("Windows");
const peek = (path: string, line?: string) => window.dispatchEvent(new CustomEvent("tazuna-peek", { detail: { path, line: line ? Number(line) : undefined } }));
function inlineCode(t: string, key: number, canPeek: boolean): ReactNode {
  if (/^#(?:[0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(t)) {
    return <code key={key} className="whitespace-nowrap"><span aria-hidden="true" className="mr-1 inline-block size-[0.8em] translate-y-[0.08em] rounded-[3px] shadow-[inset_0_0_0_1px_rgba(0,0,0,.18)]" style={{ background: t }} />{t}</code>;
  }
  const f = canPeek && inTauri && !t.startsWith("http") && !elsewhere(t) && !t.includes("..") && (onWindows || !t.includes("\\")) && FILE_REF.exec(t);
  // Require a path separator or explicit :line so bare prose tokens (`main.rs`, `obj.go`) don't become error-prone links.
  if (f && (/[/\\]/.test(f[1]) || (!!f[2] && !!langOf(f[1])))) {
    const go = () => peek(f[1], f[2]);
    return <code key={key} role="button" tabIndex={0} onClick={go} onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); go(); } }}
      title={`Peek ${t}`} className="cursor-pointer underline decoration-line-strong underline-offset-2 hover:text-accent-ink hover:decoration-accent">{t}</code>;
  }
  return CHAT_ID.test(t) ? <Named key={key} text={t} code /> : PAGE.test(t) ? <PageName key={key} path={t} code or={<code>{t}</code>} /> : <code key={key}>{t}</code>;
}

// canPeek null: inside a link's words, which keep their marks but make no second link or file button
function inline(text: string, canPeek: boolean | null = false): ReactNode[] {
  // the split keeps what matched at the odd places: only those are read as marks (a sentence that began and ended with "$"
  // is text)
  return text.split(INLINE).map((p, i) => {
    if (i % 2 === 0) return breaks(p, i);
    if (p.length === 2 && p.startsWith("\\")) return p[1];
    // (``a ` b`` and ```x``` are code words too: their ticks and the space inside them go)
    if (p[0] === "`") { const n = p.search(/[^`]/), t = p.slice(n, -n); return inlineCode(n > 1 ? t.trim() : t, i, !!canPeek); }
    if (p.startsWith("$$")) return math(p.slice(2, -2), "inline", i);
    if (p.startsWith("$")) return math(p.slice(1, -1), false, i);
    if (p.startsWith("~~")) return <del key={i}>{inline(p.slice(2, -2), canPeek)}</del>;
    if (p.startsWith("\\(") && p.endsWith("\\)")) return math(p.slice(2, -2), false, i);
    // what is inside bold or italic is read again: **`file.ts` lines 3-4** showed its backticks (design review 5)
    if (p.startsWith("***") && p.endsWith("***") && p.length > 6) return <strong key={i}><em>{inline(p.slice(3, -3), canPeek)}</em></strong>;
    if (p.startsWith("**") && p.endsWith("**") && p.length > 3) return <strong key={i}>{inline(p.slice(2, -2), canPeek)}</strong>;
    if (/^([*_])(?!\1)[^]*\1$/.test(p)) return <em key={i}>{inline(p.slice(1, -1), canPeek)}</em>;
    // the few tags answers use for want of a mark; nothing else of HTML is read
    if (/^<br/.test(p)) return <br key={i} />;
    if (p[0] === "<") { const Tag = p.slice(1, 4) as "kbd" | "sub" | "sup"; return <Tag key={i}>{inline(p.slice(5, -6), canPeek)}</Tag>; }
    if (p[0] === "&") return ENTITY[p.slice(1, -1)];
    if (p.startsWith("[^")) return <sup key={i}>{p.slice(2, -1)}</sup>;
    // a picture where none can stand (a heading, a cell's sentence, a conversation from elsewhere): its words, one on the web
    // linked. Nothing loads from the network
    if (p.startsWith("![")) {
      const m = /^!\[([^\]\n]*)\]\(([^]*)\)$/.exec(p)!, at = picture(p)?.target ?? m[2], said = m[1] || at;
      return canPeek !== null && /^https?:/i.test(at) ? <WebLink key={i} url={at}>{said}</WebLink> : <span key={i} className="text-muted">{said}</span>;
    }
    const badge = /^\[!\[([^\]\n]*)\]\(([^()\s]+)\)\]\((.+)\)$/.exec(p);
    if (canPeek === null) return badge ? badge[1] || badge[3] : p;
    const md = badge ? [p, badge[1] || badge[3], badge[3]] : p.match(/^\[([^\]]+)\]\((.+)\)$/);
    const url = md ? md[2] : p;
    // pass the link's text through inline() so [`file.ts`](url) renders as code inside the link
    if (/^https?:\/\/./.test(url)) return <WebLink key={i} url={url}>{md ? inline(md[1], null) : p}</WebLink>;
    const file = md && localTarget(url);
    if (!md || !file) return p;
    const label = inline(md[1], null);
    // an absolute path needs no project to open in its app; the core checks the file is one (open_local)
    if (VIEWER.test(file.path) && (canPeek || (inTauri && file.abs))) {
      return <button type="button" key={i} className="file-link" title={`Open ${file.path}`} onClick={() => openLocal(file.path)}>{label}</button>;
    }
    if (canPeek && !VIEWER.test(file.path)) return <button type="button" key={i} className="file-link" title={`Peek ${file.path}`} onClick={() => peek(file.path, file.line)}>{label}</button>;
    // nothing here to open it with (a plain chat, a relative path): its words and where it points, not its markdown
    const words = <>{label} (<code>{file.path}</code>)</>;
    return PAGE.test(file.path) ? <PageName key={i} path={file.path} or={words}>{label}</PageName> : <Fragment key={i}>{words}</Fragment>;
  });
}

/** A text's words without its marks: a table's cells, to sort, chart and copy. */
export function plain(text: string): string {
  return text.split(INLINE).map((p, i) => {
    if (i % 2 === 0) return p;
    if (p.length === 2 && p[0] === "\\") return p[1];
    if (p[0] === "`") { const n = p.search(/[^`]/), t = p.slice(n, -n); return n > 1 ? t.trim() : t; }
    if (p[0] === "$" || p.startsWith("\\(")) return p; // (TeX stays TeX)
    if (p[0] === "&") return ENTITY[p.slice(1, -1)];
    if (p.startsWith("[^")) return "";
    if (/^<br/.test(p)) return " ";
    if (p[0] === "<") return plain(p.slice(5, -6));
    const link = /^\[?!\[([^\]\n]*)\]/.exec(p) ?? /^\[([^\]]+)\]\(/.exec(p), mark = /^(\*\*\*|\*\*|~~|[*_])([^]*)\1$/.exec(p);
    return link ? plain(link[1]) : mark ? plain(mark[2]) : p;
  }).join("").trim();
}

// a few words that read as keywords in most languages; strings, numbers and comments by their usual marks
const KW = new Set(("fn let mut const var function return if else for while loop match in of import export from as use pub " +
  "struct enum impl trait type interface class def self this new await async try catch except finally raise throw " +
  "true false null None True False nil package func go defer break continue switch case default where with yield").split(" "));
// more of them where the file's language is known (in a block without one, "is", "and" or "do" may well be words)
const KW_MORE = new Set(("readonly extends implements typeof keyof instanceof undefined void static private protected public abstract satisfies " +
  "declare namespace elif lambda pass not and or is then fi do done esac local mod crate super dyn unsafe range chan").split(" "));
// SQL's, in any case
const SQL = new Set("select from where join left right inner outer on insert into values update set delete create table index alter drop and or not null is in as order by group having limit offset distinct union all case when then else end primary key references default begin commit".split(" "));

// a file's language by its extension (or its name): the highlighter's comment marks follow it (lib/steps.ts reads a step's
// file by it); none: plain text
const EXT: Record<string, string> = {};
for (const [lang, exts] of Object.entries({ ts: "ts tsx mts cts", js: "js jsx mjs cjs", json: "json jsonc json5", rs: "rs", go: "go", py: "py pyi",
  rb: "rb rake", java: "java", kt: "kt kts", swift: "swift", c: "c h", cpp: "cpp cc cxx hpp hh", cs: "cs", php: "php", sh: "sh bash zsh fish env",
  yaml: "yml yaml", toml: "toml ini cfg", sql: "sql", md: "md mdx markdown txt", css: "css", scss: "scss sass less", html: "html htm xml svg", vue: "vue",
  svelte: "svelte", lua: "lua", dart: "dart", scala: "scala", r: "r" })) for (const e of exts.split(" ")) EXT[e] = lang;
export function langOf(path?: string | null): string | null {
  const name = (path ?? "").slice(Math.max((path ?? "").lastIndexOf("/"), (path ?? "").lastIndexOf("\\")) + 1);
  if (/^(Dockerfile|Makefile|\.env(\..*)?|\.\w*rc)$/.test(name)) return "sh";
  return name.includes(".") ? EXT[name.slice(name.lastIndexOf(".") + 1).toLowerCase()] ?? null : null;
}

// comment marks by language: // (not a URL's, after "(" or ":": `url(//cdn…)`) and /* */ in the C-likes, # after a space or
// at the start in the shells, Python, YAML, TOML and Ruby (not ${#x}), -- in SQL and Lua, <!-- --> in markup; a block
// without its language keeps the usual guess. A JSDoc line's leading * is read in code() (a line is coloured alone)
const SLASH = String.raw`(?<![:(])\/\/.*$|\/\*.*?(?:\*\/|$)`, BLOCK = String.raw`\/\*.*?(?:\*\/|$)`, MARKUP = "<!--.*?(?:-->|$)";
const COMMENTS: Record<string, string> = { any: String.raw`(?<![:(])\/\/.*$|#(?![\w[!]).*$|--\s.*$`, hash: String.raw`(?<!\S)#.*$`, dash: "--.*$", slash: SLASH, css: BLOCK, html: MARKUP, mixed: `${SLASH}|${MARKUP}` };
// data and markup: only their literals read as keywords ("name: Build and test" has none)
const DATA = new Set(["yaml", "toml", "json", "html", "css", "scss"]), LITERALS = new Set("true false null None True False nil".split(" "));
const FAMILY: Record<string, string> = { py: "hash", rb: "hash", sh: "hash", yaml: "hash", toml: "hash", r: "hash", sql: "dash", lua: "dash", css: "css", html: "html", vue: "mixed", svelte: "mixed" };
const TOKENS = String.raw`"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\`(?:\\.|[^\`\\])*\`|\b\d[\d_.]*\b|\b[A-Za-z_]\w*\b`;
const SPLITS = new Map<string, RegExp>();

/** A code line in colours: comments, strings, numbers, keywords (also the review's diff lines and a step's code). `lang`: the
 * file's (`langOf`), for its comment marks; "md" and "text" stay plain; none: a guess that suits most. */
export function code(line: string, key: number, newline = true, lang?: string | null): ReactNode {
  if (lang === "md" || lang === "text") return <span key={key}>{line}{newline && "\n"}</span>;
  const family = lang ? FAMILY[lang] ?? "slash" : "any";
  // inside a /* */ block: a line that starts with * ("* @param x", "*/"), but not "* factor;", a product's next line
  if (/^(slash|css|mixed)$/.test(family) && /^\s*\*(\/|\s|$)/.test(line) && !/;\s*$/.test(line)) return <span key={key}><span className="tok-comment">{line}</span>{newline && "\n"}</span>;
  let split = SPLITS.get(family);
  if (!split) SPLITS.set(family, (split = new RegExp(`(${COMMENTS[family]})|(${TOKENS})`)));
  // the split keeps a comment at i + 1 and any other token at i + 2
  const parts = line.split(split), out: ReactNode[] = [];
  for (let i = 0; i < parts.length; i += 3) {
    if (parts[i]) out.push(parts[i]);
    const c = parts[i + 1], t = parts[i + 2];
    if (c) out.push(<span key={i} className="tok-comment">{c}</span>);
    else if (t) out.push(/^["'`]/.test(t) ? <span key={i} className="tok-string">{t}</span>
      : /^\d/.test(t) ? <span key={i} className="tok-number">{t}</span>
      : (lang && DATA.has(lang) ? LITERALS.has(t) : KW.has(t) || (lang && KW_MORE.has(t)) || (lang === "sql" && SQL.has(t.toLowerCase()))) ? <span key={i} className="tok-keyword">{t}</span> : t);
  }
  return <span key={key}>{out}{newline && "\n"}</span>;
}

// a fenced code block's info string ("python", "typescript", "text", "markdown") mapped to `code`'s language id
const FENCE_LANG: Record<string, string> = {
  python: "py", typescript: "ts", javascript: "js", rust: "rs", golang: "go", shell: "sh", console: "sh", terminal: "sh",
  "c++": "cpp", csharp: "cs", "c#": "cs", ruby: "rb", kotlin: "kt", markdown: "md", text: "text", plain: "text", plaintext: "text",
  diff: "text", patch: "text", log: "text",
};
export function fenceLang(raw?: string | null): string | null {
  const l = (raw ?? "").trim().toLowerCase();
  if (!l) return null;
  if (FENCE_LANG[l]) return FENCE_LANG[l];
  return EXT[l] ?? null;
}

// A pipe in inline code (a shell pipeline), or an escaped one, isn't a column break.
function cells(row: string) {
  const parts = [""];
  for (const token of row.trim().replace(/^\|/, "").replace(/\|$/, "").match(/`[^`]*`|\\\||[^`|\\]+|./g) ?? []) {
    if (token === "|") parts.push("");
    else parts[parts.length - 1] += token === "\\|" ? "|" : token;
  }
  return parts.map((c) => c.trim());
}

/** A line of code, coloured once: an answer's code grew by a line and all of it was coloured again. */
const Line = memo(({ line, lang }: { line: string; lang: string | null }) => code(line, 0, true, lang));

/** A fenced block: its language and a copy button over it (until desktop 0.1.74 a bare box). */
function CodeBlock({ lang, lines }: { lang: string; lines: string[] }) {
  const [done, copy] = useCopy("Could not copy the code. Select it and copy manually.");
  const [wrap, setWrap] = useState(false);
  const norm = fenceLang(lang);
  return (
    <div className="code-block">
      <div className="code-head"><span title={lang || undefined}>{lang || "code"}</span>
        <button type="button" className="ml-auto" aria-pressed={wrap} onClick={() => setWrap(!wrap)} title="Wrap long lines"><WrapText size={13} strokeWidth={1.5} />Wrap</button>
        <button onClick={() => copy(lines.join("\n"))} title="Copy the code"><CopyWords done={done != null} /></button></div>
      <pre tabIndex={wrap ? undefined : 0} className={wrap ? "whitespace-pre-wrap [overflow-wrap:anywhere]" : "outline-offset-[-2px]"}><span className="tz-cut"><span ref={wide} className="tz-long"><code>{lines.map((l, i) => <Line key={i} line={l} lang={norm} />)}</code></span></span></pre>
    </div>
  );
}

// a short cell ("+2 −1") stays on one line; a long one wraps, its code too (a long path crushed the other columns)
const short = (c: string) => (c.length <= 12 ? "nowrap" : undefined);
/** A table's row. `align`: a letter for each column, from its |:--:| line. */
const Row = memo(({ row, align, peek, pics, live }: { row: string; align: string; peek: boolean; pics: boolean; live: boolean }) => {
  const all = cells(row);
  return <tr>{all.map((c, j) => {
    // a cell that is a picture shows it (before and after beside each other)
    const seen = pics ? pictured(c, true) : null, shown = seen && !seen.words && seen.pics.every((p) => !/^https?:/i.test(p.target));
    return <td key={j} style={{ textAlign: align[j] === "r" ? "right" : align[j] === "c" ? "center" : "left", whiteSpace: short(c) }}>
      {shown ? <Showing small list={seen.pics} canPeek={peek} /> : inline(live && j === all.length - 1 ? closed(c) : c, peek)}</td>;
  })}</tr>;
});

/** A list's item: its paragraphs and the lists under it, in their order. */
type Item = (string | List)[];
type List = { ordered: boolean; start: number; indent: number; items: Item[] };

function drawList(l: List, key: number, peek: boolean, pics: boolean, live: boolean): ReactNode {
  // a list of sounds and nothing else is one card, not a card at each bullet
  const heard = pics ? l.items.map((it, i) => (it.length === 1 && typeof it[0] === "string" ? pictured(it[0], live && i === l.items.length - 1) : null)) : [];
  if (heard.length && heard.every((s) => s && !s.words && s.pics.every((p) => p.sound))) return <Showing key={key} list={heard.flatMap((s) => s!.pics)} canPeek={peek} />;
  const items = l.items.map((it, i) => {
    // a task item: its box drawn, done or not (not a form's checkbox: nothing here can be ticked)
    const task = /^\[([ xX])\]\s+([^]*)/.exec(it[0] as string), apart = it.filter((b) => typeof b === "string").length > 1;
    const box = task && <span role="img" aria-label={task[1] === " " ? "to do" : "done"} className="task-box">{task[1] !== " " && <Check size={11} strokeWidth={2.25} />}</span>;
    return <li key={i} className={task ? "task" : undefined}>{it.map((b, j) => {
      const last = live && i === l.items.length - 1 && j === it.length - 1;
      if (typeof b !== "string") return drawList(b, j, peek, pics, last);
      const all = task && !j ? task[2] : b, seen = pics ? pictured(all, last) : null, said = seen?.words ?? all, words = <>{!j && box}{inline(last ? closed(said) : said, peek)}</>;
      return <Fragment key={j}>{apart ? <p>{words}</p> : words}{seen && <Showing list={seen.pics} canPeek={peek} />}</Fragment>;
    })}</li>;
  });
  return l.ordered ? <ol key={key} start={l.start === 1 ? undefined : l.start}>{items}</ol> : <ul key={key}>{items}</ul>;
}

/** One block of an answer. It is drawn again only when its own source changes: while an answer came in, each of its (at
 * most) 20 updates a second drew every block of all 40 messages again (review 31). */
const Block = memo(({ draw, live }: { src: string; peek: boolean; pics: boolean; live: boolean; draw: (live: boolean) => ReactNode }) => <>{draw(live)}</>,
  (a, b) => a.src === b.src && a.peek === b.peek && a.pics === b.pics && a.live === b.live);

// a last line that is only the start of a mark, while the answer is written: "-", "1.", "- [", "##", "``", "|". It is held
// until more of it says what it is (it was drawn as text, then as a list, a heading, a rule)
const HELD = /^\s*(?:[-*+#>_=~|`$\\[]+|\d{1,3}[.)]?|(?:[-*+]|\d{1,3}[.)])\s+(?:\[[ xX]?\]?|[*_`~]+)|>[\s>]*[-*+#`]+)\s*$/;
// and a picture alone on its line, until its address is whole
const HELD_PICTURE = /^\s*!(?:\[[^\]\n]*(?:\](?:\([^\n]*)?)?)?$/;

/** The blocks of a text. `pics`: pictures can be shown. `live`: its end is still being written. `depth`: how many quotes it
 * is in. */
function blocks(text: string, peek: boolean, pics: boolean, live: boolean, depth = 0): ReactNode {
  const out: { src: string; draw: (live: boolean) => ReactNode; pics?: Shown[] }[] = [];
  const lines = text.split("\n"), end = lines.length;
  let para: string[] = [], list: List | null = null, quote: string[] = [], from = 0, blank = false;
  const push = (to: number, draw: (live: boolean) => ReactNode) => { out.push({ src: lines.slice(from, to).join("\n"), draw }); from = to; };
  const words = (t: string, live: boolean) => inline(live ? closed(t) : t, peek);
  // a paragraph or a quote is read whole, its newlines line breaks (inline() keeps a mark that runs over one)
  const flush = (to: number) => {
    if (para.length) { const t = para.join("\n"); push(to, (live) => <p>{words(t, live)}</p>); }
    if (list) { const l = list; push(to, (live) => drawList(l, 0, peek, pics, live)); }
    // a quote's own lists, code and headings are read as an answer's are; "[!NOTE]" (GitHub's) is its title
    if (quote.length) {
      const t = quote.join("\n").replace(/^\[!([A-Z])([A-Z]+)\][ \t]*$/m, (_, a: string, b: string) => `**${a}${b.toLowerCase()}**`);
      push(to, (live) => <blockquote>{depth < 8 ? blocks(t, peek, pics, live, depth + 1) : words(t, live)}</blockquote>);
    }
    para = []; list = null; quote = []; from = to;
  };
  // the list under an item, when it is the last thing in it
  const under = (l: List) => { const last = l.items.at(-1)?.at(-1); return typeof last === "object" ? last : null; };
  // the deepest list an item at this indent belongs to: a deeper indent opens a list under the last item
  const place = (indent: number, ordered: boolean, start: number): List => {
    let l = list!;
    for (;;) {
      const last = l.items.at(-1), sub = under(l);
      if (indent <= l.indent + 1 || !last) return l;
      if (!sub || indent < sub.indent) { if (sub) return sub; const made: List = { ordered, start, indent, items: [] }; last.push(made); return made; }
      l = sub;
    }
  };
  for (let i = 0; i < end; i++) {
    const line = lines[i];
    if (live && i === end - 1 && (HELD.test(line) || (pics && HELD_PICTURE.test(line) && !pictured(line)))) break;
    // Support 3+ backtick or tilde fences (```` or ~~~) so markdown examples with nested ``` don't close early (review 25,
    // P4). A line with more backticks after them is a code word in a paragraph ("```x```").
    const fence = /^(\s*)(`{3,}(?!.*`)|~{3,})(.*)$/.exec(line);
    if (fence) {
      flush(i);
      if (live && i === end - 1) break; // its language is still being written
      const lang = fence[3].trim().split(/\s/)[0] ?? "", body: string[] = [], closes = new RegExp(`^\\s*${fence[2][0]}{${fence[2].length},}\\s*$`);
      // code fenced inside a list's item: the item's indentation is not the code's
      const inset = new RegExp(`^\\s{0,${fence[1].length}}`);
      while (++i < end && !closes.test(lines[i])) body.push(lines[i].replace(inset, ""));
      // while it is written: no empty line below the last one, nor the first backticks of its end
      if (live && i >= end && /^\s*[`~]*$/.test(body.at(-1) ?? "x")) body.pop();
      const open = live && i >= end;
      push(Math.min(i + 1, end), () => (/^mermaid$/i.test(lang) ? <Diagram source={body.join("\n")} live={open} /> : <CodeBlock lang={lang} lines={body} />));
      continue;
    }
    // a display formula: $$…$$ or \[…\] alone, on one line or several, and only once it is closed: "$$x$$ and more" is a
    // line with a formula in it, and an unclosed $$ stays text (it swallowed the rest of the answer)
    const opens = line.trim().startsWith("$$") ? "$$" : line.trim().startsWith("\\[") ? "\\]" : null;
    const first = opens ? line.trim().slice(2) : "", at = opens ? first.indexOf(opens) : -1;
    const stop = !opens ? -1 : at >= 0 ? (first.slice(at + 2).trim() ? -1 : i) : lines.findIndex((l, j) => j > i && l.trimEnd().endsWith(opens));
    if (opens && stop >= 0) {
      flush(i);
      const body = [first, ...lines.slice(i + 1, stop + 1)].join("\n").trimEnd();
      i = stop;
      push(i + 1, () => <div className="math-block">{math(body.slice(0, body.lastIndexOf(opens)), true)}</div>);
      continue;
    }
    // (one still being written waits for its end, unless an empty line says it is none)
    if (live && opens && at < 0 && !lines.slice(i, -1).some((l) => !l.trim())) break;
    // a table: a row of cells, then a |---|:--:|--:| line that also says how each column aligns (while it is written, a last
    // line that begins as a row is its header already)
    const next = lines[i + 1];
    if (line.trim().startsWith("|") && (/^\s*\|?\s*:?-{2,}/.test(next ?? "") || (live && (i === end - 1 || (i === end - 2 && /^[\s|:-]*$/.test(next)))))) {
      flush(i);
      const align = cells(next ?? "").map((c) => (c.endsWith(":") ? (c.startsWith(":") ? "c" : "r") : "l")).join(""), rows: string[] = [];
      i += 1;
      while (i + 1 < end && lines[i + 1].trim().startsWith("|") && !(live && i + 2 === end && HELD.test(lines[i + 1]))) rows.push(lines[++i]);
      const heads = (live: boolean) => cells(line).map((c, j, all) => <span key={j} style={{ whiteSpace: short(c) }}>{inline(live && !rows.length && j === all.length - 1 ? closed(c) : c, null)}</span>);
      push(Math.min(i + 1, end), (live) => (
        <AnswerTable text={[line, ...rows].join("\n")} n={rows.length} live={live} aligns={align} read={() => [line, ...rows].map((r) => cells(r).map(plain))} heads={heads(live)}
          row={(k) => <Row key={k} row={rows[k]} align={align} peek={peek} pics={pics} live={live && k === rows.length - 1} />} />
      ));
      continue;
    }
    const h = line.match(/^ {0,3}(#{1,6})\s+(.*?)(?:\s+#+)?\s*$/), item = line.match(/^(\s*)(?:([-*+])|(\d+)[.)])\s+(.*)/), q = line.match(/^\s*>\s?(.*)/);
    if (!line.trim()) { if (list && /^\s+\S/.test(lines[i + 1] ?? "")) { blank = true; continue; } flush(i); }
    // a paragraph's line with === or --- right under it is a heading (setext): # and ## again, not a rule
    else if (para.length && /^ {0,3}(=+|-{2,})\s*$/.test(line)) {
      const title = para.join(" "), Tag = line.trim()[0] === "=" ? "h2" : "h3";
      para = [];
      push(i + 1, (live) => <Tag>{words(title, live)}</Tag>);
    }
    // a rule: ---, *** or ___ alone on a line (before a list item: "* * *" is one too)
    else if (/^ {0,3}([-*_])(?:\s*\1){2,}\s*$/.test(line)) { flush(i); push(i + 1, () => <hr />); }
    else if (h) {
      // a heading reads as one: # and ## as section titles, the rest as a bold lead-in (until desktop 0.1.74 every heading
      // was a bold paragraph)
      flush(i);
      const Tag = h[1].length === 1 ? "h2" : h[1].length === 2 ? "h3" : "h4";
      push(i + 1, (live) => <Tag>{words(h[2], live)}</Tag>);
    }
    else if (q) { if (para.length || list) flush(i); quote.push(q[1]); }
    else if (item) {
      const indent = item[1].length, ordered = !!item[3], start = ordered ? Number(item[3]) : 1;
      if (para.length || quote.length || (list && indent <= list.indent + 1 && list.ordered !== ordered)) flush(i);
      if (!list) list = { ordered, start, indent, items: [] };
      place(indent, ordered, start).items.push([item[4]]);
    }
    else if (list && /^\s+/.test(line)) {
      // more of an item: after an empty line a paragraph of its own, of the item it is indented to
      let l: List = list, sub = under(l);
      while (sub && (!blank || line.search(/\S/) > sub.indent)) { l = sub; sub = under(l); }
      const it = l.items.at(-1)!;
      if (blank || typeof it.at(-1) !== "string") it.push(line.trim());
      else it[it.length - 1] += ` ${line.trim()}`;
    }
    else {
      if (list || quote.length) flush(i);
      const seen = pics ? pictured(line, live && i === end - 1) : null, last = out.at(-1);
      if (!seen) para.push(line.trim());
      // a line's pictures stand right under it, and with the ones just before when it is nothing else (a row of them)
      else if (!seen.words && !para.length && last?.pics) { last.pics.push(...seen.pics); last.src += `\n${line}`; from = i + 1; }
      else {
        if (seen.words) para.push(seen.words);
        const t = para.join("\n"), all = seen.pics;
        para = [];
        push(i + 1, (live) => <>{t && <p>{words(t, live)}</p>}<Showing list={all} canPeek={peek} /></>);
        out.at(-1)!.pics = all;
      }
    }
    blank = false;
  }
  flush(end);
  return out.map((b, i) => <Block key={i} src={b.src} peek={peek} pics={pics} live={live && i === out.length - 1} draw={b.draw} />);
}

/** A model's words. `live`: they are still being written, so what is open at their end is drawn as it will read closed. */
export const Markdown = memo(({ text, live = false }: { text: string; live?: boolean }) => <>{blocks(text, useContext(MarkdownPeekCtx), !!useContext(PicturesCtx), live)}</>);

/** A check that the parser keeps its shapes: `npx tsx -e 'import("./src/lib/markdown.tsx").then(m => m.demo())'`. */
export async function demo() {
  const { renderToStaticMarkup } = await import("react-dom/server");
  const html = renderToStaticMarkup(<Markdown text={"## Why\n\nFix `add` *now*:\n\n1. first\n\n```py\nreturn a + b # sum\n\nx = \"s\"\n```\n\n2. second\n   - nested\n   - **two**\n3. third\n\n> quoted\n\n| a | b |\n|---|--:|\n| 1 | [docs](https://example.com) |\n\nsee https://tazuna.dev."} />);
  if (!renderToStaticMarkup(<Markdown text="**`a.ts` lines 1-2:** fix" />).includes("<strong><code>a.ts</code> lines 1-2:</strong>")) throw new Error("markdown: code in bold");
  { const h = renderToStaticMarkup(<Markdown text="yarn `#92c7ec` and `#fff`, not `#zzz`" />);
    if (!h.includes("background:#92c7ec") || !h.includes("background:#fff") || h.includes("background:#zzz")) throw new Error(`markdown: colour swatches ${h}`); }
  if (/<img|!\[/.test(renderToStaticMarkup(<Markdown text="See ![the chart](out/c.png) here" />))) throw new Error("markdown: an image is its words, nothing loaded");
  // pictures where they can be shown: each under its line, the ones that follow each other together, words kept in a sentence
  const seen = (t: string, live = false) => renderToStaticMarkup(<PicturesCtx.Provider value={{ file: async () => "", web: async () => "" }}><Markdown text={t} live={live} /></PicturesCtx.Provider>);
  const pics = (h: string) => [...h.matchAll(/data-pic="([^"]*)" data-name="([^"]*)"/g)].map((m) => m.slice(1).join("|")).join(" + ");
  for (const [t, want, words] of [
    ["The page:\n\n![The list](out/a.png)\n\nAnd more.", "out/a.png|The list", "<p>The page:</p>"], ["![Before](a.png)\n![After](b.png)\n\n![Later](c.jpg)", "a.png|Before + b.png|After + c.jpg|Later", ""],
    ["![s](/Users/x/Desktop/Screenshot 2026-12-24 at 10.00 (2).png)", "/Users/x/Desktop/Screenshot 2026-12-24 at 10.00 (2).png|s", ""], ["![s](<a b.png> \"title\") ![](file:///tmp/x%20y.svg)", "a b.png|s + file:///tmp/x%20y.svg|x%20y.svg", ""],
    ["This is it: ![the phone](p.png)", "p.png|the phone", "<p>This is it:</p>"], ["As ![the phone](p.png) shows, it fits.", "p.png|the phone", "<p>As the phone shows, it fits.</p>"], ["- one: ![x](1.png)\n- two", "1.png|x", "<li>one:<div"],
    ["> ![in a quote](q.webp)", "q.webp|in a quote", ""], ["| Before | After |\n|---|---|\n| ![old](a.png) | ![new](b.png) |", "a.png|old + b.png|new", ""], ["Not `![a](b.png)`, nor ![a](b.pdf)", "", "<code>![a](b.png)</code>"],
  ] as const) { const h = seen(t); if (pics(h) !== want || !h.includes(words)) throw new Error(`markdown: pictures of ${JSON.stringify(t)}: ${pics(h)}\n${h}`); }
  // sounds: a player where the answer names one, those that follow each other on one card; a link that is all of its line too
  const heard = (h: string) => [h.split('<figure class="tz-sounds">').length - 1, [...h.matchAll(/data-sound="([^"]*)" class="tz-sound (small)?"/g)].map((m) => m[1] + (m[2] ? " small" : "")).join(" + ")].join(": ");
  for (const [t, want, words] of [
    ["The theme:\n\n![Forest, slow](out/forest theme (2).mp3)\n\nAnd more.", "1: out/forest theme (2).mp3", "<p>The theme:</p>"], ["[forest.wav](out/forest.wav)", "1: out/forest.wav", ""], ["**[`jump.m4a`](file:///tmp/a%20b/jump.m4a)**", "1: file:///tmp/a%20b/jump.m4a", ""],
    ["![Jump](a.wav)\n![Coin](b.ogg)\n\n![](c.flac)", "1: a.wav + b.ogg + c.flac", ">c.flac</span>"], ["- ![Jump](a.wav)\n- [coin](b.mp3)", "1: a.wav + b.mp3", ""], ["- ![Jump](a.wav)\n- then more", "1: a.wav", "<li>then more</li>"],
    ["- Jump: ![when it leaves the ground](a.wav)\n- Coin: ![Coin](b.wav)", "2: a.wav + b.wav", "<li>Jump:<figure"], ["| Sound | |\n|---|---|\n| Jump | ![Jump](a.wav) |\n| Coin | [b.wav](b.wav) |", "0: a.wav small", "b.wav"],
    ["It is in [forest.wav](out/forest.wav), 26 s.", "0: ", "forest.wav"], ["![On the web](https://example.com/a.mp3)", "0: ", 'href="https://example.com/a.mp3"'], ["[x](https://example.com/a.mp3)", "0: ", "href="], ["[x](../a.wav)", "0: ", "[x](../a.wav)"], ["`out/a.wav`", "0: ", "<code>out/a.wav</code>"],
  ] as const) { const h = seen(t); if (heard(h) !== want || !h.includes(words) || h.includes("data-pic")) throw new Error(`markdown: sounds of ${JSON.stringify(t)}: ${heard(h)}\n${h}`); }
  { const h = seen("![Shot](a.png)\n![Theme](b.wav)\n![Shot](c.png)"); if (!/data-pic="a\.png"[^]*data-sound="b\.wav"[^]*data-pic="c\.png"/.test(h)) throw new Error(`markdown: a sound between pictures ${h}`); }
  // (a link with more to come is not yet a player: it would be words again)
  if (heard(seen("[a.wav](a.wav)", true)) !== "0: " || heard(seen("[a.wav](a.wav)\n", true)) !== "1: a.wav" || heard(seen("- [a.wav](a.wav)", true)) !== "0: " || heard(seen("![a](a.wav)", true)) !== "1: a.wav") throw new Error("markdown: a sound while written");
  if (/data-sound|!\[/.test(renderToStaticMarkup(<Markdown text="![Theme](a.wav)" />))) throw new Error("markdown: a sound is its words where nothing can be shown");
  { const h = seen("![Sketch](https://example.com/s.png)"); // on the web: its address and a button, nothing loaded
    if (/<img|data-pic/.test(h) || !h.includes("https://example.com/s.png") || !h.includes("Load picture")) throw new Error(`markdown: a picture on the web ${h}`); }
  if (renderToStaticMarkup(<Markdown text="[![build](https://ci.dev/b.svg)](https://ci.dev)" />) !== '<p><a href="https://ci.dev" title="https://ci.dev">build</a></p>') throw new Error("markdown: a badge is its words, linked");
  for (const t of ["One:\n\n![The list of it](out/a b.png)\n\nend", "Here: ![x y](https://a.b/c.png) and on", "Heard:\n\n![The theme](out/a b.mp3)\n\nend"]) for (let n = 1; n <= t.length; n++) {
    const h = seen(t.slice(0, n), true).replace(/<span class="(?:block font-mono|tz-sound-file)[^]*?<\/span>/g, "").replace(/<[^>]*>/g, "");
    if (/[![\]()]|https|\.(?:png|mp3)/.test(h)) throw new Error(`markdown: ${JSON.stringify(t.slice(0, n))} shows ${JSON.stringify(h)} while written`);
  }
  if (plain("**`a|b`** [docs](x.md) ~~1~~ &lt;2 H<sub>2</sub>O[^1] ![pic](p.png) $x$") !== "a|b docs 1 <2 H2O pic $x$") throw new Error(`markdown: plain ${plain("**`a|b`** [docs](x.md) ~~1~~ &lt;2 H<sub>2</sub>O[^1] ![pic](p.png) $x$")}`);
  { const t = "| Case | Time |\n|---|--:|\n| a | 12 ms |\n| b | 9 ms |", h = renderToStaticMarkup(<Markdown text={t} />), w = renderToStaticMarkup(<Markdown text={t} live />); // while written it only reads
    if (!h.includes(">Chart</span>") || !h.includes("Copy as CSV") || !h.includes('title="Sort by Time"') || w.includes("Chart") || w.includes("Copy") || w.includes("Sort by")) throw new Error(`markdown: a table's own row ${h}`);
    if (renderToStaticMarkup(<Markdown text={"| A | B |\n|---|---|\n| x | y |\n| z | w |"} />).includes("Chart")) throw new Error("markdown: no chart of words"); }
  { const t = "```mermaid\nflowchart LR\n  A --> B\n```", h = renderToStaticMarkup(<Markdown text={t} />), w = renderToStaticMarkup(<Markdown text={t.slice(0, -4)} live />);
    if (!h.includes(">Diagram</button>") || !h.includes("Copy source") || w.includes("Diagram") || !w.includes("A --&gt; B")) throw new Error(`markdown: a diagram ${h}\n${w}`); }
  if (!renderToStaticMarkup(<Markdown text="total $T = \\sum_i t_i$, and \\(x^2\\)" />).includes("<math")) throw new Error("markdown: inline TeX");
  if (renderToStaticMarkup(<Markdown text="it costs $5 and $10 a month" />).includes("<math")) throw new Error("markdown: money is not math");
  if (!renderToStaticMarkup(<Markdown text={"$$\n\\frac{a}{b}\n$$"} />).includes('display="block"')) throw new Error("markdown: display TeX");
  // design review 12: struck text, rules, task items, line breaks, TeX by pandoc's rule, $$…$$ after $…$, table cells
  const md = (t: string) => renderToStaticMarkup(<Markdown text={t} />);
  // links to files: the project's open the preview, a page, PDF or picture opens in its app, and outside a project (or
  // with nothing to open it) the words and the path show, never the link's markdown (2026-12-17)
  const project = (t: string) => renderToStaticMarkup(<MarkdownPeekCtx.Provider value={true}><Markdown text={t} /></MarkdownPeekCtx.Provider>);
  const report = "[View the generated PC benchmark report →](docs/PC-BENCHMARKS.md)";
  const links = project(`${report}\n\n| Chart | Metrics |\n|---|---|\n| [Idle resource usage](docs/img/pc-idle-light.svg) | Idle RAM |`);
  if (!links.includes('title="Peek docs/PC-BENCHMARKS.md">View the generated PC benchmark report →</button>') ||
      !links.includes('title="Peek docs/img/pc-idle-light.svg">Idle resource usage</button></td>') || links.includes("href=")) throw new Error(`markdown: project links ${links}`);
  if (md(report).includes("<button") || !md(report).includes("View the generated PC benchmark report → (<code>docs/PC-BENCHMARKS.md</code>)")) throw new Error(`markdown: no dead links outside a project ${md(report)}`);
  const mixed = project("[**read**](README.md) [`src/main.rs`](./src/main.rs#L15) [https://example.com](https://example.com)");
  if (!mixed.includes('title="Peek README.md"><strong>read</strong></button>') || !mixed.includes('title="Peek src/main.rs"><code>src/main.rs</code></button>') || (mixed.match(/<a /g) ?? []).length !== 1) throw new Error(`markdown: link labels ${mixed}`);
  const preview = "[Open the updated preview](file:///private/tmp/tz%20show/preview.html) — or refresh";
  if (!project(preview).includes('title="Open /private/tmp/tz show/preview.html">Open the updated preview</button> — or refresh')) throw new Error(`markdown: a page opens in its app ${project(preview)}`);
  if (!md(preview).includes("Open the updated preview (<code>/private/tmp/tz show/preview.html</code>)")) throw new Error(`markdown: a page outside the app ${md(preview)}`);
  for (const [t, title] of [["[the lib](/Users/me/app/src/lib.rs:42)", "Peek /Users/me/app/src/lib.rs"], ["[chart](out/c.PNG)", "Open out/c.PNG"],
    ["[spec](file:///C:/work/spec.pdf)", "Open C:/work/spec.pdf"], ["[x](src/a.rs#L10-L20)", "Peek src/a.rs"]]) {
    if (!project(t).includes(`title="${title}"`)) throw new Error(`markdown: ${t} ${project(t)}`);
  }
  for (const path of ["../outside.md", "a/../../outside.md", "//example.com/x.md", "file://host/a.md", "javascript:alert(1)", "data:text/plain,a.md", "mailto:a@b.md", "j"]) {
    const h = project(`[bad](${path})`);
    if (/<button|<a /.test(h) || !h.includes(`[bad](${path})`)) throw new Error(`markdown: unexpected link to ${path} ${h}`);
  }
  for (const path of ["docs/", "https://example.com/", "file:///tmp/"]) {
    const partial = `[still streaming](${path}${"long".repeat(100)}.md`;
    if (!project(partial).includes("[still streaming](")) throw new Error("markdown: unfinished link");
  }
  const cases: [string, (h: string) => boolean][] = [
    ["and ~~struck~~ text", (h) => h.includes("<del>struck</del>")],
    ["a\n\n---\n\nb\n\n* * *", (h) => (h.match(/<hr\/>/g) ?? []).length === 2 && !h.includes("<li")],
    ["- [x] done item\n- [ ] open item", (h) => h.includes('class="task"') && h.includes('aria-label="done"') && h.includes('aria-label="to do"') && !h.includes("<input") && !h.includes("[x]")],
    ["> An old silent pond\n> a frog jumps into the pond\n> splash! silence again", (h) => (h.match(/<br\/>/g) ?? []).length === 2],
    ["one\ntwo", (h) => h.includes("<p>one<br/>two</p>")],
    ["roughly $O(k)$ for $k$ captured", (h) => (h.match(/<math/g) ?? []).length === 2 && !h.includes("$")],
    ["That costs $5 per month, or $12 with support.", (h) => !h.includes("<math") && h.includes("$5 per month, or $12")],
    ["$20,000 and $30,000, or US$5-$10", (h) => !h.includes("<math")],
    ["the lookup is $O(1)$: $$t_{lookup} = \\Theta(1)$$", (h) => h.includes('displaystyle="true"') && !h.includes("$")],
    // the independent review of design review 12: setext headings, marks over a line's end, code before math, $ before a
    // letter, an unclosed $$, struck text with spaces inside
    ["Title\n===\n\nSub\n---\n\ntext\n\n---", (h) => h.includes("<h2>Title</h2>") && h.includes("<h3>Sub</h3>") && h.includes("<hr/>")],
    ["a **very\nimportant** [link\ntext](https://example.com) end", (h) => h.includes("<strong>very<br/>important</strong>") && h.includes('href="https://example.com"')],
    ["run `echo $x$` and echo $HOME/$USER", (h) => !h.includes("<math") && h.includes("<code>echo $x$</code>")],
    ["$$x\nand the rest of the answer\n\nmore", (h) => !h.includes("<math") && h.includes("the rest of the answer") && h.includes("<p>more</p>")],
    ["$$x$$ and more", (h) => h.includes('displaystyle="true"') && h.includes("and more")],
    ["~~ a ~~ and ~~b~~", (h) => h.includes("~~ a ~~") && h.includes("<del>b</del>")],
    ["| File | Lines |\n|---|--:|\n| `a/very/long/path/that/keeps/going/src/components/SomethingVeryLong.tsx` | +2 −1 |", (h) => h.includes('white-space:nowrap">+2 −1') && !h.includes('nowrap"><code')],
    // review 23 (D3): fenced blocks respect their language, links render inline code, balanced parens in URLs stay intact
    ["See [`calc.py`](https://example.com) and https://en.wikipedia.org/wiki/Rust_(lang).", (h) => h.includes('><code>calc.py</code></a>') && h.includes('href="https://en.wikipedia.org/wiki/Rust_(lang)"')],
    ["```sql\nSELECT id FROM users WHERE active = true;\n```", (h) => h.includes('tok-keyword">SELECT') && h.includes('tok-keyword">FROM') && h.includes('tok-keyword">WHERE')],
    ["```md\n# Title\nUse for in if\n```", (h) => !h.includes("tok-comment") && !h.includes("tok-keyword")],
    // review 31 (D3): marks inside marks, the tags and entities answers use, blocks inside quotes and list items
    ["**2 * 3 = 6** and ***both*** and **bold `code * x`**", (h) => h.includes("<strong>2 * 3 = 6</strong>") && h.includes("<strong><em>both</em></strong>") && h.includes("<strong>bold <code>code * x</code></strong>")],
    ["an _em_ word, snake_case_name and __init__", (h) => h.includes("<em>em</em>") && h.includes("snake_case_name and __init__")],
    ["a<br>b, <kbd>Esc</kbd>, H<sub>2</sub>O, x<sup>2</sup>, a &lt; b[^1] <script>x</script>", (h) => h.includes("a<br/>b, <kbd>Esc</kbd>, H<sub>2</sub>O, x<sup>2</sup>, a &lt; b<sup>1</sup> &lt;script&gt;")],
    ["``a ` b`` and ```x```", (h) => h.includes("<code>a ` b</code> and <code>x</code>") && !h.includes("<pre")],
    ["> [!NOTE]\n> - one\n>   - two\n>\n> ```sh\n> ls\n> ```\n> > deeper", (h) => h.includes("<blockquote><p><strong>Note</strong></p><ul><li>one<ul><li>two</li></ul></li></ul><div") && h.includes("<blockquote><p>deeper</p></blockquote></blockquote>")],
    ["1. one\n\n   more of one\n   and on\n   - sub\n\n   last of one\n2. two", (h) => h.includes("<ol><li><p>one</p><p>more of one and on</p><ul><li>sub</li></ul><p>last of one</p></li><li>two</li></ol>")],
    ["- run\n\n  ```py\n  if x:\n      y()\n  ```\n- then", (h) => h.includes("\n</span><span>    y()\n")],
  ];
  for (const [t, ok] of cases) if (!ok(md(t))) throw new Error(`markdown: ${JSON.stringify(t)}\n${md(t)}`);
  // while it is written: no mark shows before what it marks, at any point; finished, the text is what it says
  const live = (t: string) => renderToStaticMarkup(<Markdown text={t} live />);
  for (const t of ["Here is **something `with code` in it** and ~~struck~~ or *that* one.", "See [the `calc.py` page](https://example.com/a_b/c.html) for more.", "So $O(n \\log n)$, \\(x_i\\) and $$a^2$$ in all.",
    "Three:\n- **first** one\n- [x] done\n1. one", "## A title\n\n> **Note**\n> - one\n\n---\n\nend", "| File | Lines |\n|---|--:|\n| `a.ts` | **two** |\n\nend", "$$\n\\frac{a}{b}\n$$\n\nend", "```ts\nlet a\n```\n\nend"]) {
    for (let n = 1; n <= t.length; n++) {
      const seen = live(t.slice(0, n)).replace(/<[^>]*>/g, "");
      if (/[*~$|#\]\\`]|https|&gt;|--|^- |\[/.test(seen)) throw new Error(`markdown: ${JSON.stringify(t.slice(0, n))} shows ${JSON.stringify(seen)} while written`);
    }
    if (live(`${t}\n\nx`) !== md(`${t}\n\nx`)) throw new Error(`markdown: ${JSON.stringify(t)} reads otherwise once written`);
  }
  for (const [t, want] of [["it costs $5", "it costs $5"], ["set $HOME_DIR to the place you", "set $HOME_DIR to the place you"], ["2 * 3", "2 * 3"], ["all *.tsx files", "all *.tsx files"], ["a ** b", "a ** b"], ["f(a_b", "f(a_b"], ["see `a[0` or", "see `a[0` or"]])
    if (closed(t) !== want) throw new Error(`markdown: ${JSON.stringify(t)} closed as ${JSON.stringify(closed(t))}`);
  // marks left open over a long text are read once, not every way
  for (const t of ["**a `b` ", "***a ", "*a ", "_a_b ", "``a ` ", "[a `b` ", "<kbd>a ", "> ", "**a *b "]) {
    const t0 = performance.now(), long = t + "word `x` * y_z **".repeat(3) + t.repeat(1500);
    md(long); live(long);
    if (performance.now() - t0 > 1500) throw new Error(`markdown: ${JSON.stringify(t)} left open took ${Math.round(performance.now() - t0)} ms`);
  }
  // a link streaming in, its ")" not yet there: the window froze on one (2026-12-12); 40 more characters took ~2^40 steps
  { const t0 = performance.now(), h = md(`Sources:\n- [Tweet](https://x.com/someone/status/${"2131502215454212426".repeat(4)}`);
    if (performance.now() - t0 > 200 || !h.includes("[Tweet](")) throw new Error(`markdown: an unclosed link took ${Math.round(performance.now() - t0)} ms`); }
  // a step's code by its file's language: each its own comment marks, SQL's keywords in any case, markdown plain
  const hl = (line: string, lang: string) => renderToStaticMarkup(<>{code(line, 0, false, lang)}</>);
  const marks: [string, string, boolean][] = [["x = 1  # note", "py", true], ["see https://a.b // no", "py", false], ["echo ${#arr[@]}", "sh", false], ["key: v # why", "yaml", true],
    [" * the doc line", "ts", true], ["this.#count++", "ts", false], ["a /* b */ c", "css", true], ["// not css", "css", false], ["SELECT a -- the id", "sql", true], ["# Title", "md", false],
    // review of review 14: a URL with no scheme, a product's next line, the end of a block
    ["  background: url(//cdn.example.com/a.png);", "scss", false], ["a: url(http://x.y/z); // why", "scss", true], ["    * factor;", "ts", false], [" */", "ts", true], ["see http://x.y", "ts", false]];
  for (const [line, lang, comment] of marks) if (hl(line, lang).includes("tok-comment") !== comment) throw new Error(`markdown: ${lang} ${JSON.stringify(line)}: ${hl(line, lang)}`);
  if (hl("name: Build and test", "yaml").includes("tok-keyword") || !hl("on: true", "yaml").includes('tok-keyword">true') || hl("<p>for this</p>", "html").includes("tok-keyword")) throw new Error("markdown: keywords in data");
  if (!hl("select id from t", "sql").includes('tok-keyword">select') || !hl("readonly x: string", "ts").includes('tok-keyword">readonly') || renderToStaticMarkup(<>{code("it is done and not or", 0)}</>).includes("tok-keyword")) throw new Error("markdown: keywords by language");
  for (const want of ["<h3>Why</h3>", "<em>now</em>", '<ol start="2"><li>second<ul><li>nested</li><li><strong>two</strong></li></ul></li><li>third</li></ol>',
    '<div class="code-head"><span title="py">py</span>', "<pre ", "Wrap long lines", "<blockquote>", 'style="text-align:right"', 'href="https://example.com"', 'href="https://tazuna.dev"',
    "tok-comment", "tok-string", "tok-keyword"]) {
    if (!html.includes(want)) throw new Error(`markdown: missing ${want}\n${html}`);
  }
  console.log("markdown ok");
}
