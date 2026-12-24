// What a command prints for a terminal, read for the page: its colours as the window's own (the terminal's palette,
// components/Terminal.tsx), its other codes left out. Raw, a coloured test run read "[32m✔[39m" (review 55).

/** A run of text in one look: `color` a colour of the window, none for the box's own. */
export type Part = { text: string; color?: string; bold?: boolean; dim?: boolean; italic?: boolean; line?: "underline" | "line-through" };

const ESC = "\x1b";
// the codes: a CSI ("ESC [ … letter"), an OSC (a title or a link, up to BEL or ESC \), and the short ones
const CODE = /\x1b\[([0-9:;<=>?]*)[ -/]*([@-~])|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)?|\x1b[PX^_][^\x1b]*(?:\x1b\\)?|\x1b[ -/]*[0-~]?/g;
const COLORS = [undefined, "var(--bad)", "var(--ok)", "var(--warn)", "var(--live-ink)", "var(--code-number)", "var(--term-cyan)", undefined];

/** A line drawn over itself (a progress bar's, by a carriage return) is what stood there last. */
const settled = (text: string) => (text.includes("\r") ? text.replace(/\r+\n/g, "\n").replace(/[^\n]*\r(?=[^\n])/g, "").replace(/\r/g, "") : text);

/** The words alone. */
export const plain = (text: string) => settled(text.includes(ESC) ? text.replace(CODE, "") : text);

/** The words with their looks. */
export function parts(text: string): Part[] {
  if (!text.includes(ESC)) return [{ text: settled(text) }];
  const out: Part[] = [];
  let fg = 0, bg = 0, look: Omit<Part, "text" | "color"> = {}, at = 0;
  const put = (s: string) => {
    if (!s) return;
    // black or white on a colour (a runner's " PASS ") is that colour: the page has no such grounds
    const color = fg === -1 ? "var(--faint)" : COLORS[fg % 8 === 0 || fg % 8 === 7 ? bg || fg : fg];
    const last = out.at(-1), next = { ...look, ...(color ? { color } : {}) };
    if (last && last.color === next.color && last.bold === next.bold && last.dim === next.dim && last.italic === next.italic && last.line === next.line) last.text += s;
    else out.push({ text: s, ...next });
  };
  const src = settled(text);
  CODE.lastIndex = 0;
  for (let m = CODE.exec(src); m; m = CODE.exec(src)) {
    put(src.slice(at, m.index)); at = CODE.lastIndex;
    if (m[2] !== "m") continue;
    const n = (m[1] || "0").split(/[;:]/).map(Number);
    for (let i = 0; i < n.length; i++) {
      const c = n[i];
      if (c === 0) { fg = bg = 0; look = {}; }
      else if (c === 1) look = { ...look, bold: true };
      else if (c === 2) look = { ...look, dim: true };
      else if (c === 3) look = { ...look, italic: true };
      else if (c === 4 || c === 9) look = { ...look, line: c === 4 ? "underline" : "line-through" };
      else if (c === 22) { const { bold: _b, dim: _d, ...rest } = look; look = rest; }
      else if (c === 23) { const { italic: _, ...rest } = look; look = rest; }
      else if (c === 24 || c === 29) { const { line: _, ...rest } = look; look = rest; }
      else if (c >= 30 && c <= 37) fg = c - 30;
      else if (c === 39) fg = 0;
      else if (c === 90) fg = -1;
      else if (c > 90 && c <= 97) fg = c - 90;
      else if ((c >= 40 && c <= 47) || (c >= 100 && c <= 107)) bg = (c % 10) % 8;
      else if (c === 49) bg = 0;
      // 256 colours (its first 16 are the ones above, the rest and 24 bits are the box's own: they are made for another ground)
      else if (c === 38 || c === 48) { const k = n[i + 1] === 5 ? n[i + 2] : 0; if (c === 38) fg = k === 8 ? -1 : k < 16 ? k % 8 : 0; else bg = k < 16 ? k % 8 : 0; i += n[i + 1] === 5 ? 2 : 4; }
    }
  }
  put(src.slice(at));
  return out;
}

export function demo() {
  const say = (t: string) => parts(t).map((p) => `${p.text}${p.color ? `{${p.color.slice(6, -1)}}` : ""}${p.bold ? "!" : ""}${p.dim ? "~" : ""}${p.line ? "_" : ""}`).join("|");
  const cases: [string, string, string][] = [
    ["none", say("a\nb"), "a\nb"],
    ["a check mark", say("\x1b[32m✔\x1b[39m one \x1b[2m(3 ms)\x1b[22m"), "✔{ok}| one |(3 ms)~"],
    ["bold and back", say("\x1b[1m\x1b[31mFAIL\x1b[0m x"), "FAIL{bad}!| x"],
    ["black on green is green", say("\x1b[42m\x1b[30m PASS \x1b[0m a"), " PASS {ok}| a"],
    ["256 colours: the first are the same, the rest the box's own", say("\x1b[38;5;1mr\x1b[38;5;240mg\x1b[38;2;1;2;3mt\x1b[0m"), "r{bad}|gt"],
    ["grey", say("\x1b[90mat x\x1b[39m"), "at x{faint}"],
    ["moves, titles and links go", plain("\x1b[2K\x1b[1G\x1b]0;title\x07a\x1b]8;;http://x\x1b\\link\x1b]8;;\x1b\\\x1b(B b"), "alink b"],
    ["a bar drawn over itself", plain("10%\r50%\r100%\r\ndone\r\n"), "100%\ndone\n"],
    ["a line drawn again and left", plain("a\rb"), "b"],
    ["an odd code eats no words", plain("\x1b[m\x1b[0;1mfine\x1b["), "fine"],
    ["Windows' line ends", plain("a\r\nb\r\n"), "a\nb\n"],
  ];
  const bad = cases.filter(([, got, want]) => got !== want).map(([what, got, want]) => `${what}: ${JSON.stringify(got)} (wanted ${JSON.stringify(want)})`);
  if (bad.length) throw new Error(bad.join("\n"));
  const t0 = performance.now(), many = parts("\x1b[32m✔\x1b[39m a test that passed \x1b[2m(3 ms)\x1b[22m\n".repeat(5000)).length;
  if (performance.now() - t0 > 400) throw new Error(`5000 coloured lines took ${Math.round(performance.now() - t0)} ms`);
  console.log(`colour codes ok (${many} parts)`);
}
