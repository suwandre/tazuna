#!/usr/bin/env python3
"""The terminal's message box (review 42): the keys real terminals send, pastes, images and Vim, each as shown on screen. The
real program in a pty with a home folder of its own (`welcome.py`'s terminal): stand-ins answer for the clipboard and for the
claude CLI, so nothing of the user's is read, copied or sent.

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/writing.py [case…]     # all: about half a minute; SHOW=1 prints a failed screen
"""
import concurrent.futures, os, pathlib, re, struct, sys, time, zlib
import welcome as W
from welcome import ck, OK, BAD
E, C = "\x1b", "\x1b["
def paste(t, s, wait=.3): t.key(f"{C}200~{s}{C}201~", wait)
def term(c=90, r=20, design="zen", **k): t = W.start("--design", design, rows=r, cols=c, claude=True, **k); t.until(["for commands", "ready"], 10); time.sleep(.2); return t
def draft(t):
    """The box's rows: after `›` and before what the status says beside them, the cursor as "|"."""
    rows = t.text().split("\n"); k = max((i for i, l in enumerate(rows) if re.match(r"^[│\s]*›( |$)", l)), default=None)
    if k is None: return ""
    out = [re.split(r" {4,}(?=NORMAL|INSERT|auto|ask|plan)", l)[0] for l in rows[k:k + 6]]
    return "\n".join(x for x in (re.sub(r"^[│\s]*›( |$)|^[│ ]+", "", l).rstrip("│ ") for l in out) if "────" not in x).rstrip("\n").replace("▍", "|")
def block(t):
    """The letter under Vim's block cursor, "" without one."""
    with t.lock: return "".join(c.data for row in range(t.rows - 7, t.rows) for _, c in sorted(t.screen.buffer[row].items()) if c.reverse)
