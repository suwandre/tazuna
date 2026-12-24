#!/usr/bin/env python3
"""A program in a terminal of its own, for checks that run elsewhere (phone_terminal.mjs): what is on its screen comes out as a
JSON line each time it changes, and what comes in is typed.

  uv run --with pyte==0.8.2 python3 bench/pty_screen.py ROWS COLS PROGRAM ARGS…

In: {"key": "text or keys"}, {"size": [rows, cols]}, {"page": "file.html"} (the screen with its colours, to look at),
{"film": "file.jsonl"} (from now on every screen with its colours and its time, a line each, for desktop/site/film.mjs).
Out: {"text": "the screen"}, and {"ended": status} last.
"""
import fcntl, html, json, os, pty, select, signal, struct, sys, termios, time
import pyte

rows, cols = int(sys.argv[1]), int(sys.argv[2])
pid, fd = pty.fork()
if pid == 0:
    os.execvpe(sys.argv[3], sys.argv[3:], {**os.environ, "TERM": "xterm-256color", "COLORTERM": "truecolor"})
size = lambda r, c: fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", r, c, 0, 0))
size(rows, cols)
screen = pyte.Screen(cols, rows)
stream = pyte.ByteStream(screen)
NAMED = dict(zip(["black", "red", "green", "brown", "blue", "magenta", "cyan", "white"], ["000", "c33", "3a3", "a83", "36c", "a3a", "3aa", "ccc"]))


def page():
    color = lambda c, other: other if c == "default" else f"#{NAMED.get(c, c)}"
    out = []
    for y in range(screen.lines):
        line = ""
        for x in range(screen.columns):
            c = screen.buffer[y][x]
            fg, bg = color(c.fg, "#ddd"), color(c.bg, "#111")
            if c.reverse:
                fg, bg = bg, fg
            if c.data == "▀":  # as terminals draw it: just half of the cell, whatever the font has
                line += f'<i style="background:linear-gradient({fg} 50%,{bg} 50%)"> </i>'
                continue
            line += f'<i style="color:{fg};background:{bg}{";font-weight:700" if c.bold else ""}">{html.escape(c.data) or " "}</i>'
        out.append(f"<div>{line}</div>")
    return ('<meta charset="utf-8"><style>body{margin:0;background:#111;font:14px/18px Menlo,monospace;width:max-content}div{white-space:pre;height:18px}'
            'i{font-style:normal;display:inline-block;width:8.43px;height:18px;overflow:hidden;vertical-align:top}</style>' + "".join(out))


def say(v):
    sys.stdout.write(json.dumps(v) + "\n")
    sys.stdout.flush()


def cells():
    """The screen's lines as runs of one look: [text, colour, ground, bold]."""
    out = []
    for y in range(screen.lines):
        runs = []
        for x in range(screen.columns):
            c = screen.buffer[y][x]
            look = [NAMED.get(c.fg, c.fg), NAMED.get(c.bg, c.bg), int(c.bold)]
            if c.reverse:
                look[:2] = look[1::-1]
            if runs and runs[-1][1:] == look:
                runs[-1][0] += c.data or " "
            else:
                runs.append([c.data or " ", *look])
        out.append(runs)
    return out


last, inbox, status, film, shown = None, b"", None, None, None
while True:
    ready = select.select([fd, 0], [], [], 0.5)[0]
    if fd in ready:
        try:
            d = os.read(fd, 65536)
        except OSError:
            d = b""
        if not d:
            break
        try:
            stream.feed(d)
        except Exception:  # a sequence pyte does not know: the rest is drawn all the same
            pass
        # (all there is before it is told: half a frame is no screen)
        if not select.select([fd], [], [], 0.01)[0] and (text := "\n".join(l.rstrip() for l in screen.display)) != last:
            last = text
            say({"text": text})
        if film and not select.select([fd], [], [], 0.004)[0] and (now := cells()) != shown:
            shown = now
            film.write(json.dumps({"t": time.time(), "cur": [screen.cursor.y, screen.cursor.x, screen.cursor.hidden], "lines": now}) + "\n")
            film.flush()
    if 0 in ready:
        d = os.read(0, 65536)
        if not d:
            os.kill(pid, signal.SIGKILL)
            break
        inbox += d
        *lines, inbox = inbox.split(b"\n")
        for l in lines:
            v = json.loads(l)
            if "key" in v:
                os.write(fd, v["key"].encode())
            if "film" in v:
                film, shown = open(v["film"], "w"), None
            if "size" in v:
                screen.resize(*v["size"])
                screen.reset()
                size(*v["size"])
                os.kill(pid, signal.SIGWINCH)
                last = None
            if "page" in v:
                open(v["page"], "w").write(page())
                say({"page": v["page"]})
try:
    status = os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1])
except ChildProcessError:
    pass
say({"ended": status})
