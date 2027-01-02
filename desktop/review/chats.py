#!/usr/bin/env python3
"""A chat named by its ID in the terminal (src/chats.rs): copied with /id or from /resume, its title in the message box and in the
sent message, and what the model gets with it, from this folder and another. The real program in ptys with a home folder of its
own and continuity.py's scripted model server, which answers with every "say X" it was sent: a summary that came along shows. No
real provider, no paid model. The window's half is chats.cjs.

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/chats.py [case…]     # a debug build; all: some 15 seconds; SHOW=1 prints a failed screen
"""
import concurrent.futures, json, re, sys, time
from continuity import place, term, first, say, flat, quit, ids
from welcome import ck, box, row, OK, BAD
ABC = "abcdefghijkmnpqrstuvwxyz23456789"
def handle(i):   # src/recall.rs `handle`
    h = 0xcbf29ce484222325
    for b in i.encode(): h = (h ^ b) * 0x100000001b3 % 2**64
    return "".join(ABC[h >> (k * 5) & 31] for k in range(5))
ONE = "one, one"   # what naming that chat brings of its "say one": its title, and its first message
def paste(t, s, wait=.3): t.key(f"\x1b[200~{s}\x1b[201~", wait)
def saved(words="say one and fix the parser", at=None):
    """A home with one chat in it, and that chat's ID."""
    hp = place(); a = first(hp, at=at and hp[0] + at); say(a, words, "I have: one."); quit(a); return hp, handle(ids(hp)[0])
def copied():
    hp = place(); a = first(hp); a.say("/id", .5); ck("/id before the first reply: said", "this chat gets its ID with its first reply" in a.text(), a)
    say(a, "say one and fix the parser", "I have: one."); a.say("/id", .5); h = handle(ids(hp)[0]); ck("/id: copied, and what for", f"copied: chat {h}. Paste it in any message" in a.text(), a)
    a.say("/resume", .6); ck("/resume says how to copy one", "i copies its ID" in a.text(), a); a.key("i", .4); ck("i there copies the marked one's", f"copied: chat {h}" in a.text(), a)
    a.key("/", .2); a.key(h, .4); ck("its search finds a chat by its ID", "fix the parser" in row(a, "msg"), a); a.key("\x15", .1); a.key("\x1b", .2); a.key("\x1b", .2)
    a.say("/keys", .5); a.key("\x1b[6~", .2); a.key("\x1b", .2); quit(a); n = len(ids(hp)); b = term(hp, "-c"); b.say("/id", .5); ck("the same one when it is opened again", f"copied: chat {h}" in b.text(), b); say(b, "say two", "one, two."); b.say("/id", .5); ck("and after it went on", f"copied: chat {h}" in b.text() and len(ids(hp)) == n + 1, b); b.close()
def written(design="zen", c=100, r=32):
    hp, h = saved(); n = f"{design} {c}x{r}"; a = first(hp, "--design", design, rows=r, cols=c); paste(a, f"do it as in chat {h}", .1); a.until("chat “", 5); ck(f"{n}: its title stands in the box", "do it as in chat “say one and fix the parser”" in flat(a) and h not in a.text(), a)
    a.key("\x7f", .3); ck(f"{n}: one ⌫ takes all of it", box(a).rstrip("│ ").endswith("do it as in ▍") or "do it as in ▍" in box(a), a); a.key("\x1f", .3); ck(f"{n}: undo brings it back", "chat “say one" in flat(a), a)
    a.key(" say two", .2); a.key("\r", .1); a.until("one, two.", 10); s = flat(a); ck(f"{n}: the model got what was said there", f"I have: {ONE}, two." in s, a); ck(f"{n}: the message has its title", "do it as in chat “say one and fix the parser” say two" in s and h not in s, a)
    ck(f"{n}: one quiet line says what went along", re.search(r"↳ with a summary of that chat about \d+ tokens sent", s) is not None and "Message 1" not in s, a); a.say(f"chat {h} again, say three", 0); a.until("two, three.", 10); s = flat(a)
    ck(f"{n}: named again, it does not go twice", f"I have: {ONE}, two, three." in s and s.count("with a summary") == 1, a); quit(a); b = term(hp, "-c", rows=r, cols=c); s = flat(b); ck(f"{n}: opened again, the titles are there", "as in chat “say one and fix the parser”" in s and h not in s, b)
    say(b, f"and chat {h}, say four", "three, four."); ck(f"{n}: and the conversation still has it", f"I have: {ONE}, two, three, four." in flat(b) and flat(b).count("with a summary") <= 1, b); b.close()
def other():
    hp, h = saved(at="/elsewhere"); a = first(hp); say(a, f"like chat {h}, say two", "one, two."); ck("a chat of another folder goes along too", f"I have: {ONE}, two." in flat(a), a)
    a.say(f"/resume {h}", .6); ck("/resume with it: where it is, and how to go on with it", f"chat {h} is of another folder: `tazuna --resume {h}` opens it there" in re.sub(r"`", "`", flat(a)) or f"tazuna --resume {h}" in flat(a), a); a.say(f"/resume chat {handle(ids(hp)[1])}", .8); ck("/resume with one of this folder opens it", "resumed session" in flat(a) or "like chat" in flat(a), a); quit(a)
    b = term(hp, "--resume", h); s = flat(b); ck("--resume with its ID: in its own folder", "say one and fix the parser" in s and "I have: one." in s, b); say(b, "say five", "one, five."); cw = json.loads(open(hp[0] + "/.local/share/tazuna/runs.jsonl").readlines()[-1])["meta"]["cwd"]; ck("and it works there", cw == hp[0] + "/elsewhere", b); b.close()
    c = first(hp); say(c, f"chat {h}, say six", "one, five, six."); ck("what was said there since goes along as well", f"I have: {ONE}, five, six." in flat(c), c); c.close()
def missing():
    hp, h = saved(); a = first(hp); paste(a, "as in chat q8w3z", .1); ck("an ID no chat has: said", a.until("no chat q8w3z on this computer", 4) is not None, a); a.key("\x15", .3); ck("gone with it", "on this computer" not in a.text(), a)
    a.key("do it again in this chat again", .6); ck("words are words", "do it again in this chat again" in box(a) and "on this computer" not in a.text(), a); a.key("\x15", .1); say(a, "say two in chat q8w3z", "I have: two."); ck("sent as it is, nothing goes along", "I have: two." in flat(a) and "with a summary" not in flat(a) and "chat q8w3z" in flat(a), a); a.close()
def waiting():
    hp, h = saved(); a = first(hp); a.say("slow, say two", 1); a.say(f"and chat {h}, say three", .1); a.until("three. On", 15); s = flat(a); ck("one sent while a reply runs takes it along", f"I have: two, {ONE}, three." in s, a)
    k = s.find("with a summary of that chat"); ck("its line stands under it", s.find("and chat “say one") < k < s.find(f"I have: two, {ONE}, three."), a); a.close()
CASES = {"copied": copied, "written": written, "small": lambda: written("cockpit", 70, 26), "other": other, "missing": missing, "waiting": waiting}
if __name__ == "__main__":
    pick = [CASES[a] for a in sys.argv[1:]] or list(CASES.values()); t0 = time.time()
    def one(f):
        try: f()
        except Exception as e: ck(f"{f.__name__}: ran to its end ({type(e).__name__}: {e})", False)
    with concurrent.futures.ThreadPoolExecutor(4) as ex: list(ex.map(one, pick))
    print(f"chats: {len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