def png(w, h, pad=0):
    c = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    return b"\x89PNG\r\n\x1a\n" + c(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + c(b"IDAT", zlib.compress(b"\0" * (w * 3 + 1) * h)) + (c(b"teXt", os.urandom(pad)) if pad else b"") + c(b"IEND", b"")
def clip(t, image=None, text=None, slow=False):
    """What the clipboard holds: a stand-in osascript puts the image where tazuna's script asks, a second later when `slow`."""
    f = pathlib.Path(t.h) / "stub"; (f / "clip.png").write_bytes(image or b"")
    for n, on in (("clip.txt", text is not None), ("slow", slow)): (f / n).write_text(text or "") if on else (f / n).unlink(missing_ok=True)
    W.stand_in(f / "osascript", '#!/bin/sh\nf="${0%/*}"; p=$(echo "$2" | sed -n \'s/.*POSIX file "\\([^"]*\\)".*/\\1/p\' | head -1); [ -f "$f/slow" ] && sleep 1; [ -s "$f/clip.png" ] && cp "$f/clip.png" "$p" || : > "$p"\n')
def each(f, items, n=5):
    with concurrent.futures.ThreadPoolExecutor(n) as ex: list(ex.map(f, items))
# the box before each key: "fix the login test| now"
KEYS = [("Option+← in Terminal", E + "b", "fix the login |test now"), ("Option+→ in Terminal", E + "f", "fix the login test now|"), ("Option+D", E + "d", "fix the login test|"), ("Option+← in Ghostty", C + "1;3D", "fix the login |test now"), ("Option+→ in Ghostty", C + "1;3C", "fix the login test now|"),
    ("Ctrl+←", C + "1;5D", "fix the login |test now"), ("Ctrl+→", C + "1;5C", "fix the login test now|"), ("Cmd+←", C + "1;9D", "|fix the login test now"), ("Cmd+→", C + "1;9C", "fix the login test now|"), ("Ctrl+Home", C + "1;5H", "|fix the login test now"), ("Ctrl+End", C + "1;5F", "fix the login test now|"),
    ("Option+⌫", E + "\x7f", "fix the login | now"), ("Ctrl+⌫", C + "127;5u", "fix the login | now"), ("Ctrl+W", "\x17", "fix the login | now"), ("Option+Delete", C + "3;3~", "fix the login test|"), ("Ctrl+Delete", C + "3;5~", "fix the login test|"), ("Ctrl+K", "\x0b", "fix the login test|"), ("Ctrl+U", "\x15", "| now"),
    ("Cmd+S types nothing", C + "115;9u", "fix the login test| now"), ("Option+. types nothing", E + ".", "fix the login test| now"), ("Option+L types @ on a German Mac", "@", "fix the login test@| now"), ("Ctrl+[ is esc (kitty)", C + "91;5u", "|/ for commands, @ for files"), ("Ctrl+С on a Russian layout (kitty)", C + "1089;5u", "|/ for commands, @ for files  ctrl-c again quits"),
    ("Shift+Enter (kitty)", C + "13;2u", "fix the login test\n| now"), ("Option+Enter", E + "\r", "fix the login test\n| now"), ("Shift+⌫ (kitty)", C + "127;2u", "fix the login tes| now")]
def keys():
    def one(k):
        t = term(); t.key("fix the login test now", .1); [t.key(C + "D", .03) for _ in range(4)]; ck(f"{k[0]}: the start", draft(t) == "fix the login test| now", t); t.key(k[1], .1); end = time.time() + 3
        got = lambda: re.sub(r" {3,}(?=ctrl-c)", "  ", draft(t))
        while got() != k[2] and time.time() < end: time.sleep(.05)
        ck(f"{k[0]}: {got()!r}", got() == k[2], t); t.close()
    each(one, KEYS)
def pastes():
    log = "\n".join(f"line {i} of a log" for i in range(1, 301))
    def at(a):
        d, c, r = a; n = f"{d} {c}x{r}"; t = term(c, r, d); paste(t, "if x {\n\treturn\n}"); ck(f"{n}: a tab takes its columns", re.search(r"^[│\s]*    return", W.row(t, "return")) is not None and "\t" not in t.text(), t); t.key(E, .2)
        paste(t, f"{C}31mFAIL{C}0m a_test.go\x07"); ck(f"{n}: colour codes stay out", "FAIL a_test.go" in t.text() and "[31m" not in t.text(), t); t.key(E, .2)
        paste(t, log); s = t.text(); more = re.search(r"↑ (\d+) lines", s); shown = len(re.findall(r"line \d+ of a log", s)); ck(f"{n}: a long paste says what is above", more is not None and int(more[1]) + shown == 300, t); ck(f"{n}: every row fits", all(len(l) <= c for l in s.split("\n")) and len(s.split("\n")) == r, t)
        t.key(C + "1;5H", .3); ck(f"{n}: and what is below", "↓ " in t.text() and "line 1 of a log" in t.text(), t); t.key("\x1f", .3); ck(f"{n}: undone as one", "line 1 of" not in t.text(), t); t.close()
    each(at, [(d, *z) for d in ("zen", "cockpit") for z in ((40, 14), (60, 20), (100, 30))], 4)
def sent():
    t = term(100, 34); paste(t, "\n".join(f"line {i} of a log" for i in range(1, 121)) + "\nwhy did it fail?"); t.key("\r", .3); t.until("more lines"); s = t.text(); ck("a long message: its start and its question", "line 1 of a log" in s and "▎ why did it fail?" in s and "113 more lines" in s, t)
    y = next(i for i, l in enumerate(s.split("\n")) if "more lines" in l) + 1; t.key(f"{C}<0;10;{y}M{C}<0;10;{y}m", .6); ck("a click opens all of it", "more lines" not in t.text(), t); t.close()
def clipboard():
    t = term(100, 26); clip(t, png(1280, 800)); t.key("what is wrong? ", .1); t.key("\x16", .1); t.until("image-1-1280x800.png"); ck("ctrl-v: the image by its name and size", draft(t) == "what is wrong? image-1-1280x800.png |", t); t.key("\x7f\x7f", .3); ck("one ⌫ for the space, one for the image", draft(t) == "what is wrong? |", t); t.key("\x1f", .3); ck("undo brings it back whole", "image-1-1280x800.png" in draft(t), t); t.key(E, .2)
    clip(t, text="words that\r\nwere copied"); t.key("\x16", .1); t.until("were copied"); ck("ctrl-v without an image: the text", draft(t) == "words that\nwere copied|", t); t.key(E, .2); clip(t); t.key("\x16", .1); ck("nothing there: said", t.until("nothing to paste: the clipboard holds no image and no text", 3) is not None, t)
    clip(t, png(640, 480), slow=True); t.key("a", .1); t.key("\x16", .1); t.key("b", .1); ck("typing goes on while it is read", "ab|" in draft(t), t); ck("the wait is said", t.until("reading the clipboard", 2) is not None, t); t.key(E, 1.6); ck("esc: neither the draft nor the image after it", draft(t).startswith("|/ for"), t)
    t.key("\x16", .05); t.key("\x16", .05); t.key("both", .05); t.key("\r", .1); ck("enter waits for two images", t.until("▎ both", 6) is not None and len(re.findall(r"image-\d-640x480\.png", W.row(t, "▎ both"))) == 2, t); t.close()
def images():
    t = term(100, 30); p = pathlib.Path(t.p); (p / "small.png").write_bytes(png(20, 10)); (p / "big.png").write_bytes(png(3000, 2000, 6_000_000)); (p / "odd.bmp").write_text("no picture")
    t.key("see @small.png @big.png @odd.bmp @gone.png", .2); t.key("\r", .1); t.until("gone.png isn't there", 12); s = re.sub(r"\s+", " ", t.text()); ck("a picture that can't go is said, with why", "gone.png isn't there: it went as its path, not as an image" in s and "odd.bmp went as its path, not as an image" in s, t); ck("one that goes isn't", "small.png went" not in s and (sys.platform != "darwin" or "big.png went" not in s), t); t.close()
# text, keys from its end in NORMAL, the draft after them, the letter under the block
VIM = [("one two three", "0cwX", "X| two three", ""), ("one two three", "0ww", "one two three", "t"), ("one two", "0$", "one two", "o"), ("one two", "0dwu", "one two", "o"), ("one two", "0ddu", "one two", "o"), ("one two three", "db", "one two e", "e"), ("one two", "0wd$", "one", " "), ("a b c d", "02w", "a b c d", "c"), ("a b c d", "02dw", "c d", "c"), ("one two", "0dwP", "one two", " "),
    ("cafe\u0301s noirs", "0ex", "café noirs", " "), ("x cafés", "bx", "x afés", "a"), ("ok 👨‍👩‍👧 yes", "0eex", "ok  yes", " "), ("設定ページを開く", "0wx", "設定ージを開く", "ー"), ("one", "Ox", "x|\none", ""), ("one", "ox", "one\nx|", ""), ("a\nb\nc", "ggD", "\nb\nc", " "), ("ab\ncd", "k$llx", "a\ncd", "a"), ("one two", "0fx", "one two", "o"), ("one, two", "0dt,", ", two", ","), ("one two", "yyp", "one two\none two", "o"), ("one two", "0xxx.", "two", " ")]
def vim():
    def one(a):
        text, ks, want, letter = a; t = term(); t.say("/vim", .3); paste(t, text, .2); t.key(E, .25); [t.key(k, .04) for k in ks]; end = time.time() + 2; got = lambda: (draft(t).strip(" "), block(t))
        want = want.strip(" ")
        while got() != (want, letter) and time.time() < end: time.sleep(.05)
        ck(f"vim {ks} on {text!r}: {got()}", got() == (want, letter), t); t.close()
    each(one, VIM)
    for d in ("zen", "cockpit"):
        t = term(90, 24, d); t.say("/vim", .3); ck(f"vim, {d}: INSERT said, a bar", "INSERT" in t.text() and "▍" in t.text(), t); t.key("hello", .1); t.key(E, .3); ck(f"vim, {d}: NORMAL said, a block on the letter", "NORMAL" in t.text() and "▍" not in t.text() and block(t).endswith("o"), t); t.key("\r", .1); t.until("▎ hello"); ck(f"vim, {d}: sent, the next one starts by typing", "INSERT" in t.text(), t); t.key("/keys", .1); t.key("\r", .5); t.close()
CASES = {f.__name__: f for f in (keys, pastes, sent, clipboard, images, vim)}
def run(n):
    try: CASES[n]()
    except Exception as e: BAD.append(n); print(f"✗ {n}: {type(e).__name__} {e} line {e.__traceback__.tb_next and e.__traceback__.tb_next.tb_lineno}", flush=True)
if __name__ == "__main__":
    t0 = time.time(); each(run, sys.argv[1:] or list(CASES), 2)
    print(f"{len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
