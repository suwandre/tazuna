"""Launch to the first frame and to a key typed at launch showing in the input box, builds alternating.

    python bench/pc_start_ab.py ROUNDS OUT.jsonl LABEL STAGE [LABEL STAGE ...] [--files]

A stage holds bin/tazuna. Each launch runs in pc_preflight's isolated home and an empty git repository (--files:
pc_repo's 100,000-file one) at 120x40, answers the terminal queries as a terminal would (background colour, device
attributes, keyboard protocol), types one key at once with echo off, and records when the alternate screen first shows
text and when the key shows in the bottom rows. `ac` records the power source: compare only rows of one."""
import os, pty, sys, time, select, signal, fcntl, termios, struct, json, subprocess
from pathlib import Path
import pyte
sys.path.insert(0, str(Path(__file__).resolve().parent))
import pc_preflight as pc
args = [a for a in sys.argv[1:] if a != '--files']; big = '--files' in sys.argv
rounds, out = int(args[0]), Path(args[1]); stages = list(zip(args[2::2], (Path(p).resolve() for p in args[3::2])))
def batt():
    return 'AC Power' in subprocess.run(['pmset', '-g', 'batt'], capture_output=True, text=True).stdout
for n in range(rounds):
    for label, stage in stages:
        with pc.workspace(stage, 'tazuna') as (exe, home, work, env):
            if big:
                import pc_repo
                subprocess.run(['rm', '-rf', str(work)]); work.mkdir()
                pc_repo.prepare(work, *pc_repo.CASES['files'], dict(HOME=str(home), PATH=os.environ['PATH'], GIT_CONFIG_NOSYSTEM='1'))
            scr = pyte.Screen(120, 40); st = pyte.ByteStream(scr)
            t0 = time.perf_counter()
            pid, fd = pty.fork()
            if pid == 0:
                a = termios.tcgetattr(0); a[3] &= ~termios.ECHO; termios.tcsetattr(0, termios.TCSANOW, a)
                os.chdir(work); os.execve(str(exe), [str(exe)], env)
            fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack('HHHH', 40, 120, 0, 0))
            os.write(fd, b'Q')  # typed at launch
            first = shown = None
            entered = False
            while time.perf_counter() - t0 < 5 and shown is None:
                r, _, _ = select.select([fd], [], [], 0.002)
                if not r: continue
                try: d = os.read(fd, 65536)
                except OSError: break
                if b'\x1b]11;?' in d: os.write(fd, b'\x1b]11;rgb:1e1e/1e1e/1e1e\x1b\\')
                if b'\x1b[?u' in d: os.write(fd, b'\x1b[?0u')
                if b'\x1b[c' in d: os.write(fd, b'\x1b[?62;22c')
                st.feed(d)
                now = (time.perf_counter() - t0) * 1000
                if os.environ.get('TRACE'):
                    for k in [b'\x1b]11;?', b'\x1b[?u', b'\x1b[c', b'\x1b[?1049h', b'\x1b[6n']:
                        if k in d: print(f'  {now:7.1f} ms {k!r}')
                text = '\n'.join(scr.display)
                if first is None and b'\x1b[?1049h' in d: entered = True
                if first is None and entered and text.strip(): first = now
                if any('Q' in l for l in scr.display[-8:]): shown = now
            os.kill(pid, signal.SIGKILL); os.waitpid(pid, 0); os.close(fd)
            row = dict(build=label, round=n + 1, case='files' if big else 'empty', first_text_ms=round(first, 1) if first else None, key_shown_ms=round(shown, 1) if shown else None, ac=batt())
            print(json.dumps(row), flush=True)
            with out.open('a') as f: f.write(json.dumps(row) + '\n')
