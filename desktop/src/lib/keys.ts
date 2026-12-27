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
  if (e.shiftKey) return { g: "review", b: "browser" }[k] ?? null;
  return { w: "close", b: "sidebar", j: "terminal", "\\": "panel", pagedown: "next", pageup: "previous" }[k] ?? null;
}

// The quick-chat shortcut from anywhere (Settings), kept as the shell reads it: "Alt+Space", "Shift+Cmd+K".
const MODS: [RegExp, string, string][] = [[/^(?:ctrl|control)$/i, "⌃", "Ctrl"], [/^(?:alt|option)$/i, "⌥", "Alt"], [/^shift$/i, "⇧", "Shift"], [/^(?:cmd|command|super|cmdorctrl|commandorcontrol)$/i, "⌘", "Win"]];
const NAMES: Record<string, string> = { ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Backquote: "`", Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]", Backslash: "\\", Semicolon: ";", Quote: "'", Comma: ",", Period: ".", Slash: "/", PageUp: "Page Up", PageDown: "Page Down" };
/** It as this system writes one: "⌥Space" on a Mac (it stood there as "Alt+Space", review 55), "Ctrl+Alt+Space" elsewhere. */
export function chordSaid(chord: string, mac: boolean): string {
  const parts = chord.trim().split("+").map((p) => p.trim()).filter(Boolean), held = MODS.flatMap(([is, sign, word]) => (parts.some((p) => is.test(p)) ? [mac ? sign : !mac && parts.some((p) => /orc/i.test(p)) && word === "Win" ? "Ctrl" : word] : []));
  const key = parts.filter((p) => !MODS.some(([is]) => is.test(p))).map((p) => { const k = p.replace(/^(?:Key|Digit)(?=.$)/, ""); return NAMES[k] ?? (k.length === 1 ? k.toUpperCase() : k); });
  return [...held, ...key].join(mac ? "" : "+");
}
/** What a press asks for: the keys held and, once one is pressed with them, the key by its place (as the shell takes it). */
export function chordOf(e: Pick<KeyboardEvent, "key" | "code" | "metaKey" | "ctrlKey" | "shiftKey" | "altKey">, mac: boolean): { chord: string; whole: boolean; why?: string } {
  const held = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && (mac ? "Cmd" : "Super")].filter((x): x is string => !!x);
  if (!e.code || /^(?:Control|Alt|AltGraph|Shift|Meta|OS|CapsLock|Fn|FnLock)$/.test(e.key)) return { chord: held.join("+"), whole: false };
  const key = e.code.replace(/^(?:Key|Digit)(?=.$)/, ""), alone = !held.some((h) => h !== "Shift") && !/^F\d+$/.test(key);
  // a letter alone, or with Shift, would be taken out of every text typed anywhere
  return { chord: [...held, key].join("+"), whole: true, why: alone ? `With ${mac ? "⌥, ⌃ or ⌘" : "Ctrl or Alt"}, please: ${chordSaid([...held, key].join("+"), mac)} alone would be taken from every app` : undefined };
}

export function demo() {
  const press = (keys: string, mac = true) => { const p = keys.split("+"), code = p.pop()!; return chordOf({ key: /^(Alt|Shift|Meta|Control)/.test(code) ? code.replace(/(Left|Right)$/, "") : code, code, metaKey: p.includes("cmd"), ctrlKey: p.includes("ctrl"), shiftKey: p.includes("shift"), altKey: p.includes("alt") }, mac); };
  const chords = [chordSaid("Alt+Space", true), chordSaid("Cmd+Shift+K", true), chordSaid("Ctrl+Alt+Space", false), chordSaid("CmdOrCtrl+KeyJ", false), chordSaid("Super+ArrowUp", false), chordSaid("F5", true), press("alt+Space").chord, press("cmd+shift+KeyK").chord, press("ctrl+Digit1", false).chord,
    String(press("alt+AltLeft").whole), press("alt+AltLeft").chord, String(!!press("KeyK").why), String(!!press("shift+KeyK").why), String(!!press("F5").why), String(!!press("alt+KeyK").why)].join(" ");
  if (chords !== "⌥Space ⇧⌘K Ctrl+Alt+Space Ctrl+J Win+↑ F5 Alt+Space Shift+Cmd+K Ctrl+1 false Alt true true false false") throw new Error(`shortcut: ${chords}`);
  const at = (keys: string, menus: boolean, inTerm = false) => {
    const p = keys.split("+"), key = p.pop()!;
    return String(keyId({ key, code: { "1": "Digit1", "&": "Digit1", "`": "Backquote", "]": "BracketRight" }[key] ?? "", metaKey: p.includes("cmd"), ctrlKey: p.includes("ctrl"), shiftKey: p.includes("shift"), altKey: p.includes("alt") }, menus, inTerm));
  };
  const cases: [string, string, string][] = [
    ["a Mac: what its menu bar has is not the page's", [at("cmd+b", true), at("cmd+w", true), at("ctrl+shift+G", true), at("cmd+shift+B", true)].join(" "), "null null null null"],
    ["a Mac: the nth, the next, the terminal", [at("cmd+1", true), at("cmd+shift+]", true), at("ctrl+Tab", true), at("ctrl+shift+Tab", true), at("ctrl+`", true)].join(" "), "1 next next previous terminal"],
    ["a Mac's terminal: ⌘ is the window's there too", [at("cmd+1", true, true), at("ctrl+`", true, true), at("ctrl+w", true, true)].join(" "), "1 terminal null"],
    ["Windows and Linux", ["ctrl+1", "ctrl+w", "ctrl+b", "ctrl+j", "ctrl+\\", "ctrl+shift+G", "ctrl+shift+B", "ctrl+Tab", "ctrl+PageDown", "ctrl+PageUp"].map((k) => at(k, false)).join(" "), "1 close sidebar terminal panel review browser next next previous"],
    ["their terminal: the shell's, but for two", ["ctrl+w", "ctrl+b", "ctrl+j", "ctrl+1", "ctrl+Tab", "ctrl+`"].map((k) => at(k, false, true)).join(" "), "null null null null next terminal"],
    ["a French keyboard's first digit", at("cmd+&", true), "1"],
    ["with Alt, or none: nothing", [at("ctrl+alt+1", false), at("b", false), at("1", true)].join(" "), "null null null"],
  ];
  const bad = cases.filter(([, got, want]) => got !== want).map(([what, got, want]) => `${what}: ${got} (wanted ${want})`);
  if (bad.length) throw new Error(bad.join("\n"));
  console.log("window keys ok");
}
