/** What the window does for a key (`act`'s id): on a Mac only what its menu bar does not take first (`menus`); elsewhere the
 * same keys with Ctrl. `inTerm`: the keyboard is in the terminal, where Ctrl is the shell's but for ⌃Tab and ⌃`. */
export function keyId(e: Pick<KeyboardEvent, "key" | "code" | "metaKey" | "ctrlKey" | "shiftKey" | "altKey">, menus: boolean, inTerm: boolean): string | null {
  const k = e.key.toLowerCase();
  if (e.altKey) return null;
  if (e.ctrlKey && !e.metaKey && !e.shiftKey && (k === "`" || e.code === "Backquote")) return "terminal";
  if (e.ctrlKey && !e.metaKey && k === "tab") return e.shiftKey ? "previous" : "next";
  if (!(menus ? e.metaKey && !e.ctrlKey : (e.ctrlKey || e.metaKey)) || (inTerm && !menus)) return null;
  // (by the key's place: a French keyboard's digits are its shifted ones)
  const digit = /^[1-9]$/.test(k) && !e.shiftKey ? k : !e.shiftKey ? /^Digit([1-9])$/.exec(e.code)?.[1] : undefined;
  if (digit) return digit;
  if (e.shiftKey && (e.code === "BracketRight" || k === "]" || k === "}")) return "next";
  if (e.shiftKey && (e.code === "BracketLeft" || k === "[" || k === "{")) return "previous";
  if (menus) return null;
  if (e.shiftKey) return k === "g" ? "review" : null;
  return { w: "close", b: "sidebar", j: "terminal", "\\": "panel", pagedown: "next", pageup: "previous" }[k] ?? null;
}
export function demo() {
  const at = (keys: string, menus: boolean, inTerm = false) => {
    const p = keys.split("+"), key = p.pop()!;
    return String(keyId({ key, code: { "1": "Digit1", "&": "Digit1", "`": "Backquote", "]": "BracketRight" }[key] ?? "", metaKey: p.includes("cmd"), ctrlKey: p.includes("ctrl"), shiftKey: p.includes("shift"), altKey: p.includes("alt") }, menus, inTerm));
  };
  const cases: [string, string, string][] = [
    ["a Mac: what its menu bar has is not the page's", [at("cmd+b", true), at("cmd+w", true), at("ctrl+shift+G", true)].join(" "), "null null null"],
    ["a Mac: the nth, the next, the terminal", [at("cmd+1", true), at("cmd+shift+]", true), at("ctrl+Tab", true), at("ctrl+shift+Tab", true), at("ctrl+`", true)].join(" "), "1 next next previous terminal"],
    ["a Mac's terminal: ⌘ is the window's there too", [at("cmd+1", true, true), at("ctrl+`", true, true), at("ctrl+w", true, true)].join(" "), "1 terminal null"],
    ["Windows and Linux", ["ctrl+1", "ctrl+w", "ctrl+b", "ctrl+j", "ctrl+\\", "ctrl+shift+G", "ctrl+Tab", "ctrl+PageDown", "ctrl+PageUp"].map((k) => at(k, false)).join(" "), "1 close sidebar terminal panel review next next previous"],
    ["their terminal: the shell's, but for two", ["ctrl+w", "ctrl+b", "ctrl+j", "ctrl+1", "ctrl+Tab", "ctrl+`"].map((k) => at(k, false, true)).join(" "), "null null null null next terminal"],
    ["a French keyboard's first digit", at("cmd+&", true), "1"],
    ["with Alt, or none: nothing", [at("ctrl+alt+1", false), at("b", false), at("1", true)].join(" "), "null null null"],
  ];
  const bad = cases.filter(([, got, want]) => got !== want).map(([what, got, want]) => `${what}: ${got} (wanted ${want})`);
  if (bad.length) throw new Error(bad.join("\n"));
  console.log("window keys ok");
}
