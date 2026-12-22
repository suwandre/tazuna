// TeX in an answer as MathML, which the window's own engine draws (design review 10: "$T = \sum_i t_i$" stayed raw). No
// library: what answers use (review 31 went through 60 formulas; until then matrices, cases, \mathbb, \hat and more came out
// as their names). A formula with a command it does not know is shown as its source, never half drawn. React elements only,
// as the rest of the markdown. `data-tex` keeps the source, for a copy (lib/copy.ts).
import { createElement as h, type ReactNode } from "react";

const table = (s: string) => new Map(s.trim().split(/\s+/).map((x) => x.split("=") as [string, string]));
const SYM = table(`alpha=α beta=β gamma=γ delta=δ epsilon=ϵ varepsilon=ε zeta=ζ eta=η theta=θ vartheta=ϑ iota=ι kappa=κ lambda=λ mu=μ
  nu=ν xi=ξ omicron=ο pi=π varpi=ϖ rho=ρ varrho=ϱ sigma=σ varsigma=ς tau=τ upsilon=υ phi=ϕ varphi=φ chi=χ psi=ψ omega=ω Gamma=Γ
  Delta=Δ Theta=Θ Lambda=Λ Xi=Ξ Pi=Π Sigma=Σ Upsilon=Υ Phi=Φ Psi=Ψ Omega=Ω infty=∞ partial=∂ nabla=∇ ell=ℓ hbar=ℏ emptyset=∅
  varnothing=∅ aleph=ℵ Re=ℜ Im=ℑ wp=℘ imath=ı jmath=ȷ angle=∠ top=⊤ bot=⊥ degree=° square=□ Box=□ blacksquare=■ checkmark=✓
  triangle=△ dagger=† ddagger=‡ prime=′ complement=∁`);
const OP = table(`cdot=· times=× div=÷ pm=± mp=∓ le=≤ leq=≤ ge=≥ geq=≥ leqslant=⩽ geqslant=⩾ ne=≠ neq=≠ ll=≪ gg=≫ approx=≈ sim=∼
  simeq=≃ cong=≅ equiv=≡ asymp=≍ doteq=≐ triangleq=≜ coloneqq=≔ propto=∝ lesssim=≲ gtrsim=≳ prec=≺ succ=≻ preceq=⪯ succeq=⪰ in=∈
  notin=∉ ni=∋ subset=⊂ subseteq=⊆ subsetneq=⊊ nsubseteq=⊈ supset=⊃ supseteq=⊇ sqsubseteq=⊑ cup=∪ cap=∩ setminus=∖ uplus=⊎ sqcup=⊔
  sqcap=⊓ oplus=⊕ ominus=⊖ otimes=⊗ odot=⊙ oslash=⊘ bullet=∙ star=⋆ ast=∗ circ=∘ diamond=⋄ ltimes=⋉ rtimes=⋊ bowtie=⋈ to=→ gets=←
  rightarrow=→ leftarrow=← leftrightarrow=↔ Rightarrow=⇒ Leftarrow=⇐ Leftrightarrow=⇔ longrightarrow=⟶ longleftarrow=⟵
  longleftrightarrow=⟷ Longrightarrow=⟹ Longleftarrow=⟸ Longleftrightarrow=⟺ iff=⟺ implies=⟹ impliedby=⟸ mapsto=↦ longmapsto=⟼
  hookrightarrow=↪ leadsto=⇝ rightleftharpoons=⇌ uparrow=↑ downarrow=↓ updownarrow=↕ nearrow=↗ searrow=↘ ldots=… dots=… dotsc=…
  cdots=⋯ dotsb=⋯ dotsm=⋯ vdots=⋮ ddots=⋱ forall=∀ exists=∃ nexists=∄ neg=¬ lnot=¬ land=∧ wedge=∧ lor=∨ vee=∨ perp=⊥ parallel=∥
  models=⊨ vDash=⊨ vdash=⊢ dashv=⊣ therefore=∴ because=∵ lt=< gt=> colon=: sum=∑ prod=∏ coprod=∐ int=∫ iint=∬ iiint=∭ oint=∮
  bigcup=⋃ bigcap=⋂ bigoplus=⨁ bigotimes=⨂ bigvee=⋁ bigwedge=⋀ bigsqcup=⨆`);
// a bracket keeps its size unless \left or \big says otherwise (the engines stretch each to the tallest thing on its line)
const FENCE = table(`(=( )=) [=[ ]=] |=| {={ }=} /=/ lbrace={ rbrace=} lbrack=[ rbrack=] langle=⟨ rangle=⟩ lceil=⌈ rceil=⌉ lfloor=⌊ rfloor=⌋
  vert=| lvert=| rvert=| Vert=‖ lVert=‖ rVert=‖ ||=‖ backslash=\\ uparrow=↑ downarrow=↓`);
const WORDS = new Set(("log ln lg exp sin cos tan cot sec csc arcsin arccos arctan sinh cosh tanh max min sup inf lim limsup liminf arg det dim " +
  "ker deg gcd hom Pr argmax argmin").split(" "));
// what takes its limits under and over it in a display formula
const LIMITS = new Set([..."∑∏∐⋃⋂⨁⨂⋁⋀⨆", ..."max min sup inf lim limsup liminf det gcd Pr argmax argmin".split(" ")]);
const ACCENT = table("hat=^ bar=¯ vec=→ tilde=~ dot=˙ ddot=¨ check=ˇ breve=˘ acute=´ grave=` mathring=˚");
// On a Mac's own webview an accent floats high over a short letter; there the mark goes into the letter, where the Mac's math
// font seats it (other machines' fonts place it well, and may not know the mark)
const SEATS: Record<string, string> = { hat: "\u0302", bar: "\u0304", vec: "\u20d7", tilde: "\u0303", dot: "\u0307", ddot: "\u0308" };
const seated = () => typeof navigator !== "undefined" && /Mac/.test(navigator.userAgent) && !/Chrome/.test(navigator.userAgent);
const WIDE = table("widehat=^ widetilde=~ overrightarrow=→ overleftarrow=← overbrace=⏞ underbrace=⏟");
const ARROWS = table("xrightarrow=→ xleftarrow=← xRightarrow=⇒ xmapsto=↦");
const SPACE = table(",=0.17em :=0.22em ;=0.28em >=0.22em quad=1em qquad=2em enspace=0.5em thinspace=0.17em");
const SIZE = table("big=1.2em Big=1.8em bigg=2.4em Bigg=3em");
const SILENT = new Set("! displaystyle textstyle scriptstyle nonumber notag hline limits nolimits null relax left. right. bf rm it".split(" "));
/** Environments, with the brackets around them and how their columns align ("rl": right and left by turns, joined). */
const ENVS: Record<string, [string, string, string]> = { matrix: ["", "", "c"], smallmatrix: ["", "", "c"], array: ["", "", "c"], pmatrix: ["(", ")", "c"], bmatrix: ["[", "]", "c"],
  Bmatrix: ["{", "}", "c"], vmatrix: ["|", "|", "c"], Vmatrix: ["‖", "‖", "c"], cases: ["{", "", "l"], dcases: ["{", "", "l"], rcases: ["", "}", "l"], aligned: ["", "", "rl"], align: ["", "", "rl"],
  alignedat: ["", "", "rl"], alignat: ["", "", "rl"], split: ["", "", "rl"], eqnarray: ["", "", "rl"], gathered: ["", "", "c"], gather: ["", "", "c"], equation: ["", "", "c"], multline: ["", "", "c"] };

// Unicode's own alphabets, not `mathvariant`: Chromium (Windows) reads only its "normal". Where each starts (A, a, 0), and
// the letters that were there before them
const FACES: Record<string, [number, number, number, string]> = { bf: [0x1d400, 0x1d41a, 0x1d7ce, ""], bi: [0x1d468, 0x1d482, 0x1d7ce, ""], bb: [0x1d538, 0x1d552, 0x1d7d8, "CℂHℍNℕPℙQℚRℝZℤ"],
  cal: [0x1d49c, 0x1d4b6, 0, "BℬEℰFℱHℋIℐLℒMℳRℛeℯgℊoℴ"], frak: [0x1d504, 0x1d51e, 0, "CℭHℌIℑRℜZℨ"], tt: [0x1d670, 0x1d68a, 0x1d7f6, ""] };
const FACE = table("mathbf=bf textbf=bf boldsymbol=bi bm=bi pmb=bi mathbb=bb mathbbm=bb mathcal=cal mathscr=cal mathfrak=frak mathtt=tt texttt=tt mathrm=rm mathsf=rm mathit=it mathnormal=it");
const faced = (s: string, face: string) => {
  const f = FACES[face];
  return !f ? s : [...s].map((c) => {
    const held = f[3].indexOf(c), n = c.codePointAt(0)!;
    if (held >= 0 && /[A-Za-z]/.test(c)) return f[3][held + 1];
    const from = /[A-Z]/.test(c) ? f[0] + n - 65 : /[a-z]/.test(c) ? f[1] + n - 97 : /\d/.test(c) && f[2] ? f[2] + n - 48
      : face[0] === "b" && face !== "bb" && /[α-ω]/.test(c) ? (face === "bi" ? 0x1d736 : 0x1d6c2) + n - 0x3b1 : face[0] === "b" && face !== "bb" && /[Α-Ω]/.test(c) ? 0x1d6a8 + n - 0x391 : 0;
    return from ? String.fromCodePoint(from) : c;
  }).join("");
};

class Unknown extends Error {}

/** `tex` as a <math> element; `block` for a display formula, "inline" for one set in display style inside a line ($$…$$
 * in a sentence). */
export function math(tex: string, mode: boolean | "inline" = false, key?: number): ReactNode {
  try {
    const body = parse(tex);
    const drawn = h("math", { key, display: mode === true ? "block" : undefined, displaystyle: mode === "inline" ? "true" : undefined, "data-tex": tex.trim() }, body);
    // (one in a line cannot break: a wide one scrolls by itself, not the whole page)
    return mode !== true && tex.length > 60 ? h("span", { key, className: "math-wide", tabIndex: 0 }, drawn) : drawn;
  } catch (e) {
    if (!(e instanceof Unknown) && !(e instanceof RangeError)) throw e;
    return h("code", { key, className: "tex", "data-tex": tex.trim(), title: "A formula tazuna can't draw: its TeX" }, tex.trim());
  }
}

function parse(tex: string): ReactNode {
  const toks: string[] = tex.match(/\\[a-zA-Z]+\*?|\\[^]|\d+(?:\.\d+)?|\s+|[^]/gu) ?? [];
  let i = 0, face = "", n = 0, depth = 0;
  const el = (tag: string, props: Record<string, unknown> | null, ...kids: ReactNode[]) => h(tag, { key: n++, ...props }, ...kids);
  const row = (kids: ReactNode[]) => (kids.length === 1 ? kids[0] : el("mrow", null, ...kids));
  const skip = () => { while (toks[i]?.trim() === "") i++; };
  const op = (c: string, props?: Record<string, unknown>) => el("mo", props ?? null, c);
  const letter = (c: string) => el("mi", face === "rm" && [...c].length === 1 ? { mathvariant: "normal" } : null, faced(c, face));
  const until = (end: (t: string) => boolean): ReactNode[] => {
    const out: ReactNode[] = [];
    if (++depth > 60) throw new Unknown();
    while (i < toks.length && !end(toks[i])) { const a = scripted(); if (a !== null) out.push(a); }
    depth--;
    return out;
  };
  /** An argument as it is written: "{…}" without its braces, or one token. */
  const raw = (): string => {
    skip();
    if (toks[i] !== "{") return toks[i++] ?? "";
    let deep = 0, s = "";
    for (; i < toks.length; i++) { if (toks[i] === "{" && deep++ === 0) continue; if (toks[i] === "}" && --deep === 0) { i++; break; } s += toks[i]; }
    return s;
  };
  const arg = (): ReactNode => { skip(); return atom() ?? el("mrow", null); };
  const option = (): string | null => { skip(); if (toks[i] !== "[") return null; let s = ""; for (i++; i < toks.length && toks[i] !== "]"; i++) s += toks[i]; i++; return s; };
  const fence = (size?: Record<string, unknown>): ReactNode => { skip(); const t = toks[i++] ?? "", c = FENCE.get(t === "\\|" ? "||" : t.replace(/^\\/, "")); if (t !== "." && !c) throw new Unknown(); return c ? op(c, size ?? { stretchy: "true", fence: "true" }) : null; };
  /** An atom with what hangs on it: primes, _ and ^, and limits under and over where they belong. */
  const scripted = (): ReactNode => {
    const at = toks[i], name = at?.replace(/^\\/, "");
    let base = atom(), sub: ReactNode = null, sup: ReactNode = null, limits = LIMITS.has(OP.get(name) ?? name) && at !== name || /^\\(operatorname\*|(under|over)brace)$/.test(at ?? "");
    for (;;) {
      // (a space after "x" is not the end of x: "x ^2")
      let j = i; while (toks[j]?.trim() === "") j++;
      // primes beside the letter, not raised over it: as a superscript they came out small and high (the font raises them itself)
      if (toks[j] === "'") { i = j; let n = 0; while (toks[i] === "'") { n++; i++; } base = el("mrow", null, base, op("′″‴"[n - 1] ?? "′".repeat(n), { lspace: "0", rspace: "0" })); }
      else if (toks[j] === "_") { i = j + 1; sub = arg(); }
      else if (toks[j] === "^") { i = j + 1; const a = arg(); sup = sup === null ? a : row([sup, a]); }
      else if (toks[j] === "\\limits" || toks[j] === "\\nolimits") { limits = toks[j] === "\\limits"; i = j + 1; }
      else break;
    }
    if (sub === null && sup === null) return base;
    base ??= el("mrow", null);
    return sub !== null && sup !== null ? el(limits ? "munderover" : "msubsup", null, base, sub, sup) : el(sub !== null ? (limits ? "munder" : "msub") : limits ? "mover" : "msup", null, base, sub ?? sup);
  };
  /** Rows of cells up to `end`, as a table. */
  const rows = (end: (t: string) => boolean, align: string): ReactNode => {
    const all: ReactNode[][][] = [[[]]];
    while (i < toks.length && !end(toks[i])) {
      if (toks[i] === "&") { i++; all.at(-1)!.push([]); } else if (/^\\(\\|cr|newline)$/.test(toks[i])) { i++; option(); all.push([[]]); }
      else all.at(-1)!.at(-1)!.push(...until((t) => t === "&" || /^\\(\\|cr|newline)$/.test(t) || end(t)));
    }
    if (all.length > 1 && all.at(-1)!.length === 1 && !all.at(-1)![0].length) all.pop();
    if (all.length === 1 && all[0].length === 1) return row(all[0][0]);
    const side = (j: number) => (align === "rl" ? (j % 2 ? "left" : "right") : align === "l" ? "left" : "center");
    return el("mtable", { displaystyle: align === "rl" ? "true" : undefined, columnalign: all[0].map((_, j) => side(j)).join(" ") },
      ...all.map((r) => el("mtr", null, ...r.map((c, j) => el("mtd", { style: { textAlign: side(j), ...(align === "rl" ? { paddingInline: j % 2 ? "0" : j ? "2em 0" : "0" } : {}) } }, ...(align === "rl" && j % 2 ? [el("mrow", null)] : []), ...c)))));
  };
  const atom = (): ReactNode => {
    const t = toks[i++];
    if (t === undefined || !t.trim()) return null;
    if (t === "{") { const was = face, g = until((x) => x === "}"); i++; face = was; return row(g); }
    if (t === "}" || t === "&") return null;
    if (/^\d/.test(t)) return el("mn", null, faced(t, face));
    if (t === "~") return el("mspace", { width: "0.28em" });
    if (!t.startsWith("\\")) return /^\p{L}$/u.test(t) ? letter(t) : FENCE.has(t) ? op(FENCE.get(t)!, { stretchy: "false" }) : op(t === "*" ? "∗" : t === "-" ? "−" : t);
    const name = t.slice(1);
    if (SYM.has(name)) return letter(SYM.get(name)!);
    if (/^i*o?int$/.test(name) || LIMITS.has(OP.get(name) ?? "")) return op(OP.get(name)!, LIMITS.has(OP.get(name)!) ? { movablelimits: "true" } : undefined);
    if (OP.has(name)) return op(OP.get(name)!, name === "colon" ? { lspace: "0", rspace: "0.28em" } : undefined);
    if (WORDS.has(name)) return op(name.replace(/^(lim|arg)(?=\w)/, "$1\u2009"), { movablelimits: LIMITS.has(name) ? "true" : undefined, lspace: "0.1em", rspace: "0.17em" });
    if (name === "mid") return op("|", { stretchy: "false", lspace: "0.28em", rspace: "0.28em" });
    if (t === "\\|") return op("‖", { stretchy: "false" });
    if (FENCE.has(name)) return op(FENCE.get(name)!, { stretchy: "false" });
    if (SPACE.has(name) || !name.trim()) return el("mspace", { width: SPACE.get(name) ?? "0.28em" });
    if (SILENT.has(name)) return null;
    if (FACE.has(name)) { const was = face; face = FACE.get(name)!; const a = arg(); face = was; return a; }
    if (/^[dtc]?frac$/.test(name)) { const f = el("mfrac", null, arg(), arg()); return name === "dfrac" ? el("mstyle", { displaystyle: "true" }, f) : f; }
    if (/^[dt]?binom$/.test(name)) return el("mrow", null, op("("), el("mfrac", { linethickness: "0" }, arg(), arg()), op(")"));
    if (name === "sqrt") { const root = option(); return root === null ? el("msqrt", null, arg()) : el("mroot", null, arg(), parse(root)); }
    if (/^(text(rm|sf|it|normal)?|mbox|emph)$/.test(name)) return el("mtext", /it|emph/.test(name) ? { style: { fontStyle: "italic" } } : null, raw().replace(/\\([^a-zA-Z])/g, "$1").replace(/^\s|\s$/g, "\u00a0"));
    if (/^operatorname\*?$/.test(name)) return op(raw().replace(/\\[,;: ]/g, "\u2009").replace(/\\(math\w+|text)?/g, "").replace(/[{}]/g, ""), { movablelimits: "true", lspace: "0.1em", rspace: "0.17em" });
    if (SEATS[name] && !face && seated()) {
      const at = i, one = raw().trim();
      if (/^[acegm-su-z]$/.test(one)) return el("mi", null, String.fromCodePoint(0x1d44e + one.charCodeAt(0) - 97) + SEATS[name]);
      i = at;
    }
    if (ACCENT.has(name)) return el("mover", { accent: "true" }, arg(), op(ACCENT.get(name)!, { stretchy: "false" }));
    if (WIDE.has(name)) return el(name.startsWith("under") ? "munder" : "mover", { [name.startsWith("under") ? "accentunder" : "accent"]: "true" }, arg(), op(WIDE.get(name)!, { stretchy: "true" }));
    if (ARROWS.has(name)) { const under = option(), a = arg(), arrow = op(ARROWS.get(name)!, { stretchy: "true", minsize: "1.6em" }); return under === null ? el("mover", null, arrow, a) : el("munderover", null, arrow, parse(under), a); }
    if (/^(overset|stackrel|underset)$/.test(name)) { const a = arg(), b = arg(); return el(name === "underset" ? "munder" : "mover", null, b, a); }
    if (name === "left") { const a = fence(), g = until((x) => x === "\\right"); i++; const b = i <= toks.length ? fence() : null; return el("mrow", null, a, ...g, b); }
    if (name === "middle") return fence();
    { const s = /^([bB]igg?)[lrm]?$/.exec(name); if (s) { const size = SIZE.get(s[1])!; return fence({ stretchy: "true", minsize: size, maxsize: size, symmetric: "true" }); } }
    if (/^[bp]?mod$/.test(name)) return name === "pmod" ? el("mrow", null, el("mspace", { width: "0.6em" }), op("(", { stretchy: "false" }), el("mtext", null, "mod\u00a0"), arg(), op(")", { stretchy: "false" })) : op("mod", { lspace: "0.28em", rspace: "0.28em" });
    if (name === "not") { skip(); const x = toks[i++] ?? "", c = x === "=" ? "=" : OP.get(x.slice(1)); if (!c) throw new Unknown(); return op(`${c}\u0338`.normalize("NFC")); }
    if (name === "tag" || name === "tag*") return el("mrow", null, el("mspace", { width: "2em" }), el("mtext", null, `(${raw()})`));
    if (name === "color" || name === "label" || name === "hspace" || name === "vspace") { raw(); return null; }
    if (name === "textcolor") { raw(); return arg(); }
    if (name === "phantom") return el("mphantom", null, arg());
    // drawn as borders: a bar of the font's did not grow over more than a letter in Chromium
    if (/^(boxed|(over|under)line)$/.test(name)) return el("mrow", { className: `math-${name}` }, arg());
    if (name === "begin") {
      const env = raw().replace("*", ""), e = ENVS[env];
      if (!e) throw new Unknown();
      if (/^(array|alignat|alignedat)$/.test(env)) raw();
      const body = rows((x) => x === "\\end", e[2]);
      i++; raw();
      return e[0] || e[1] ? el("mrow", null, e[0] && op(e[0], { stretchy: "true", fence: "true" }), body, e[1] && op(e[1], { stretchy: "true", fence: "true" })) : body;
    }
    if (/^[%$#&_{}]$/.test(name)) return op(name, { stretchy: "false", lspace: "0", rspace: "0" });
    throw new Unknown();
  };
  // (a formula of several lines with no environment around it is one too)
  return rows(() => false, toks.includes("&") ? "rl" : "c");
}

/** A check: `npx tsx -e 'import("./src/lib/math.tsx").then(m => m.demo())'`. */
export async function demo() {
  const { renderToStaticMarkup } = await import("react-dom/server");
  const out = (t: string, b = false) => renderToStaticMarkup(<>{math(t, b)}</>);
  const cases: [string, string | RegExp][] = [
    ["T = \\sum_i t_i", /<munder><mo movablelimits="true">∑<\/mo><mi>i<\/mi><\/munder>/],
    ["\\frac{a}{b^2}", "<mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac>"],
    ["\\sqrt{x}", "<msqrt><mi>x</mi></msqrt>"], ["\\sqrt[3]{x}", "<mroot><mi>x</mi><mn>3</mn></mroot>"],
    ["\\alpha \\le 2", "<mi>α</mi><mo>≤</mo><mn>2</mn>"], ["\\text{cost of } x", "<mtext>cost of\u00a0</mtext>"],
    ["\\mathbb{R}^n", "<msup><mi>ℝ</mi><mi>n</mi></msup>"], ["\\mathcal{L}", "ℒ"], ["\\mathbf{w}", "𝐰"], ["\\boldsymbol{\\theta}", "𝜽"], ["\\hat{y}", '<mover accent="true"><mi>y</mi>'],
    ["\\int_0^1 x", /<msubsup><mo>∫/], ["f''(x)", '<mrow><mi>f</mi><mo lspace="0" rspace="0">″</mo></mrow>'], ["\\binom{n}{k}", 'linethickness="0"'],
    ["\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}", /<mo stretchy="true" fence="true">\(<\/mo><mtable.*(<mtr>.*?){2}/], ["(x)", '<mo stretchy="false">(</mo>'], ["\\left(x\\right)", '<mo stretchy="true" fence="true">(</mo>'],
    ["\\begin{aligned} a &= b \\\\ &= c \\end{aligned}", /columnalign="right left"/], ["a \\\\ b", /<mtable/], ["5\\%", "%"], ["a \\not\\in B", "∉"], ["\\left. x \\right|_0", /<msub><mrow><mi>x<\/mi>/],
    // one it does not know is its source, whole; so is one nested without end
    ["\\foo{x} + 1", /<code class="tex"[^>]*>\\foo\{x\} \+ 1<\/code>/], ["{".repeat(200), "<code"], ["\\constructor", "<code"],
  ];
  for (const [t, want] of cases) if (typeof want === "string" ? !out(t).includes(want) : !want.test(out(t))) throw new Error(`math: ${t}\n${out(t)}`);
  // one cut short anywhere (a reply still coming, or stopped) is drawn or shown, never an error
  const long = "f(x) = \\begin{cases} \\frac{x^2}{\\sqrt[3]{y}} & \\text{if } x \\in \\mathbb{R} \\\\ \\left( \\hat{a}_{i} \\right)^{2} & \\text{else} \\end{cases}";
  for (let i = 0; i <= long.length; i++) out(long.slice(0, i), true);
  console.log("math ok");
}
