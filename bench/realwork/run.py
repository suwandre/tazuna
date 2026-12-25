#!/usr/bin/env python3
"""Real-work harness benchmark on recent Go PRs. Same Claude model everywhere, stock harness configs.

  ./run.py --check                         # verify tasks (base fails hidden, solution passes)
  ./run.py --runs 2 --workers 8            # run everything (resumable: skips jobs already in results.jsonl)
  ./run.py --summary

Each harness runs with HOME=~/bench-homes/<harness> (own login, no user extensions/skills/plugins/memory),
Go caches shared so builds stay warm. Claude Code variants also get an empty CLAUDE_CONFIG_DIR.
"""
from datetime import datetime
import urllib.request
import argparse, collections, functools, json, os, re, shutil, socket, statistics, subprocess, sys, tempfile, threading, time, uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
# a boxd VM's /tmp is a RAM disk of half the memory: six Go runs' caches filled 16 GB (2026-12-18). On Linux the work trees
# and caches go to ~/benchtmp when it exists; the jail hides the home folder as it hides /tmp, so runs stay apart
if sys.platform == "linux" and (Path.home() / "benchtmp").is_dir():
    tempfile.tempdir = str(Path.home() / "benchtmp")
# BENCH_SET=tasks-hard: a separate task set with its own runs and results
SET = os.environ.get("BENCH_SET", "tasks")
TASKS, RUNS, RESULTS = HERE / SET, HERE / ("runs" if SET == "tasks" else f"runs-{SET}"), HERE / ("results.jsonl" if SET == "tasks" else f"results-{SET}.jsonl")
BENCH_HOMES = Path.home() / "bench-homes"
LEAN = HERE.parent  # bench/ (server.mjs, guard.py, addons/)
MODEL, EFFORT = "claude-sonnet-5-5", "high"
TIMEOUT = int(os.environ.get("BENCH_TIMEOUT", 5400))  # per agent run; the hard tasks need more than 90 min
PRICE = dict(inp=2, out=10, cache_r=0.2, cache_w=2.5)  # $/M tokens, Sonnet 5.5 (pi catalog)
GIT_ID = ["-c", "user.email=bench@local", "-c", "user.name=bench"]
LIMIT_RE = re.compile(r"rate.?limit|usage limit|429|overloaded|out of extra usage|limit reached|quota", re.I)
LOCK = threading.Lock()


def go_env():
    r = subprocess.run(["go", "env", "GOPATH", "GOMODCACHE", "GOCACHE"], capture_output=True, text=True, check=True)
    gp, gm, gc = r.stdout.split()
    # ponytail: dedicated build cache (per-workdir builds grew the shared one to ~300GB); delete ~/bench-gocache after runs
    return {"GOPATH": gp, "GOMODCACHE": gm, "GOCACHE": str(Path.home() / "bench-gocache"), "GOTOOLCHAIN": "local"}


GO_ENV = go_env()
_TL = threading.local()  # per-job overrides (sweep: private GOCACHE per run so disk use stays bounded)


def cur_go_env():
    e = dict(GO_ENV)
    if getattr(_TL, "gocache", None):
        e["GOCACHE"] = _TL.gocache
    # each task's own module cache, filled by its setup, and no fetching after it: the shared ~/go/pkg/mod held caddy and
    # rclone versions newer than the tasks' base (with the fixes, fetched by some earlier agent) and runs read the answer
    # there (v237's diff matched the fix byte for byte; 2026-10-24)
    if getattr(_TL, "gomod", None):
        e["GOMODCACHE"], e["GOPROXY"] = str(_TL.gomod), "off"
        # not in workspace mode, which refuses -mod=mod: with it prometheus's go.work stopped every go command until the
        # agent deleted it (2026-10-24 to 2026-10-26)
        if not getattr(_TL, "gowork", False):
            e["GOFLAGS"] = "-mod=mod"
    return e


# Hosts an agent could copy the merged upstream fix from: a denylist (GitHub, GitLab, the Go proxies, ...) until
# 2026-11-11, when OMP's runs turned out to have read the merged hugo and k6 fixes, hidden tests included, from
# cdn.jsdelivr.net and a Gitea mirror (4 of its 6 runs on those tasks that day; 4 runs of OMP and pi in the 2026-11-09
# round, through mirrors and a newer module release). Mirrors have no end, so it is an allowlist now: harnesses reach
# their model APIs and logins, agents get no web at all. A refused host goes to proxy-refused.log: a harness that needs
# one more shows up there. Since 2026-10-28 the jail (JAIL below) also refuses any connection that is not to localhost,
# so a command that drops the proxy variables gets nowhere (pi's model fetched the fix commit with `curl --noproxy '*'`,
# v514); leakscan.py stays the backstop.
ALLOWED = ("anthropic.com", "claude.ai", "claude.com", "subrouter.ai", "openrouter.ai", "mortera.cloud", "mistral.ai", "qwencloudapi.com",
           "deepseek.com", "moonshot.ai", "moonshot.cn", "kimi.com", "commandcode.ai", "opencode.ai", "models.dev",
           "cheaperinference.com", "experientiallabs.ai", "unorouter.com", "shannonapi.xyz", "typesafe.ai", "beatapi.io",
           "apinex.bond", "codeium.com", "caffeine.ai",
           # the ChatGPT plan's sign-in and API (tazuna's and Freehand's own sign-ins, 2026-12-08)
           "openai.com", "chatgpt.com")
def blocked(host):
    return not any(host == a or host.endswith("." + a) for a in ALLOWED)
def refused(host):
    with open(Path(__file__).with_name("proxy-refused.log"), "a") as f:
        f.write(f"{time.strftime('%Y-%m-%d %H:%M:%S')} {host}\n")
def _proxy_conn(c):
    import socket
    try:
        head = b""
        while b"\r\n\r\n" not in head and len(head) < 65536:
            d = c.recv(4096)
            if not d:
                return
            head += d
        parts = head.split(b" ", 2)
        if len(parts) < 2 or parts[0] != b"CONNECT":
            return c.sendall(b"HTTP/1.1 405 Only CONNECT\r\n\r\n")
        host, _, port = parts[1].decode().rpartition(":")
        if blocked(host.strip("[]").lower()):
            refused(host)
            return c.sendall(b"HTTP/1.1 403 Blocked by the benchmark\r\n\r\n")
        u = socket.create_connection((host.strip("[]"), int(port)), timeout=30)
        u.settimeout(None)
        c.sendall(b"HTTP/1.1 200 OK\r\n\r\n")
        rest = head.split(b"\r\n\r\n", 1)[1]
        if rest:
            u.sendall(rest)

        def pipe(a, b):
            try:
                while d := a.recv(65536):
                    b.sendall(d)
            except OSError:
                pass
            finally:
                for x in (a, b):
                    try:
                        x.shutdown(socket.SHUT_RDWR)
                    except OSError:
                        pass
        threading.Thread(target=pipe, args=(u, c), daemon=True).start()
        pipe(c, u)
        u.close()
    except (OSError, ValueError):
        pass
    finally:
        c.close()


_PROXY, _PROXY_LOCK = [], threading.Lock()


# Models grep `env` (for Go or proxy settings) and the output goes to the provider with the conversation: four SubRouter
# keys did, 2026-10-28 (pi's own, and three that tazuna runs never used). A harness gets only the credentials it needs.
SECRET = re.compile("KEY|TOKEN|SECRET")


def only_keys(env, *keep):
    return {k: v for k, v in env.items() if k in keep or not SECRET.search(k)}


_RELAYS = {}
_RELAY_SOCKS = {}  # Linux: relay port -> the Unix socket that reaches it from inside the jail (netbridge.py)


def no_web_tools(body):
    """A request body without server-side web tools (Anthropic's web_search/web_fetch, OpenAI's web_search*): they run on
    the provider's servers, past the jail. OMP's web search found a held-out task's fix PR (2026-11-14)."""
    try:
        b = json.loads(body)
    except ValueError:
        return body
    if not isinstance(b, dict) or not isinstance(b.get("tools"), list):
        return body
    keep = [x for x in b["tools"] if not (isinstance(x, dict) and str(x.get("type", "")).startswith(("web_search", "web_fetch")))]
    if len(keep) == len(b["tools"]):
        return body
    b["tools"] = keep
    if not keep:
        b.pop("tools")
        b.pop("tool_choice", None)
    return json.dumps(b).encode()


def relay(target, key, add=None, force=None, drop=()):
    """A localhost base URL forwarding to `target` with `key` as the bearer token: the harness holds a dummy, so its model
    cannot print the key (pi keeps its key in the environment its tools inherit). Streams the reply as it comes. `add`:
    fields set on JSON request bodies that lack them (Command Code sends no reasoning effort for a BYOK model). `key` None:
    the harness's own credentials pass through unchanged (OMP's claude.ai login), the relay only gets it out of the jail.
    `force`: fields set on every JSON body (a model id the harness cannot name); `drop`: fields taken out (DeepSeek
    Harness's own `dsh_session_log` and `dsh_plugin_packages`, which only DeepSeek's API knows)."""
    import http.client, http.server, urllib.parse
    with _PROXY_LOCK:
        tag = (target, key, str(add), str(force), str(drop))
        if tag in _RELAYS:
            return _RELAYS[tag]
        u = urllib.parse.urlsplit(target)

        class H(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *a):
                pass

            def do_POST(self):
                body = self.rfile.read(int(self.headers.get("content-length", 0)))
                body = no_web_tools(body)
                if os.environ.get("BENCH_RELAY_LOG") and body:  # what a harness asks the model for (diagnostics, 2026-11-15)
                    try:
                        b = json.loads(body)
                        if isinstance(b, dict) and "model" in b:
                            # every field but the conversation and tool lists: an effort can sit anywhere (pi's Mistral client,
                            # Mistral's `prompt_mode`, a nested `completion_args`), 2026-11-28
                            big = ("messages", "tools", "input", "inputs", "system", "instructions")
                            with open(os.environ["BENCH_RELAY_LOG"], "a") as f:
                                f.write(json.dumps({"t": time.time(), "path": self.path, "ua": self.headers.get("user-agent", "")[:80],
                                                    **{k: v for k, v in b.items() if k not in big},
                                                    "msgs": len(b.get("messages") or []), "tools": len(b.get("tools") or []), "bytes": len(body)}) + "\n")
                    except (ValueError, OSError):
                        pass
                if (add or force or drop) and body:
                    try:
                        b = json.loads(body)
                        if isinstance(b, dict) and "model" in b:
                            b = {**(add or {}), **b, **(force or {})}
                            body = json.dumps({k: v for k, v in b.items() if k not in drop}).encode()
                    except ValueError:
                        pass
                skip = ("host", "content-length", "connection", "accept-encoding") + (("authorization", "x-api-key") if key else ())
                hd = {k: v for k, v in self.headers.items() if k.lower() not in skip}
                c = http.client.HTTPSConnection(u.hostname, u.port or 443, timeout=900)
                try:
                    c.request(self.command, self.path, body or None, {**hd, **({"Authorization": f"Bearer {key}"} if key else {})})
                    r = c.getresponse()
                    # a free model's per-minute limit (Mortera: 15 a minute per account), waited out here when asked so
                    # every harness sees the same slow model instead of its own retry rules (up to ~30 minutes)
                    for wait in ([10, 15, 20, 30, 45] + [60] * 25) if os.environ.get("BENCH_RELAY_429_WAIT") else []:
                        if r.status != 429:
                            break
                        r.read(); c.close(); time.sleep(wait)
                        c = http.client.HTTPSConnection(u.hostname, u.port or 443, timeout=900)
                        c.request(self.command, self.path, body or None, {**hd, **({"Authorization": f"Bearer {key}"} if key else {})})
                        r = c.getresponse()
                    self.send_response(r.status)
                    for k, v in r.getheaders():
                        if k.lower() not in ("transfer-encoding", "content-length", "connection", "content-encoding"):
                            self.send_header(k, v)
                    self.send_header("Transfer-Encoding", "chunked")
                    self.end_headers()
                    while d := r.read1(65536):
                        self.wfile.write(b"%x\r\n%s\r\n" % (len(d), d))
                        self.wfile.flush()
                    self.wfile.write(b"0\r\n\r\n")
                except OSError:
                    self.close_connection = True
                finally:
                    c.close()
            do_GET = do_POST

        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
        srv.daemon_threads = True
        srv.handle_error = lambda *a: None  # a client that hangs up between requests
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        _RELAYS[tag] = f"http://127.0.0.1:{srv.server_address[1]}"
        if sys.platform == "linux":
            # the Linux jail has a network of its own: the relay reaches it as a Unix socket, bridged to the same port
            port = srv.server_address[1]
            path = BENCH_HOMES / f".relay-{os.getpid()}-{port}.sock"
            path.unlink(missing_ok=True)
            us = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            us.bind(str(path))
            us.listen(64)

            def forward(us=us, port=port):
                while True:
                    c, _ = us.accept()
                    try:
                        t = socket.create_connection(("127.0.0.1", port))
                    except OSError:
                        c.close()
                        continue
                    for a, b in ((c, t), (t, c)):
                        threading.Thread(target=_pipe, args=(a, b), daemon=True).start()
            threading.Thread(target=forward, daemon=True).start()
            _RELAY_SOCKS[port] = str(path)
        return _RELAYS[tag]


def _pipe(a, b):
    try:
        while d := a.recv(65536):
            b.sendall(d)
    except OSError:
        pass
    finally:
        for x in (a, b):
            try:
                x.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass


def proxy_url():
    """Start the blocking CONNECT proxy once per bench process (a thread: it dies with run.py)."""
    import socket
    with _PROXY_LOCK:
        if not _PROXY:
            srv = socket.create_server(("127.0.0.1", 0))

            def serve():
                while True:
                    c, _ = srv.accept()
                    threading.Thread(target=_proxy_conn, args=(c,), daemon=True).start()
            threading.Thread(target=serve, daemon=True).start()
            _PROXY.append(f"http://127.0.0.1:{srv.getsockname()[1]}")
            if sys.platform == "linux":
                # the Linux jail has a network of its own: the proxy reaches it as this socket (netbridge.py)
                sock = BENCH_HOMES / f".proxy-{os.getpid()}.sock"
                sock.unlink(missing_ok=True)
                us = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                us.bind(str(sock))
                us.listen(64)
                _PROXY_SOCK.append(str(sock))

                def serve_unix():
                    while True:
                        c, _ = us.accept()
                        threading.Thread(target=_proxy_conn, args=(c,), daemon=True).start()
                threading.Thread(target=serve_unix, daemon=True).start()
    return _PROXY[0]


def proxy_env():
    """The environment of an agent: the blocking proxy, and BENCH_JAIL so sh() runs it inside JAIL."""
    px, local = proxy_url(), "localhost,127.0.0.1,::1"
    return {k: px for k in ("HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy")} | {
        "NO_PROXY": local, "no_proxy": local, "BENCH_JAIL": "1"}


# Places on this machine that hold the tasks' fixes: the bench repos (full history), this directory (reference patches,
# hidden tests, earlier runs' diffs), the shared module cache (newer releases), and transcripts that quote them. OpenCode
# applied the fix commit from ~/bench-repos after the proxy blocked GitHub (2026-10-24). Agents run under sandbox-exec
# with reads of these denied; outbound connections go only to localhost (the proxy, local test servers); their HOME and the work tree are as before.
_H = Path.home()


def repo_path(p):
    """A task's repo: git.json names it on the Mac (/Users/.../bench-repos/caddy); elsewhere (the Linux bench VM) the
    same name under this home's bench-repos."""
    return p if os.path.exists(p) else str(_H / "bench-repos" / Path(p).name)


JAIL_DENY = sorted({repo_path(json.loads(g.read_text())["repo"]) for g in HERE.glob("tasks*/*/git.json")}) + [
    HERE.parent, _H / "go/pkg/mod", _H / ".claude/projects", _H / ".codex/sessions", _H / ".local/share/opencode",
    # the user's own Freehand home (its sessions; a -gpt run gets a copy of the sign-in in a home of its own)
    _H / ".freehand", _H / ".local/share/tazuna",
    # this repo's history holds every task's hidden tests and reference fix: a tazuna run on the VM read k6's with
    # `git show HEAD:bench/realwork/tasks/...` while the bench directory itself was hidden (v1142, 2026-11-11)
    HERE.parents[1] / ".git",
    # the shared build cache of the rounds before 2026-11-12 (compiled hidden tests in it); runs get their own now
    _H / "bench-gocache"]
# any copy of this directory too: a git worktree of the repo in ~/bench-homes held the tasks' reference patches, and a
# run read one (v353, 2026-10-25)
JAIL = "(version 1)(allow default)(deny file-read* " + " ".join(
    f'(subpath "{os.path.realpath(p)}")' for p in JAIL_DENY) + ' (regex #"/bench/realwork(/|$)") (regex #"/solution\\.patch$"))' + \
    '(deny network-outbound (remote ip "*:*"))(allow network-outbound (remote ip "localhost:*"))'  # the proxy, local servers



# Other runs' work trees and transcripts hold their solutions: tazuna v504 ran `git diff` in the Claude Code run beside it
# and copied tests from a killed run's tree left in TMPDIR; pi v518 mined an earlier pi transcript in its own HOME
# (2026-10-28). A run reads only its own work tree among rw-*; the harnesses' logs can be written and listed, not read.
# Freehand's sessions and traces and tazuna's runs.jsonl (each run's diff) were not on it: a tazuna run read a Freehand
# run's terraform session and runs.jsonl while both ran (2026-12-08)
LOGS = (r"/bench-homes/[^/]+/(transcripts|\.local/share/(tazuna/sessions|tazuna/own-sessions|tazuna/runs\.jsonl|opencode)"
        r"|\.codex/sessions|\.claude/projects|\.freehand/(sessions|trace))(/|$)")


# tazuna's own-sessions (0.1.119: each own-loop session's whole history, for --resume) was not on this list: two runs of
# 2026-11-13 read other runs' histories there, one of them an earlier run of its own task
LOG_DIRS = ["transcripts", ".local/share/tazuna/sessions", ".local/share/tazuna/own-sessions", ".local/share/opencode", ".codex/sessions",
            ".claude/projects", ".freehand/sessions", ".freehand/trace"]
_PROXY_SOCK = []


def bwrap_jail(cwd, env, cmd):
    """The Linux jail (bubblewrap, 2026-11-08, for the bench VM): what sandbox-exec does on the Mac. The whole system
    read-only; its own network namespace with only loopback, the proxy bridged in (netbridge.py); a fresh /tmp, so other
    runs' rw- trees are gone; the work tree, its HOME, CLAUDE_CONFIG_DIR, BENCH_JAIL_ALSO and the Go caches writable.
    Masked: JAIL_DENY, any other copy of bench/realwork in the bench homes, every harness's transcripts but this run's
    own (written to a per-run directory, copied back afterwards), and the machine's credentials (API key files, the bench
    token, ~/.ssh, gh's login), which on the Mac the jail left readable. Returns (argv prefix, copy-back pairs)."""
    import uuid
    args = ["bwrap", "--die-with-parent", "--unshare-net", "--unshare-pid", "--ro-bind", "/", "/", "--dev", "/dev",
            "--proc", "/proc", "--tmpfs", "/tmp"]
    # deny by default in the home folder (2026-11-30, a security review of that day's leak fix): only the tool installs and
    # the bench homes come back, read-only (the run's own folders are bound writable below), so a repo copy, an archive, a
    # key file or the default module cache (~/go/pkg/mod) left anywhere else in it stays out of sight. The harnesses run with
    # HOME in their bench home, so the real home's dot-folders are not theirs.
    args += ["--tmpfs", str(_H)]
    for rel in (".local", ".cargo", ".rustup", ".npm", ".npmrc", "go/bin", BENCH_HOMES.name):
        if (_H / rel).exists():
            args += ["--ro-bind", str(_H / rel), str(_H / rel)]
    for p in JAIL_DENY:
        if os.path.isdir(p):
            args += ["--tmpfs", os.path.realpath(p)]
    for root, dirs, _ in os.walk(BENCH_HOMES):
        if root.count(os.sep) - str(BENCH_HOMES).count(os.sep) > 4:
            dirs[:] = []
        elif os.path.basename(root) == "realwork" and os.path.basename(os.path.dirname(root)) == "bench":
            args += ["--tmpfs", root]
            dirs[:] = []
    # tazuna's run log (every run's prompt, model, outcome) in every bench home and this machine's: read as empty, its
    # appends lost (tazuna only reports a failed write); run.py takes a run's result from its output, not from there
    logs = [h / ".local/share/tazuna/runs.jsonl" for h in [*BENCH_HOMES.glob("*"), _H]]
    for f in [*_H.glob(".*-key"), _H / ".bench-token", _H / ".subrouter-account", _H / ".subrouter-key", *logs]:
        if f.is_file():
            args += ["--ro-bind", "/dev/null", str(f)]
    for d in (_H / ".ssh", _H / ".config/gh"):
        if d.is_dir():
            args += ["--tmpfs", str(d)]
    # 2026-11-30 (a transcript study found runs reading these, which leakscan missed): other runs' logs left in .runlogs
    # (this run's own folders are bound back below) and every task's module cache (this run's own GOMODCACHE is bound back
    # below; another task's cache held the merged prometheus fix)
    for d in (BENCH_HOMES / ".runlogs", BENCH_HOMES / "gomod", BENCH_HOMES / "gocache-warm"):
        if d.is_dir():
            args += ["--tmpfs", str(d)]
    own = [h for h in {env.get("HOME"), env.get("CLAUDE_CONFIG_DIR"), env.get("BENCH_JAIL_ALSO")} if h]
    for h in [*BENCH_HOMES.glob("*"), _H]:  # every harness's logs are hidden (and this machine's own tazuna sessions)
        for rel in LOG_DIRS:
            if (h / rel).is_dir() and not any(str(h / rel).startswith(o) for o in own):
                args += ["--tmpfs", str(h / rel)]
    for p in [cwd, *own, env.get("GOMODCACHE"), env.get("GOCACHE")]:
        if p and os.path.isdir(p):
            args += ["--bind", os.path.realpath(p), os.path.realpath(p)]
    # files the command names under the fresh /tmp, read-only (run_harness's prompt file sits in a temp folder of its own)
    tmp = os.path.realpath(tempfile.gettempdir()) + "/"
    rw = {os.path.realpath(p) for p in [cwd, env.get("GOCACHE")] if p}
    # a run's own scratch folders (`rw-...`: pi's and OMP's agent dir, OpenCode's data and log dirs) are written to, as the
    # Mac's jail allows for the run's own rw- trees; anything else named there stays read-only (2026-11-09: pi, OMP and
    # OpenCode failed at once on the VM, their state folders read-only)
    for x in {*[a for a in cmd if isinstance(a, str)], *env.values()}:
        if x.startswith(tmp) and os.path.exists(x) and not any(os.path.realpath(x).startswith(r) for r in rw):
            mode = "--bind" if os.path.isdir(x) and os.path.basename(os.path.realpath(x)).startswith("rw-") else "--ro-bind"
            args += [mode, os.path.realpath(x), os.path.realpath(x)]
    back = []  # this run's own logs: a fresh directory over each, copied into the real one afterwards
    run = BENCH_HOMES / ".runlogs" / uuid.uuid4().hex
    for o in own:
        for rel in LOG_DIRS + ["projects"]:  # CLAUDE_CONFIG_DIR keeps its transcripts in projects/
            real = Path(o) / rel
            if rel == "projects" and o != env.get("CLAUDE_CONFIG_DIR"):
                continue
            real.mkdir(parents=True, exist_ok=True)
            fresh = run / str(len(back))
            fresh.mkdir(parents=True)
            args += ["--bind", str(fresh), str(real)]
            back.append((fresh, real))
    # the proxy (not for a harness given none: OMP), then every relay of this bench process (pi's model file, Command
    # Code's providers file and OpenCode's inline config name theirs where the environment does not show them)
    px = env.get("HTTPS_PROXY")
    bridges = [*([(px.rsplit(":", 1)[1], _PROXY_SOCK[0])] if px else []), *[(str(p), s) for p, s in _RELAY_SOCKS.items()]]
    for _, s_ in bridges:
        args += ["--ro-bind", s_, s_]
    # the bridge's code goes in as -c: bench/ (where netbridge.py lives) is masked inside the jail
    src = (HERE / "netbridge.py").read_text()
    args += ["--chdir", str(cwd), "--", sys.executable, "-I", "-c", src, *[x for pair in bridges for x in pair], "--"]
    return args, back


def jail_for(w, also=None, gomod=None, gocache=None, tmp=None, home=None):
    """`also`: one more rw- directory of this run's own (Kimi Code's home with its sessions), closed to the others.
    `gomod`: this task's module cache, the only one under bench-homes/gomod it may read. The Mac's jail missed what the
    Linux one hides since 2026-11-30 (other tasks' caches, one of which held the merged prometheus fix, and .runlogs) until
    Freehand runs listed them (2026-12-08). `gocache`, `tmp`: this run's build cache and TMPDIR; other runs' (the hidden
    tests compile into a build cache, tazuna spills tool output into TMPDIR/tazuna-output-*) are closed: a tazuna run read
    another run's diff in a spill folder (2026-12-08), which Linux's private /tmp never allowed."""
    return (JAIL + '(deny file-read* (regex #"/T/(rw-|tazuna-output-|gocache-)"))'
            + "".join(f'(deny file-read* (subpath "{os.path.realpath(d)}"))' for d in (BENCH_HOMES / "gomod", BENCH_HOMES / ".runlogs", BENCH_HOMES / "gocache-warm"))
            # the rest of bench-homes too, but the run's own HOME and the harness installs (*-bin): old Claude Code
            # transcripts in cc/stamped (one held terraform's fix) and OMO's memory were readable (2026-12-08). Data only:
            # paths still resolve (getcwd and realpath stat the folders above HOME)
            + f'(deny file-read-data (subpath "{os.path.realpath(BENCH_HOMES)}"))'
            + f'(allow file-read-data (regex #"^{re.escape(os.path.realpath(BENCH_HOMES))}/[^/]+-bin(/|$)"))'
            # file-read-data named as well: a file-read* allow did not lift the file-read-data deny above
            + "".join(f'(allow file-read* file-read-data (subpath "{os.path.realpath(d)}"))' for d in (gomod, gocache, tmp, home) if d)
            + f'(allow file-read* (subpath "{os.path.realpath(w)}"))'
            + (f'(allow file-read* (subpath "{os.path.realpath(also)}"))' if also else "")
            + f'(deny file-read-data (regex #"{LOGS}"))')


def env_for(harness, **extra):
    home = BENCH_HOMES / ("cc" if harness.startswith("cc") else harness)
    home.mkdir(parents=True, exist_ok=True)
    # TAZUNA_NO_WEB: tazuna's Claude path passes --disallowedTools WebSearch,WebFetch (server-side search gets past the jail)
    env = {**os.environ, **cur_go_env(), "HOME": str(home), "PI_SKIP_VERSION_CHECK": "1", "TAZUNA_NO_WEB": "1", **extra}
    env.update(proxy_env())
    if harness.split("@")[0] == "cc-mid-jg":  # jg wrapper (no answer cache) ahead of the real binary
        env["PATH"] = f"{home / 'bin'}:{env['PATH']}"
    return env


def descendants(root):
    rows = subprocess.run(["ps", "-axo", "pid=,ppid="], capture_output=True, text=True).stdout.split()
    kids = {}
    for pid, ppid in zip(rows[::2], rows[1::2]):
        kids.setdefault(int(ppid), []).append(int(pid))
    out, todo = [], [root]
    while todo:
        for k in kids.get(todo.pop(), []):
            out.append(k)
            todo.append(k)
    return out


def left_running(out):
    """What `tazuna --run` says it left running (`nohup`, 0.13.1): it would sit beside the hidden tests and the next runs."""
    pids = []
    for line in out.splitlines():
        if '"left_running"' in line:
            try:
                pids += [p["pid"] for p in json.loads(line).get("left_running") or []]
            except (ValueError, AttributeError, KeyError, TypeError):
                pass
    return pids


def sh(cmd, cwd, timeout=900, env=None, shell=False, stamp=None):
    # own session: on a timeout the whole tree goes (the harness, its engine, servers the agent left running), not only
    # the direct child; an orphaned engine once kept running for a day and a half
    # PWD follows cwd: the inherited one pointed at bench/realwork, which OpenCode took for its project, finding the tasks'
    # reference fixes and hidden tests there (2026-10-24)
    env = {**(env or {**os.environ, **cur_go_env()}), "PWD": str(cwd)}
    back = []
    if env.get("BENCH_JAIL") and sys.platform == "linux":
        prefix, back = bwrap_jail(cwd, env, [cmd] if shell else cmd)
        cmd = [*prefix, *(["/bin/sh", "-c", cmd] if shell else cmd)]
        shell = False
    elif env.get("BENCH_JAIL"):
        # a TMPDIR of this run's own beside its work tree (rw-..., so closed to the others); removed with the run's job
        tmp = f"{os.path.realpath(cwd)}.tmp"
        os.makedirs(tmp, exist_ok=True)
        env["TMPDIR"] = tmp + "/"
        cmd = ["sandbox-exec", "-p", jail_for(cwd, env.get("BENCH_JAIL_ALSO"), env.get("GOMODCACHE"), env.get("GOCACHE"), tmp, env.get("HOME")), *(["/bin/sh", "-c", cmd] if shell else cmd)]
        shell = False
    if stamp:  # a timestamped copy of the JSON lines on stdout (stamp.py, outside the jail)
        cmd = [sys.executable, "-I", str(HERE / "stamp.py"), str(stamp), *cmd]
    p = subprocess.Popen(cmd, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, stdin=subprocess.DEVNULL,
                         env=env, shell=shell, start_new_session=True)
    try:
        out, err = p.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        for pid in [p.pid, *descendants(p.pid)]:  # the agent's commands run in process groups of their own
            try:
                os.kill(pid, 9)
            except ProcessLookupError:
                pass
        p.communicate()
        raise
    else:
        # in the Linux jail they ended with it, and their numbers there are other processes' here
        if not (env.get("BENCH_JAIL") and sys.platform == "linux"):
            for pid in {q for k in left_running(out) for q in [k, *descendants(k)]}:
                try:
                    os.kill(pid, 9)
                except (ProcessLookupError, PermissionError):
                    pass
    finally:
        for fresh, real in back:  # the run's own transcripts into the harness's log directory, as on the Mac
            shutil.copytree(fresh, real, dirs_exist_ok=True)
        if back:
            shutil.rmtree(back[0][0].parent, ignore_errors=True)
    return subprocess.CompletedProcess(cmd, p.returncode, out, err)


# ---------------------------------------------------------------- task plumbing

def setup_workdir(task, w):
    g = json.loads((task / "git.json").read_text())
    subprocess.run(f"git -C '{repo_path(g['repo'])}' archive {g['base']} | tar -x -C '{w}'", shell=True, check=True)
    sh(["git", "init", "-q"], w); sh(["git", "config", "gc.auto", "0"], w)  # no background gc racing copies of the tree
    sh(["git", "add", "-A"], w); sh(["git", *GIT_ID, "commit", "-qm", "base"], w)
    # a review task (bench/suite): the PR under review as a commit of its own on top, so `git show HEAD` is the PR; the
    # later fix that says what was wrong with it is nowhere in the tree
    if g.get("pr_head"):
        d = subprocess.run(["git", "-C", repo_path(g["repo"]), "diff", "--binary", g["base"], g["pr_head"]], capture_output=True, check=True).stdout
        subprocess.run(["git", "apply", "--whitespace=nowarn", "-"], cwd=w, input=d, check=True)
        sh(["git", "add", "-A"], w); sh(["git", *GIT_ID, "commit", "-qm", g.get("pr_title", "the pull request under review")], w)
    sh(["git", "tag", "bench-start"], w)  # what the agent changes is measured from here (for a review, after the PR)
    # the setup fetches the base's modules into the task's own cache (the agent then runs with GOPROXY=off)
    # tried three times: eight runs installing at once (pnpm, one store) failed one setup with no message (2026-11-13)
    for attempt in range(3):
        # (ours, not the agent's: outside the jail on macOS, whose sandbox-exec profile has no way out to the module proxy,
        # 2026-12-08; the Linux jail reaches it through its bridge)
        senv = {**os.environ, **cur_go_env(), "GOPROXY": os.environ.get("GOPROXY", "https://proxy.golang.org,direct")}
        # on Linux too: the jail's own network has only loopback and the agents' proxy, no route to the module proxy
        # (a fresh boxd VM, 2026-12-18)
        senv.pop("BENCH_JAIL", None)
        r = sh(g["setup"], w, shell=True, env=senv)
        if not r.returncode:
            break
        time.sleep(20 * (attempt + 1))
    if r.returncode:
        raise RuntimeError("setup failed: " + (r.stderr or r.stdout)[-500:])


def capture_diff(w):
    """Everything the agent changed since the base commit, committed or not (an agent that commits left an empty
    `git diff --cached` before: lazygit, two planner runs, one tester run)."""
    sh(["git", "add", "-A"], w)
    # from the tree the agent was given: for a review task that is the PR's commit, not the base (the judge read the PR's
    # own changes as the reviewer's edits, 2026-11-12)
    start = sh(["git", "rev-parse", "-q", "--verify", "bench-start"], w).stdout.strip()
    base = start or sh(["git", "rev-list", "--max-parents=0", "HEAD"], w).stdout.split()[-1]
    return sh(["git", "diff", "--cached", base], w).stdout


def expected_total(task):
    f = task / "expected.json"
    return json.loads(f.read_text())["hidden_total"] if f.exists() else 1


def hidden_score(task, w):
    """(passed, total, suite_failed) — hidden = PR tests copied over the agent's tree. A task answered in words (a review,
    a question: bench/suite) has no hidden tests: (0, 0, None), and the judge grades the answer."""
    g = json.loads((task / "git.json").read_text())
    if not g.get("hidden_cmd"):
        return 0, 0, None
    hidden = task / "hidden"
    # Score the agent's code against the PR's tests: in each package that has hidden tests, reset the agent's
    # *_test.go edits to base (agent-added tests can collide with hidden test names). The judge still sees them.
    sh(["git", "add", "-A"], w)
    # against the tree the agent was given (bench-start), not HEAD: an agent that commits made its own test files part of
    # HEAD, so they were kept and counted (Claude Code at Opus low on build-go-booking, 19/19 for 17 hidden, 2026-12-12)
    start = "bench-start" if sh(["git", "rev-parse", "-q", "--verify", "bench-start"], w).returncode == 0 else "HEAD"
    for pkg in {f.parent.relative_to(hidden) for f in hidden.rglob("*_test.go")}:
        for t in (w / pkg).glob("*_test.go"):
            rel = str(t.relative_to(w))
            if sh(["git", "cat-file", "-e", f"{start}:{rel}"], w).returncode == 0:
                sh(["git", "checkout", start, "--", rel], w)
            else:
                t.unlink()
    for f in (p for p in hidden.rglob("*") if p.is_file()):
        dst = w / f.relative_to(hidden)
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(f, dst)
    r = sh(g["hidden_cmd"], w, shell=True, timeout=900)
    final = {}
    for line in r.stdout.splitlines():
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        t, a = e.get("Test"), e.get("Action")
        if t and "/" not in t and a in ("pass", "fail", "skip"):
            final[t] = a
    passed = sum(a == "pass" for a in final.values())
    total = max(len([a for a in final.values() if a != "skip"]), expected_total(task))
    suite = sh(g["suite_cmd"], w, shell=True, timeout=1200)
    return passed, total, int(suite.returncode != 0)


# ---------------------------------------------------------------- harnesses

def mcp_config(env=None):
    """The lean tool server's MCP config, pointing at this checkout's server.mjs."""
    server = {"type": "stdio", "command": "node", "args": [str(LEAN / "server.mjs")], **({"env": env} if env else {})}
    p = Path(tempfile.gettempdir()) / f"tazuna-bench-mcp{'-jg' if env else ''}.json"
    p.write_text(json.dumps({"mcpServers": {"lean": server}}))
    return p


LEAN_TOOLS = ["--mcp-config", str(mcp_config()),
              "--allowedTools", "mcp__lean__bash,mcp__lean__read,mcp__lean__write,mcp__lean__edit"]
LEAN_BASE = ["--setting-sources", "", "--strict-mcp-config", "--disable-slash-commands",
             "--exclude-dynamic-system-prompt-sections"]
MID_PROMPT = """You are a coding agent working in {cwd}. Today is {date}.
- Read the relevant code before editing. Use Grep/Glob to search.
- Fix root causes with the smallest change that follows the existing code style.
- Add or update tests when behavior changes. Run the relevant tests and fix failures before finishing.
- Never run destructive commands (rm -rf outside the working directory, git reset --hard, force push). Do not commit.
- Finish with a short summary of what changed and how you verified it."""


def cc_extra(h, w):
    if h == "cc-nohooks":  # stock Claude Code (its prompt, tools, the repo's CLAUDE.md and skills) with the repo's hooks off
        return ["--settings", '{"disableAllHooks": true}']
    if h == "cc-bare":  # the model alone (the general set): a one-line prompt, no tools, no settings, no MCP
        return [*LEAN_BASE, "--system-prompt", "You are a helpful assistant.", "--tools", ""]
    if h == "cc-lean":
        return [*LEAN_BASE, "--system-prompt", "You are a coding agent. Use tools to inspect and change files. Be concise.",
                "--tools", "", *LEAN_TOOLS]
    if h == "cc-mid-jg":
        skill = (HERE / "jevgrep-SKILL.md").read_text().split("---", 2)[2].strip()  # body without frontmatter
        prompt = MID_PROMPT.format(cwd=w, date=time.strftime("%Y-%m-%d")) + "\n\n" + skill.replace(
            "", "")
        prompt = prompt.replace("- Read the relevant code before editing. Use Grep/Glob to search.",
                                "- Before any other search or file read, run one `jg` query describing the behavior the task is about "
                                "(see Jevgrep below), and read its output. Then use Grep/Glob for exact symbols or strings.")
        jg_tools = [LEAN_TOOLS[0], str(mcp_config({"LEAN_MAX_OUTPUT": "120000"})), *LEAN_TOOLS[2:]]  # 120k bash output cap for jg
        return [*LEAN_BASE, "--system-prompt", prompt, "--tools", "Grep,Glob", *jg_tools]
    if h == "cc-mid":
        return [*LEAN_BASE, "--system-prompt", MID_PROMPT.format(cwd=w, date=time.strftime("%Y-%m-%d")),
                "--tools", "Grep,Glob", *LEAN_TOOLS]
    if h == "cc-mid-addons":  # cc-mid + ponytail, graphify, agent-skills plugins; skills need slash commands + Skill tool
        prompt = MID_PROMPT.format(cwd=w, date=time.strftime("%Y-%m-%d")) + "\n\n" + (ADDONS / "graphify/CLAUDE-section.md").read_text()
        base = [a for a in LEAN_BASE if a != "--disable-slash-commands"]
        plugins = [x for p in ("ponytail", "graphify", "agent-skills") for x in ("--plugin-dir", str(ADDONS / p))]
        return [*base, "--system-prompt", prompt, "--tools", "Grep,Glob,Skill", *LEAN_TOOLS, *plugins]
    if h == "cc-ctxmode":  # stock cc + Context Mode (hooks, its MCP server, skills)
        return ["--plugin-dir", str(CTXMODE)]
    if h in ("cc-ecc", "cc-superpowers", "cc-caveman"):  # stock cc + one popular plugin, loaded from its checkout
        return ["--plugin-dir", str(ADDONS / h.removeprefix("cc-"))]
    if h == "cc-allplugins":  # stock cc + all five at once, as people install them (GStack's skills are copied in run_cc)
        dirs = [x for p in ("ecc", "superpowers", "caveman", "graphify") for x in ("--plugin-dir", str(ADDONS / p))]
        return ["--append-system-prompt", (ADDONS / "graphify/CLAUDE-section.md").read_text(), *dirs]
    if h == "cc-graphify":  # stock cc + graphify alone (earlier only measured together with ponytail and agent-skills)
        return ["--append-system-prompt", (ADDONS / "graphify/CLAUDE-section.md").read_text(), "--plugin-dir", str(ADDONS / "graphify")]
    if h == "cc-addons":  # stock cc + the same plugins; graphify's CLAUDE.md section appended instead of written into the repo
        plugins = [x for p in ("ponytail", "graphify", "agent-skills") for x in ("--plugin-dir", str(ADDONS / p))]
        return ["--append-system-prompt", (ADDONS / "graphify/CLAUDE-section.md").read_text(), *plugins]
    return []


ADDONS = LEAN / "addons"
# Context Mode (mksglu/context-mode 2.2.20, f9dbfa1, 2026-12-14): its Claude Code plugin, loaded from its checkout
CTXMODE = Path.home() / "bench-homes/context-mode-bin/repo/plugins/claude-code"


def graphify_build(w):
    """Pre-build the code graph (local AST, no LLM), as a user would once per repo; keep it out of the diff."""
    r = sh(["graphify", "update", "."], w, timeout=900)
    if r.returncode:
        raise RuntimeError("graphify update failed: " + (r.stdout + r.stderr)[-500:])
    with (w / ".git/info/exclude").open("a") as f:
        f.write("graphify-out/\n")


def fname(label):
    """A run's label as a file name: ':' (model:effort) is not allowed in Windows file names."""
    return label.replace(":", "~")


def model_effort(h):
    if "@" in h:
        # the effort after the last colon: a model id may hold one itself (Mortera's `deepseek-v4.1-flash:free`)
        s = h.split("@", 1)[1]
        m, e = s.rpartition(":")[::2] if ":" in s else (s, "")
        return m, e or "phased"
    return MODEL, EFFORT


PHASES = [  # (effort, instruction appended / sent as the resumed turn)
    ("high", "Phase 1 of 3 - plan. Explore the relevant code, find the root cause or the places to change, and write a "
             "concrete step-by-step plan including which tests to run. Do not edit any files in this phase."),
    ("medium", "Phase 2 of 3 - implement. Carry out your plan now: make the code changes and add or update tests."),
    ("medium", "Phase 3 of 3 - verify. Run the relevant tests and fix any failures. Check the diff touches only what the "
               "task needs. Finish with a short summary of what changed and how you verified it."),
]


def run_cc_phased(h, w, prompt):
    """One claude -p session split into resumed turns at different effort levels (cache-safe effort switches)."""
    import uuid
    model, _ = model_effort(h)
    sid = str(uuid.uuid4())
    tot = dict(inp=0, cache_w=0, cache_r=0, out=0, turns=0, reported_cost=0.0, final="")
    with tempfile.TemporaryDirectory() as cfg:
        for i, (effort, instr) in enumerate(PHASES):
            text = f"{prompt}\n\n{instr}" if i == 0 else instr
            sess = ["--session-id", sid] if i == 0 else ["--resume", sid]
            cmd = ["claude", "-p", text, "--model", model, "--effort", effort, "--output-format", "json",
                   "--dangerously-skip-permissions", *sess, *cc_extra("cc-mid", w)]
            r = sh(cmd, w, timeout=TIMEOUT, env=env_for(h, CLAUDE_CONFIG_DIR=cfg))
            try:
                d = json.loads(r.stdout.strip().splitlines()[-1])
            except (IndexError, json.JSONDecodeError):
                raise RuntimeError(f"phase {i + 1} rc={r.returncode}: {(r.stdout + r.stderr)[-800:]}")
            if d.get("is_error"):
                raise RuntimeError(f"phase {i + 1}: {d.get('result')}")
            u = d["usage"]
            tot["inp"] += u.get("input_tokens", 0); tot["cache_w"] += u.get("cache_creation_input_tokens", 0)
            tot["cache_r"] += u.get("cache_read_input_tokens", 0); tot["out"] += u.get("output_tokens", 0)
            tot["turns"] += d.get("num_turns", 0)
            tot["reported_cost"] = d.get("total_cost_usd", 0)  # resumed sessions report a running session total
            tot["final"] = d.get("result") or ""
    return tot


def run_cc(h, w, prompt):
    if h.startswith("cc-phased"):
        return run_cc_phased(h, w, prompt)
    model, effort = model_effort(h)
    base = base_name(h)
    if base in ("cc-mid-addons", "cc-addons", "cc-graphify", "cc-allplugins"):
        graphify_build(w)
    with tempfile.TemporaryDirectory() as cfg:
        if base in ("cc-gstack", "cc-allplugins"):  # GStack is a skills folder, not a plugin: its skills go into the run's config dir
            for d in (ADDONS / "gstack").iterdir():
                if (d / "SKILL.md").exists():
                    shutil.copytree(d, Path(cfg) / "skills" / d.name, symlinks=True)
        stream = os.environ.get("BENCH_STREAM")  # keep the full transcript for diagnostics
        # always stream: when claude waits on a background command it emits one result event per wake-up, and the
        # last one alone covers only the last segment (json mode prints only that one)
        cmd = ["claude", "-p", prompt, "--model", model, "--effort", effort, "--output-format", "stream-json", "--verbose",
               "--no-session-persistence", "--dangerously-skip-permissions", "--disallowedTools", "WebSearch,WebFetch", *cc_extra(base, w)]
        env = env_for(h, CLAUDE_CONFIG_DIR=cfg)
        if base == "cc-ctxmode":  # a Context Mode store of the run's own, in its TMPDIR (closed to the others, gone after)
            env["CONTEXT_MODE_DATA_DIR"] = f"{os.path.realpath(w)}.tmp/ctxmode"
        if base == "cc-sub":
            # stock Claude Code (the official CLI, its own prompt and tools) on SubRouter's Anthropic route with a
            # non-Anthropic model: the harness DeepSeek, GLM and MiniMax recommend (2026-10-27). Only the SubRouter key
            # goes out (checked against a local stub: Authorization carries it, no x-api-key, no login token)
            env = only_keys(env)
            env.update({"ANTHROPIC_BASE_URL": "https://subrouter.ai", "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
                        "ANTHROPIC_AUTH_TOKEN": os.environ[os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY")],
                        **{f"ANTHROPIC_DEFAULT_{t}_MODEL": model for t in ("HAIKU", "SONNET", "OPUS")}})
        stamp = None
        if os.environ.get("BENCH_STAMP"):  # Claude Code's timeline, for timesplit.py (2026-10-31)
            stamp = BENCH_HOMES / "cc" / "stamped" / f"{w.name}.jsonl"
            stamp.parent.mkdir(parents=True, exist_ok=True)
        r = sh(cmd, w, timeout=TIMEOUT, env=env, stamp=stamp)
        if base == "cc-sub":  # a transcript where leakscan.py looks (claude keeps none with --no-session-persistence)
            t = BENCH_HOMES / "cc" / "transcripts"
            t.mkdir(parents=True, exist_ok=True)
            (t / f"{w.name}.jsonl").write_text(r.stdout)
    out = sum_results(r.stdout)
    if out is None:
        raise RuntimeError(f"claude rc={r.returncode}: {(r.stdout + r.stderr)[-800:]}")
    return {**out, **({"transcript": r.stdout} if stream else {})}


def sum_results(stdout):
    """Usage and turns summed over every result event of a stream-json run; cost and final text from the last."""
    res = []
    for line in stdout.splitlines():
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        if e.get("type") == "result":
            res.append(e)
    if not res:
        return None
    if res[-1].get("is_error"):
        raise RuntimeError(str(res[-1].get("result")))
    tot = dict(inp=0, cache_w=0, cache_r=0, out=0, turns=0)
    for d in res:
        u = d.get("usage") or {}
        tot["inp"] += u.get("input_tokens", 0); tot["cache_w"] += u.get("cache_creation_input_tokens", 0)
        tot["cache_r"] += u.get("cache_read_input_tokens", 0); tot["out"] += u.get("output_tokens", 0)
        tot["turns"] += d.get("num_turns", 0)
    return dict(**tot, reported_cost=res[-1].get("total_cost_usd", 0), final=res[-1].get("result") or "", segments=len(res))


def parse_pi_events(stdout, stderr, rc):
    r = dict(inp=0, cache_w=0, cache_r=0, out=0, turns=0, reported_cost=0.0, final="")
    for line in stdout.splitlines():
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        m = e.get("message") or {}
        if e.get("type") == "message_end" and m.get("role") == "assistant":
            # a failed call pi retried is not the end of the run (v537 finished after one, 2026-10-28): only the last counts
            r["error"] = str(m.get("errorMessage")) if m.get("stopReason") == "error" or m.get("errorMessage") else None
            u = m.get("usage") or {}
            r["inp"] += u.get("input", 0); r["out"] += u.get("output", 0)
            r["cache_r"] += u.get("cacheRead", 0); r["cache_w"] += u.get("cacheWrite", 0)
            r["reported_cost"] += (u.get("cost") or {}).get("total", 0); r["turns"] += 1
            text = "".join(c.get("text", "") for c in m.get("content", []) if isinstance(c, dict) and c.get("type") == "text")
            r["final"] = text or r["final"]
    if r["turns"] == 0:
        raise RuntimeError(f"rc={rc} no assistant messages: {(stdout + stderr)[-800:]}")
    if err := r.pop("error", None):
        raise RuntimeError(err)
    return r


# pi's own catalog entry for each SubRouter model: (catalog file, id there)
PI_CATALOG = {"deepseek-v4.1-flash-1017": ("deepseek", "deepseek-flash"), "deepseek-v4.1-flash-1214": ("deepseek", "deepseek-flash"), "deepseek-v4-1-flash-1017": ("mistral", "deepseek-v4-1-flash-1017"), "zai-glm-5-3-flash": ("mistral", "zai-glm-5-3-flash"), "mistral-small-2603": ("mistral", "mistral-small-2603"), "deepseek-v4.1-flash:free": ("deepseek", "deepseek-flash"), "router": ("deepseek", "deepseek-flash"), "nemotron-3-ultra-550b-a55b": ("deepseek", "deepseek-flash"), "hy4-flash": ("deepseek", "deepseek-flash"), "gpt-oss-120b": ("deepseek", "deepseek-flash"), "mortera-cloud": ("deepseek", "deepseek-flash"), "mortera-cloud-fast": ("deepseek", "deepseek-flash"), "gpt-6.1-sol": ("openai", "gpt-6.1-sol"),
              "glm-5.3": ("zai", "glm-5.3"), "qwen3.8-flash": ("qwen-token-plan", "qwen3.8-flash"), "minimax-m3.1-flash": ("minimax", "MiniMax-M3.1-Flash"),
              "gpt-6-astra": ("openai", "gpt-6-astra")}


def sub_target(h):
    """Where a stock harness's model calls go, and its provider id there: SubRouter (`-sub`, the key named by
    SUBROUTER_X_KEYENV), or Mistral's API on the Vibe plan key for `-misv` (2026-11-28: OpenCode, OMP and pi beside
    tazuna-ownmisv on Mistral's DeepSeek). As `mistral` each harness uses its own Mistral support: pi's catalog entry
    (its Mistral client), OpenCode's built-in provider (@ai-sdk/mistral), OMP's Mistral quirks (keyed on the provider id;
    the relay's URL hides api.mistral.ai). Out of the box all three failed on its streamed thinking blocks or sent fields
    Mistral refuses (`thinking`, `reasoning_content`: 422). The harness only ever holds the relay's dummy key."""
    if base_name(h).endswith("-misv"):
        return "https://api.mistral.ai", os.environ["MISTRAL_VIBE_API_KEY"], "mistral"
    if base_name(h).endswith("-caf"):  # Caffeine Inference's router (2026-12-02): one model id, `router`
        return "https://inference.caffeine.ai", os.environ["CAFFEINE_API_KEY"], "caffeine"
    if base_name(h).endswith("-mfr"):  # Mortera's free models (2026-12-02): 15 requests a minute per account
        return "https://mortera.cloud", os.environ["MORTERA_API_KEY"], "mortera"
    if base_name(h).endswith("-qwc"):  # Qwen Cloud's Token Plan (2026-12-11; bench use allowed by Qwen, 2026-12-08)
        return "https://token-plan.maas.qwencloudapi.com", os.environ["QWENCLOUD_TOKEN_PLAN_API_KEY"], "qwc"
    return "https://subrouter.ai", os.environ[os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY")], "subrouter"


def api_path(pid):
    """The OpenAI-compatible API's path at a sub_target (the relay forwards paths as they come): Qwen's sits under
    /compatible-mode."""
    return "/compatible-mode/v1" if pid == "qwc" else "/v1"


@functools.lru_cache(None)
def vibe_metadata(h):
    """The relay's `force` for a -misv rival: Mistral bills a call without `metadata` to the account's API allowance whatever
    key it brings, and one with Vibe's TelemetryRequestMetadata shape to the Vibe allowance (2026-12-01; tazuna 0.1.252 sends
    the same set with its own name, src/engine.rs `attributed`). Each harness under its own name and version, one session
    id per label and run.py. None (relay unchanged) off Mistral."""
    b = base_name(h)
    if not b.endswith("-misv"):
        return None
    cli = b.removesuffix("-misv")
    v = re.search(r"\d+\.\d+\.\d+", subprocess.run([cli, "--version"], capture_output=True, text=True, timeout=60).stdout).group()
    return {"metadata": {"call_type": "main_call", "call_source": "vibe_code", "host_kind": "local", "agent_entrypoint": "programmatic",
                         "agent_version": v, "client_name": cli, "client_version": v, "version": v, "os": sys.platform,
                         "arch": os.uname().machine, "os_version": os.uname().release, "session_id": str(uuid.uuid4())}}


# windows that are not the catalog entry's (pi counts tokens below a server's count: a margin under the real window)
FREE_WINDOWS = {"router": 220000, "gpt-oss-120b": 110000}


def pi_entry(model):
    """pi's settings for the model (API, thinking levels, compat, limits, cost) with SubRouter's model id."""
    f, mid = PI_CATALOG[model]
    sub = "node_modules/@earendil-works/pi-ai/dist/providers/data"
    data = next(d / sub for d in Path(shutil.which("pi")).resolve().parents if (d / sub).is_dir())
    e = next(m for ms in json.loads((data / f"{f}.json").read_text()).values() for m in ms.values() if m.get("id") == mid)
    # Caffeine's router: its model's window is 262,144 tokens (a request over it is refused), not DeepSeek's million
    # (pi counts tokens below the server's count and overflowed 262,144 before compacting: a margin)
    lim = {"contextWindow": FREE_WINDOWS[model], "maxTokens": 32768} if model in FREE_WINDOWS else {}
    return {k: v for k, v in e.items() if k not in ("provider", "type", "baseUrl")} | {"id": model, "name": model} | lim


def both_replies(results):
    """A follow-up task's two CLI calls as one run: usage summed, both replies kept for the judge."""
    if len(results) == 1:
        return results[0]
    out = {k: sum(r.get(k, 0) for r in results) for k in ("inp", "cache_w", "cache_r", "out", "turns", "reported_cost")}
    out["final"] = "\n\n".join(f"[reply {i + 1}]\n{r.get('final', '')}" for i, r in enumerate(results))
    return out


def run_bare_sub(h, w, prompt):
    """The model alone on SubRouter (the general set's baseline, 2026-11-13): one chat call with a one-line system prompt,
    no tools, the run's effort; its answer is the reply."""
    model, effort = model_effort(h)
    key = os.environ[os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY")]
    body = {"model": model, "reasoning_effort": effort, "max_tokens": 32000,
            "messages": [{"role": "system", "content": "You are a helpful assistant."}, {"role": "user", "content": prompt}]}
    q = urllib.request.Request("https://subrouter.ai/v1/chat/completions", data=json.dumps(body).encode(),
                               headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json", "User-Agent": "curl/8"})
    with urllib.request.urlopen(q, timeout=TIMEOUT) as r:
        d = json.load(r)
    u = d.get("usage") or {}
    cached = (u.get("prompt_tokens_details") or {}).get("cached_tokens", 0) or 0
    return dict(inp=u.get("prompt_tokens", 0) - cached, cache_w=0, cache_r=cached, out=u.get("completion_tokens", 0), turns=1,
                reported_cost=0.0, final=d["choices"][0]["message"].get("content") or "")


def run_pi_sub(h, w, prompt, then=None):
    """Stock pi on SubRouter: pi's own catalog entry for the model (API, thinking format and levels, compat) with only
    SubRouter's URL and model id changed, in a fresh agent dir (HOME is the bench home: no user settings, extensions or
    skills). Only the SubRouter key goes out (checked against a local stub, 2026-10-28)."""
    model, effort = model_effort(h)
    # an agent dir per run (PI_CODING_AGENT_DIR): each run.py has its own relay port
    agent = Path(tempfile.mkdtemp(prefix="rw-pi-agent-"))
    entry = pi_entry(model)
    base, key, pid = sub_target(h)
    # the Anthropic and Mistral clients add their /v1/... themselves (pi talks to MiniMax the first way); the OpenAI ones
    # take the /v1 base
    url = relay(base, key, force=vibe_metadata(h)) + ("" if entry["api"] in ("anthropic-messages", "mistral-conversations") else api_path(pid))
    (agent / "models.json").write_text(json.dumps({"providers": {pid: {"baseUrl": url, "apiKey": "relay",
                                                                         "models": [entry]}}}))
    # the one change from stock: tazuna's patience with provider errors (~16 min) instead of pi's 3 retries in ~14 s, which
    # lost three runs to SubRouter 503s (CPU overload, upstream quota) at 27-45 min on 2026-10-28
    (agent / "settings.json").write_text(json.dumps({"retry": {"enabled": True, "maxRetries": 11, "baseDelayMs": 2000, "maxAgentDelayMs": 120000}}))
    # the agent dir open to the run (BENCH_JAIL_ALSO, as OMP's): pi 1.7 locks agent-dir/trust.json at start, and the Mac
    # jail refused the lock (a crash before any call, 2026-12-11; the Linux jail binds rw- folders writable)
    env = only_keys(env_for(base_name(h), PI_TELEMETRY="0", PI_CODING_AGENT_DIR=str(agent), BENCH_JAIL_ALSO=str(agent)))
    # a follow-up task: the session is kept (in the run's own agent dir) and the second message continues it (-c)
    call = lambda text, more: sh(["pi", "-p", text, "--mode", "json", *(more or (["--no-session"] if not then else [])), "--thinking", effort,
                                  "--provider", pid, "--model", model], w, timeout=TIMEOUT, env=env)
    try:
        rs = [call(prompt, [])] + ([call(then, ["-c"])] if then else [])
    finally:
        shutil.rmtree(agent, ignore_errors=True)
    t = BENCH_HOMES / base_name(h) / "transcripts"  # where leakscan.py looks
    t.mkdir(parents=True, exist_ok=True)
    (t / f"{w.name}.jsonl").write_text("".join(r.stdout for r in rs))
    return both_replies([parse_pi_events(r.stdout, r.stderr, r.returncode) for r in rs])


KIMI = Path.home() / "bench-homes/kimi-code-bin/node_modules/.bin/kimi"


def run_kimi_sub(h, w, prompt):
    """Stock Kimi Code (Moonshot's own CLI, 2.4.0) on SubRouter: an OpenAI-type provider through the relay (the CLI holds a
    dummy key), thinking on at the run's effort, a fresh KIMI_CODE_HOME (no user config, skills or sessions; rw-, so other
    runs cannot read it). Headless `-p`, stream-json: no token counts, so cost comes from the account log, one key per harness."""
    model, effort = model_effort(h)
    home = Path(tempfile.mkdtemp(prefix="rw-kimi-"))
    url = relay("https://subrouter.ai/v1", os.environ[os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY")])
    (home / "config.toml").write_text(f"""default_model = "sub/{model}"

[providers.sub]
type = "openai"
base_url = "{url}"
api_key = "relay"

[models."sub/{model}"]
provider = "sub"
model = "{model}"
max_context_size = 262144
capabilities = ["thinking", "tool_use"]
support_efforts = ["{effort}"]
default_effort = "{effort}"

[thinking]
enabled = true
effort = "{effort}"
""")
    env = only_keys(env_for("kimi-sub", KIMI_CODE_HOME=str(home), BENCH_JAIL_ALSO=str(home)))
    try:
        r = sh([str(KIMI), "-p", prompt, "--output-format", "stream-json"], w, timeout=TIMEOUT, env=env)
    finally:
        shutil.rmtree(home, ignore_errors=True)
    t = BENCH_HOMES / "kimi-sub" / "transcripts"  # where leakscan.py looks
    t.mkdir(parents=True, exist_ok=True)
    (t / f"{w.name}.jsonl").write_text(r.stdout)
    msgs = []
    for line in r.stdout.splitlines():
        try:
            msgs.append(json.loads(line))
        except json.JSONDecodeError:
            pass
    final = next((m["content"] for m in reversed(msgs) if m.get("role") == "assistant" and isinstance(m.get("content"), str) and m["content"]), "")
    if r.returncode or not final:
        raise RuntimeError(f"kimi rc={r.returncode}: {(r.stdout[-400:] + r.stderr[-400:])}")
    return dict(inp=0, cache_w=0, cache_r=0, out=0, turns=sum(m.get("role") == "assistant" for m in msgs), reported_cost=0, final=final)


def run_pi_family(h, w, prompt):
    # the label's model and effort (`pi-v3@claude-opus-5-5:low`); before 2026-11-09 these took the globals and ran every
    # label at Sonnet high
    model, effort = model_effort(h) if "@" in h else (MODEL, EFFORT)
    common = ["-p", prompt, "--mode", "json", "--no-session", "--thinking", effort]
    cmd = {
        "pi": ["pi", *common, "--provider", "anthropic", "--model", model],
        "omo": [str(Path.home() / ".bun/bin/omo"), *common, "--provider", "anthropic-subscription", "--model", model],
        "omp": ["omp", *common, "--model", f"anthropic/{model}", "--approval-mode", "yolo"],
    }[base_name(h)]
    # the jail lets agents reach only localhost, and OMP's binary ignores HTTPS_PROXY ("Couldn't connect to
    # api.anthropic.com", 2026-11-09): Anthropic through a local relay that passes the harness's own login on
    env = env_for(base_name(h), ANTHROPIC_BASE_URL=relay("https://api.anthropic.com", None))
    if base_name(h) == "omp":
        # its model traffic goes through the relay; its built-in web search (an Anthropic call of its own, with
        # web_search_20250305) took the CONNECT proxy, which allows anthropic.com for the claude CLI, and found two held-out
        # tasks' fix PRs (2026-11-14). No proxy variables, and the Linux jail then bridges no proxy in: only the relays
        # answer, whatever the client or a shell command does with NO_PROXY (NO_PROXY=* alone held only if honoured).
        env = {k: v for k, v in env.items() if k.lower() not in ("https_proxy", "http_proxy", "all_proxy", "no_proxy")}
    r = sh(cmd, w, timeout=TIMEOUT, env=env)
    # the event stream, where leakscan.py looks (masked from other runs like every harness's transcripts); also what
    # shows where a run's time went (2026-11-14: OMP took 86 s on a change task tazuna took 300-500 s on)
    t = BENCH_HOMES / base_name(h) / "transcripts"
    t.mkdir(parents=True, exist_ok=True)
    (t / f"{w.name}.jsonl").write_text(r.stdout)
    return parse_pi_events(r.stdout, r.stderr, r.returncode)


def run_hermes(h, w, prompt):
    model, effort = model_effort(h) if "@" in h else (MODEL, EFFORT)
    with tempfile.TemporaryDirectory() as t:
        uf = Path(t) / "usage.json"
        r = sh(["hermes", "-z", prompt, "--provider", "anthropic", "-m", model, "--reasoning", effort, "--yolo",
                "--in", str(w), "--usage-file", str(uf)], w, timeout=TIMEOUT, env=env_for(base_name(h)))
        if not uf.exists():
            raise RuntimeError(f"hermes rc={r.returncode}: {(r.stdout + r.stderr)[-800:]}")
        u = json.loads(uf.read_text())
    if u.get("failed") or not u.get("completed"):
        raise RuntimeError(f"hermes failed: {u.get('turn_exit_reason')} {(r.stdout + r.stderr)[-500:]}")
    a = u.get("auxiliary") or {}
    return dict(inp=u["input_tokens"] + a.get("input_tokens", 0), out=u["output_tokens"] + a.get("output_tokens", 0),
                cache_r=u["cache_read_tokens"] + a.get("cache_read_tokens", 0),
                cache_w=u["cache_write_tokens"] + a.get("cache_write_tokens", 0),
                turns=u.get("api_calls", 0), reported_cost=u.get("estimated_cost_usd", 0), final=r.stdout[-4000:])


DSH = "/Applications/DeepSeek Harness.app/Contents/Resources/runtime/cli/bin/dsh"


def run_dsh(h, w, prompt):
    """DeepSeek's own harness (DeepSeek Harness 0.2.1-rc.5, `dsh headless --json`; the CLI runs the desktop app's core) on
    DeepSeek's official API with the user's key (~/.deepseek-key), its default model deepseek-flash (V4.1-Flash-1017). Its
    own DSH_HOME under bench-homes (no user config). Cost from its per-step usage at the official price: off-peak $0.15
    (miss), $0.003 (cached), $0.60 (output) per million; peak (01-04 and 06-10 UTC, Mon-Fri) twice that (2026-11-04)."""
    key = next(l.split("=", 1)[1].strip().strip('"') for l in (Path.home() / ".deepseek-key").read_text().splitlines() if l.startswith("export DEEPSEEK_API_KEY="))
    home = BENCH_HOMES / "dsh"
    home.mkdir(parents=True, exist_ok=True)
    r = sh([DSH, "headless", "--json", prompt], w, timeout=TIMEOUT,
           env={"PATH": os.environ["PATH"], "HOME": str(home), "DSH_HOME": str(home / ".dsh"), "DEEPSEEK_API_KEY": key, **cur_go_env(), **proxy_env()})
    return parse_dsh(r)


def run_dsh_sub(h, w, prompt):
    """DeepSeek Harness on the bench's SubRouter route (2026-11-09): the same harness as `dsh`, the provider every other
    harness in the round uses. It speaks Anthropic's Messages API (`/v1/messages`, model `deepseek-flash`, thinking on at
    effort high by default, as the round's other harnesses run): a relay names the route's model and drops its two
    DeepSeek-only fields. Cost: the account log of the run's key (the per-step usage carries no price here)."""
    model, _ = model_effort(h)
    home = BENCH_HOMES / "dsh-sub"
    home.mkdir(parents=True, exist_ok=True)
    url = relay("https://subrouter.ai", os.environ[os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY")],
                force={"model": model}, drop=("dsh_session_log", "dsh_plugin_packages")) + "/v1"
    r = sh([DSH, "headless", "--json", prompt], w, timeout=TIMEOUT,
           env={"PATH": os.environ["PATH"], "HOME": str(home), "DSH_HOME": str(home / ".dsh"), "DEEPSEEK_API_KEY": "relay",
                "DEEPSEEK_BASE_URL": url, **cur_go_env(), **proxy_env()})
    d = parse_dsh(r)
    d["reported_cost"] = 0
    return d


def parse_dsh(r):
    inp = cached = out = turns = 0
    final, cost = "", 0.0
    for line in r.stdout.splitlines():
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        u = e.get("usage") or {}
        if e.get("type") == "status" and e.get("phase") == "step_end" and u:
            i, c, o = u.get("inputTokens", 0), u.get("cacheReadTokens", 0), u.get("outputTokens", 0)
            inp, cached, out, turns = inp + i, cached + c, out + o, turns + 1
            t = time.gmtime()
            peak = t.tm_wday < 5 and (1 <= t.tm_hour < 4 or 6 <= t.tm_hour < 10)
            cost += (i * 0.15 + c * 0.003 + o * 0.60) / 1e6 * (2 if peak else 1)
        if e.get("type") == "final":
            final = e.get("text") or e.get("message") or json.dumps(e)[:2000]
    if not turns and r.returncode:
        raise RuntimeError(f"dsh rc={r.returncode}: {(r.stdout + r.stderr)[-800:]}")
    return dict(inp=inp, cache_r=cached, cache_w=0, out=out, turns=turns, reported_cost=cost, final=final)


# Kiro's tools without its web search and fetch (a task's fix is public: DeepSeek's harness fetched one, 2026-11-04)
KIRO_TOOLS = "read_file,list_directory,file_search,grep_search,fs_write,fs_append,str_replace,execute_bash,delete_file,code,invoke_sub_agent"


def run_kiro(h, w, prompt):
    """Kiro's CLI (AWS, `kiro-cli chat --no-interactive --output-format stream-json`) on the user's Kiro Pro plan (its own
    login, stock settings), the tools in KIRO_TOOLS trusted and nothing else (no web). Cost: the credits it reports per turn
    at $0.02 a credit (Pro: $20 for 1,000), as reported_cost."""
    model, effort = model_effort(h)
    r = sh(["kiro-cli", "chat", "--no-interactive", f"--trust-tools={KIRO_TOOLS}", "--output-format", "stream-json",
            "--model", model, "--effort", effort, prompt], w, timeout=TIMEOUT,
           env={"PATH": os.environ["PATH"], "HOME": str(Path.home()), **cur_go_env(), **proxy_env()})
    credits, turns, final = 0.0, 0, ""
    for line in r.stdout.splitlines():
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        u = ((e.get("data") or {}).get("update") or {})
        meta = (u.get("_meta") or {}).get("kiro") or {}
        for t in meta.get("promptTurnSummaries") or []:
            credits += t.get("usage") or 0
        if u.get("sessionUpdate") == "tool_call":
            turns += 1
        if e.get("type") == "runFinished":
            final = (e.get("data") or {}).get("finalText") or ""
    if not final and r.returncode:
        raise RuntimeError(f"kiro rc={r.returncode}: {(r.stdout + r.stderr)[-800:]}")
    return dict(inp=0, cache_r=0, cache_w=0, out=0, turns=turns, reported_cost=credits * 0.02, credits=round(credits, 3), final=final)


def run_codex(h, w, prompt):
    """OpenAI's Codex CLI on the user's own ChatGPT plan (its login copied into a clean CODEX_HOME: no user config)."""
    model, effort = model_effort(h)
    home = BENCH_HOMES / "codex"
    r = sh(["codex", "exec", "--json", "--ephemeral", "--skip-git-repo-check", "--dangerously-bypass-approvals-and-sandbox",
            "-m", model, "-c", f'model_reasoning_effort="{effort}"', prompt], w, timeout=TIMEOUT,
           # only what codex and go need: no provider keys from the parent environment
           env={"PATH": os.environ["PATH"], "HOME": str(home), **cur_go_env(), **proxy_env(), "CODEX_HOME": str(home / ".codex")})
    inp = cached = out = turns = 0
    final = ""
    for line in r.stdout.splitlines():
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        u = e.get("usage") or {}
        if e.get("type") == "turn.completed" and u:
            inp += u.get("input_tokens", 0)
            cached += u.get("cached_input_tokens", 0)
            out += u.get("output_tokens", 0)
        it = e.get("item") or {}
        if it.get("type") in ("command_execution", "file_change", "mcp_tool_call"):
            turns += 1
        if it.get("type") == "agent_message":
            final = it.get("text", "")
        # an "error" event is also Codex's notice of a stream it reconnects ("Reconnecting... 1/5"; v539 finished after
        # one, 2026-10-28): only a failed turn ends the run
        if e.get("type") == "turn.failed":
            raise RuntimeError(f"codex: {str(e)[:800]}")
    if not final and r.returncode:
        raise RuntimeError(f"codex rc={r.returncode}: {(r.stdout + r.stderr)[-800:]}")
    return dict(inp=max(0, inp - cached), cache_r=cached, cache_w=0, out=out, turns=turns, reported_cost=0, final=final)


def run_vibe(h, w, prompt):
    """Mistral's Vibe CLI (2026-11-07), stock, headless, on the user's own plan login (Vibe reads it from the macOS
    keychain, which follows HOME, so the real HOME stays). Each run gets a fresh VIBE_HOME holding only the bench config
    (~/bench-homes/vibe/config.toml: DeepSeek V4.1 Flash 1017 as deepseek-high and deepseek-max, connectors off, only
    Vibe's four bundled skills: it also loads every skill in ~/.agents/skills, the user's caveman set), so no run reads
    another's sessions. vibe@deepseek-v4.1-flash-1017:high runs the alias deepseek-high."""
    _, effort = model_effort(h)
    home = Path(tempfile.mkdtemp(prefix="rw-vibe-"))
    try:
        shutil.copy(BENCH_HOMES / "vibe" / "config.toml", home / "config.toml")
        out = home / "export"
        env = {"PATH": os.environ["PATH"], "HOME": os.environ["HOME"], "TERM": "xterm", "VIBE_HOME": str(home),
               **cur_go_env(), **proxy_env(), "BENCH_JAIL_ALSO": str(home)}
        r = sh(["vibe", "-p", prompt, "--model", f"deepseek-{effort}", "--output", "json", "--output-dir", str(out),
                "--auto-approve", "--trust", "--time-limit", str(TIMEOUT - 120)], w, timeout=TIMEOUT, env=env)
        try:
            e = json.loads((out / "export.json").read_text())
        except (OSError, json.JSONDecodeError):
            raise RuntimeError(f"vibe rc={r.returncode}: {(r.stdout + r.stderr)[-800:]}")
        if e.get("outcome") != "finished":
            raise RuntimeError(f"vibe {e.get('outcome')}: {e.get('stop_reason')} {str(e.get('error'))[:600]}")
        final = ""
        try:
            for m in json.loads(r.stdout):
                if isinstance(m, dict) and m.get("role") == "assistant":
                    c = m.get("content")
                    final = c if isinstance(c, str) else " ".join(x.get("text", "") for x in c or [] if isinstance(x, dict))
        except json.JSONDecodeError:
            pass
        u = e.get("usage") or {}
        cached = u.get("cached_input_tokens", 0)
        return dict(inp=max(0, u.get("input_tokens", 0) - cached), cache_r=cached, cache_w=0, out=u.get("output_tokens", 0),
                    turns=e.get("steps", 0), reported_cost=e.get("cost_usd") or 0, final=final)
    finally:
        shutil.rmtree(home, ignore_errors=True)


def run_codex_sub(h, w, prompt):
    """Codex CLI with SubRouter as its model provider (Responses API, the shared models key): the same harness as the
    Codex reference run, another provider, to tell the model from the harness."""
    model, effort = model_effort(h)
    # stock Codex with an API key needs no ChatGPT plan. Its own home (bench-homes/codex holds the user's ChatGPT login,
    # which the model could read), an empty CODEX_HOME per run, the key behind the relay (2026-10-28)
    home = BENCH_HOMES / "codex-sub"
    home.mkdir(parents=True, exist_ok=True)
    url = relay("https://subrouter.ai", os.environ[os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY")]) + "/v1"
    provider = f'{{name="SubRouter",base_url="{url}",env_key="CODEX_RELAY_KEY",wire_api="responses"}}'
    with tempfile.TemporaryDirectory(prefix="rw-codex-home-") as ch:
        r = sh(["codex", "exec", "--json", "--ephemeral", "--skip-git-repo-check", "--dangerously-bypass-approvals-and-sandbox",
                "-m", model, "-c", f'model_reasoning_effort="{effort}"', "-c", 'model_provider="subrouter"',
                "-c", f"model_providers.subrouter={provider}", prompt], w, timeout=TIMEOUT,
               env={"PATH": os.environ["PATH"], "HOME": str(home), **cur_go_env(), **proxy_env(), "CODEX_HOME": ch,
                    "CODEX_RELAY_KEY": "relay"})
    t = home / "transcripts"  # where leakscan.py looks
    t.mkdir(parents=True, exist_ok=True)
    (t / f"{w.name}.jsonl").write_text(r.stdout)
    inp = cached = out = turns = 0
    final = ""
    for line in r.stdout.splitlines():
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        u = e.get("usage") or {}
        if e.get("type") == "turn.completed" and u:
            inp += u.get("input_tokens", 0)
            cached += u.get("cached_input_tokens", 0)
            out += u.get("output_tokens", 0)
        it = e.get("item") or {}
        if it.get("type") in ("command_execution", "file_change", "mcp_tool_call"):
            turns += 1
        if it.get("type") == "agent_message":
            final = it.get("text", "")
        # an "error" event is also Codex's notice of a stream it reconnects ("Reconnecting... 1/5"; v539 finished after
        # one, 2026-10-28): only a failed turn ends the run
        if e.get("type") == "turn.failed":
            raise RuntimeError(f"codex: {str(e)[:800]}")
    if not final and r.returncode:
        raise RuntimeError(f"codex rc={r.returncode}: {(r.stdout + r.stderr)[-800:]}")
    return dict(inp=max(0, inp - cached), cache_r=cached, cache_w=0, out=out, turns=turns, reported_cost=0, final=final)


def run_empryo(h, w, prompt):
    cmd = [str(Path.home() / ".empryo/bin/empryo"), "--headless", "--events", "--model", f"subscriptions/{MODEL}",
           "--effort", EFFORT, "--cwd", str(w), prompt]
    r = sh(cmd, w, timeout=TIMEOUT, env=env_for(base_name(h)))
    last, final, calls = None, None, 0
    for line in r.stdout.splitlines():
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        if e.get("type") == "step" and e.get("tokens"):
            last = e["tokens"]
        elif e.get("type") == "model-call":
            calls += 1
        elif e.get("type") == "done":
            final = e.get("output") or ""
        elif e.get("type") == "error":
            raise RuntimeError(str(e)[:800])
    if last is None or final is None:
        raise RuntimeError(f"empryo rc={r.returncode}: {(r.stdout + r.stderr)[-800:]}")
    cr, cw = last.get("cacheRead", 0), last.get("cacheWrite", 0)  # "input" includes cache read+write
    return dict(inp=max(0, last.get("input", 0) - cr - cw), cache_r=cr, cache_w=cw, out=last.get("output", 0),
                turns=calls, reported_cost=last.get("costUSD", 0), final=final)


HARNESS_BIN = Path(os.environ.get("HARNESS_BIN") or HERE.parent.parent / "target/release/tazuna")  # this repo's release build, or an older one for an A/B


JG = Path.home() / "bench-homes/jg-bin/node_modules/.bin/jg"
JG_NOTE = ("A code search tool is installed: `jg \"<question about what the code does>\"` returns the files that matter, reading "
           "leads and source excerpts. Use it to find where things are before reading files.\n\n")


OWN_PHASES = [p for _, p in PHASES]


def run_harness(h, w, prompt, then=None):
    """Our Rust harness in headless mode (cc-mid profile, driven over stream-json). Prints claude's result JSON. `then`: a
    follow-up task's second message (followup.txt), sent in the same session once the first reply is in."""
    model, effort = model_effort(h)
    with tempfile.TemporaryDirectory() as cfg, tempfile.TemporaryDirectory() as t:
        # a phased own-loop arm (`…ph`, 2026-12-03, the "thorough" candidate): plan, implement, verify as three messages of
        # one session, the plan turn told to change nothing (TAZUNA_NO_NUDGE keeps the no-change nudge out of it)
        thens = ([OWN_PHASES[1], OWN_PHASES[2]] if base_name(h).endswith("ph") else []) + ([then] if then else [])
        if base_name(h).endswith("ph"):
            prompt = f"{prompt}\n\n{OWN_PHASES[0]}"
        pf = Path(t) / "prompt.txt"
        pf.write_text(prompt)
        turns = []
        for i, text in enumerate(thens):
            (Path(t) / f"then{i}.txt").write_text(text)
            turns += ["--then", str(Path(t) / f"then{i}.txt")]
        extra = {"tazuna-noverify": ["--no-verify"], "tazuna-nocap": ["--bash-cap", "0"], "tazuna-repo": ["--trust"],
                 "tazuna-repolean": ["--trust", "--profile", "repo-lean"], "tazuna-lean": ["--profile", "lean"],
                 "tazuna-diag": ["--trust", "--diagnostics"],
                 "tazuna-review": ["--trust", "--self-review"],
                 "tazuna-opusrev": ["--trust", "--review-model", "claude-opus-5-5", "--review-effort", "medium"],
                 "tazuna-ttl5m": ["--trust"], "tazuna-bash8k": ["--trust"], "tazuna-repomap": ["--trust", "--repo-map"], "tazuna-explorer": ["--trust", "--explorer", "sonnet"],
                 "tazuna-explorerhk": ["--trust", "--explorer", "haiku"], "tazuna-dsexplorer": ["--trust", "--data", "any", "--explorer", "deepseek-v4.1-flash@https://api.cheaperinference.com/v1", "--explorer-key-env", "CHEAPER_INFERENCE_API_KEY"], "tazuna-noexplorer": ["--trust", "--no-explorer"], "tazuna-noboss": ["--trust", "--no-boss"], "tazuna-nbnoexp": ["--trust", "--no-boss", "--no-explorer"], "tazuna-nbexplight": ["--trust", "--no-boss"], "tazuna-nbstrict": ["--trust", "--no-boss"], "tazuna-nbnocover": ["--trust", "--no-boss"], "tazuna-nbdirect": ["--trust", "--no-boss"], "tazuna-nbnarrow": ["--trust", "--no-boss"], "tazuna-nbwide": ["--trust", "--no-boss"], "tazuna-nbnotest": ["--trust", "--no-boss", "--no-test-scope"], "tazuna-nbplain": ["--trust", "--no-boss", "--no-test-scope", "--no-explorer"], "tazuna-nbscope2": ["--trust", "--no-boss"], "tazuna-nbquick": ["--trust", "--no-boss"], "tazuna-nbcm": ["--trust", "--no-boss"], "tazuna-chat": ["--trust", "--no-boss", "--profile", "chat"], "tazuna-ownsubxchat": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate", "--profile", "chat"], "tazuna-ownmisv": ["--data", "any", "--provider", "https://api.mistral.ai/v1", "--key-env", "MISTRAL_VIBE_API_KEY", "--no-escalate"], "tazuna-ownmisvnr": ["--data", "any", "--provider", "https://api.mistral.ai/v1", "--key-env", "MISTRAL_VIBE_API_KEY", "--no-escalate"], "tazuna-ownmisvsa": ["--data", "any", "--provider", "https://api.mistral.ai/v1", "--key-env", "MISTRAL_VIBE_API_KEY", "--no-escalate"], "tazuna-ownmfr": ["--data", "any", "--provider", "https://mortera.cloud/v1", "--key-env", "MORTERA_API_KEY", "--no-escalate"], "tazuna-owncaf": ["--data", "any", "--provider", "https://inference.caffeine.ai/v1", "--key-env", "CAFFEINE_API_KEY", "--no-escalate"], "tazuna-owncafph": ["--data", "any", "--provider", "https://inference.caffeine.ai/v1", "--key-env", "CAFFEINE_API_KEY", "--no-escalate"], "tazuna-owncafrt": ["--data", "any", "--provider", "https://inference.caffeine.ai/v1", "--key-env", "CAFFEINE_API_KEY", "--no-escalate"], "tazuna-owndvn": ["--data", "any", "--provider", "https://server.codeium.com", "--key-env", "TAZUNA_SIGNIN_DEVIN", "--no-escalate"], "tazuna-owndvnph": ["--data", "any", "--provider", "https://server.codeium.com", "--key-env", "TAZUNA_SIGNIN_DEVIN", "--no-escalate"], "tazuna-owndvnsi": ["--data", "any", "--provider", "https://server.codeium.com", "--key-env", "TAZUNA_SIGNIN_DEVIN", "--no-escalate"], "tazuna-owndvnfi": ["--data", "any", "--provider", "https://server.codeium.com", "--key-env", "TAZUNA_SIGNIN_DEVIN", "--no-escalate"], "tazuna-ownmisvsi": ["--data", "any", "--provider", "https://api.mistral.ai/v1", "--key-env", "MISTRAL_VIBE_API_KEY", "--no-escalate"], "tazuna-ownmisvfi": ["--data", "any", "--provider", "https://api.mistral.ai/v1", "--key-env", "MISTRAL_VIBE_API_KEY", "--no-escalate"],
                 # own loop on Qwen Cloud's Token Plan (key piped in at run time); r: DeepSeek's reasoning sent back (2026-11-29)
                 "tazuna-owngpt": ["--data", "any", "--provider", "https://api.openai.com/v1", "--key-env", "TAZUNA_SIGNIN_CHATGPT", "--no-escalate"], "tazuna-ownqwc": ["--data", "any", "--provider", "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", "--key-env", "QWENCLOUD_TOKEN_PLAN_API_KEY", "--no-escalate", "--price", "0,0,0"], "tazuna-ownqwcnc": ["--data", "any", "--provider", "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", "--key-env", "QWENCLOUD_TOKEN_PLAN_API_KEY", "--no-escalate", "--price", "0,0,0"], "tazuna-ownqwckt": ["--data", "any", "--provider", "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", "--key-env", "QWENCLOUD_TOKEN_PLAN_API_KEY", "--no-escalate", "--price", "0,0,0"], "tazuna-ownqwcdn": ["--data", "any", "--provider", "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", "--key-env", "QWENCLOUD_TOKEN_PLAN_API_KEY", "--no-escalate"], "tazuna-ownqwcr": ["--data", "any", "--provider", "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", "--key-env", "QWENCLOUD_TOKEN_PLAN_API_KEY", "--no-escalate"], "tazuna-ownqwcrvi": ["--data", "any", "--provider", "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", "--key-env", "QWENCLOUD_TOKEN_PLAN_API_KEY", "--no-escalate"], "tazuna-ownqwcrng": ["--data", "any", "--provider", "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", "--key-env", "QWENCLOUD_TOKEN_PLAN_API_KEY", "--no-escalate"], "tazuna-ownqwcsr": ["--data", "any", "--provider", "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", "--key-env", "QWENCLOUD_TOKEN_PLAN_API_KEY", "--no-escalate", "--self-review"], "tazuna-ownqwcrsr": ["--data", "any", "--provider", "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1", "--key-env", "QWENCLOUD_TOKEN_PLAN_API_KEY", "--no-escalate", "--self-review"], "tazuna-ownmisvcmp": ["--data", "any", "--provider", "https://api.mistral.ai/v1", "--key-env", "MISTRAL_VIBE_API_KEY", "--no-escalate"], "tazuna-ownmisvprec": ["--data", "any", "--provider", "https://api.mistral.ai/v1", "--key-env", "MISTRAL_VIBE_API_KEY", "--no-escalate"], "tazuna-ownmisvrev": ["--data", "any", "--provider", "https://api.mistral.ai/v1", "--key-env", "MISTRAL_VIBE_API_KEY", "--no-escalate"], "tazuna-nobossfc": ["--trust", "--no-boss"], "tazuna-nobossnx": ["--trust", "--no-boss", "--no-explorer"], "tazuna-nobossnts": ["--trust", "--no-boss", "--no-test-scope"], "tazuna-nobosswt": ["--trust", "--no-boss"], "tazuna-nobossca": ["--trust", "--no-boss"], "tazuna-nobossrc": ["--trust", "--no-boss"], "tazuna-rtall": ["--trust", "--profile", "repo", "--no-boss"], "tazuna-rtcore": ["--trust", "--profile", "repo", "--no-boss", "--repo-tools", "core"], "tazuna-rtk": ["--trust", "--profile", "repo", "--no-boss", "--rtk"], "tazuna-rtbatch": ["--trust", "--profile", "repo", "--no-boss", "--batch-calls"], "tazuna-tscope": ["--trust", "--profile", "repo", "--no-boss", "--test-scope"], "tazuna-hts": ["--trust", "--profile", "repo", "--no-boss"], "tazuna-lsn": ["--trust", "--profile", "repo", "--no-boss", "--lessons"], "tazuna-hist": ["--trust", "--profile", "repo", "--no-boss", "--history"], "tazuna-rev": ["--trust", "--profile", "repo", "--no-boss", "--review-model", "claude-opus-5-5", "--review-effort", "medium"], "tazuna-lhr": ["--trust", "--profile", "repo", "--no-boss", "--lessons", "--history", "--review-model", "claude-opus-5-5", "--review-effort", "medium"], "tazuna-tsson": ["--trust", "--profile", "repo", "--no-boss"], "tazuna-tslow": ["--trust", "--profile", "repo", "--no-boss"], "tazuna-hnts": ["--trust", "--profile", "repo", "--no-boss", "--no-test-scope"], "tazuna-bhmed": ["--trust", "--profile", "repo", "--boss", "haiku", "--boss-effort", "medium"], "tazuna-bhts": ["--trust", "--profile", "repo", "--boss", "haiku", "--boss-effort", "medium"], "tazuna-besc": ["--trust", "--profile", "repo", "--boss", "haiku", "--boss-effort", "medium", "--boss-escalate"], "tazuna-bhhigh": ["--trust", "--profile", "repo", "--boss", "haiku", "--boss-effort", "high"], "tazuna-bhxhigh": ["--trust", "--profile", "repo", "--boss", "haiku", "--boss-effort", "xhigh"], "tazuna-leanopus": ["--trust", "--profile", "lean", "--no-boss"], "tazuna-bpick": ["--trust", "--profile", "repo", "--boss", "haiku", "--boss-pick"], "tazuna-tester": ["--trust", "--tester", "haiku"], "tazuna-fablerev": ["--trust", "--review-model", "claude-fable-5-1", "--review-effort", "xhigh"],
                 # own loop on CheaperInference (key: CHEAPER_INFERENCE_API_KEY, from ~/.ci-key)
                 "tazuna-boss": ["--trust", "--boss", "haiku"], "tazuna-lensrev": ["--trust", "--review-model", "claude-opus-5-5", "--review-effort", "high"], "tazuna-bossrev": ["--trust", "--boss", "haiku", "--review-model", "claude-opus-5-5", "--review-effort", "high"], "tazuna-advisor": ["--trust", "--advisor", "claude-opus-5-5"], "tazuna-bosssonnet": ["--trust", "--boss", "sonnet"], "tazuna-cascade": ["--trust", "--escalate", "claude-opus-5-5:medium", "--data", "any", "--provider", "https://api.cheaperinference.com/v1", "--key-env", "CHEAPER_INFERENCE_API_KEY"], "tazuna-handmed": ["--trust", "--max-minutes", "30", "--escalate", "claude-opus-5-5:medium", "--data", "any", "--provider", "https://api.cheaperinference.com/v1", "--key-env", "CHEAPER_INFERENCE_API_KEY"], "tazuna-handhigh": ["--trust", "--max-minutes", "30", "--escalate", "claude-opus-5-5:high", "--data", "any", "--provider", "https://api.cheaperinference.com/v1", "--key-env", "CHEAPER_INFERENCE_API_KEY"],
                 "tazuna-own": ["--data", "any", "--provider", "https://api.cheaperinference.com/v1", "--key-env", "CHEAPER_INFERENCE_API_KEY", "--no-escalate"], "tazuna-owndsk": ["--data", "any", "--provider", "https://api.deepseek.com/v1", "--key-env", "DEEPSEEK_API_KEY", "--no-escalate"], "tazuna-ownmis": ["--data", "any", "--provider", "https://api.mistral.ai/v1", "--key-env", "MISTRAL_API_KEY", "--no-escalate"], "tazuna-ownmisv": ["--data", "any", "--provider", "https://api.mistral.ai/v1", "--key-env", "MISTRAL_VIBE_API_KEY", "--no-escalate"], "tazuna-owndskr": ["--data", "any", "--provider", "https://api.deepseek.com/v1", "--key-env", "DEEPSEEK_API_KEY", "--no-escalate"], "tazuna-ownbatch": ["--data", "any", "--provider", "https://api.cheaperinference.com/v1", "--key-env", "CHEAPER_INFERENCE_API_KEY", "--no-escalate"], "tazuna-ownel": ["--data", "any", "--provider", "https://api.experientiallabs.ai/v1", "--key-env", "EXPERIENTIAL_API_KEY", "--no-escalate"], "tazuna-ownbeat": ["--data", "any", "--provider", "https://api.beatapi.io/v1", "--key-env", "BEATAPI_API_KEY", "--no-escalate"], "tazuna-ownuno": ["--data", "any", "--provider", "https://api.unorouter.com/v1", "--key-env", "UNOROUTER_API_KEY", "--no-escalate"], "tazuna-ownunorev": ["--data", "any", "--provider", "https://api.unorouter.com/v1", "--key-env", "UNOROUTER_API_KEY", "--no-escalate", "--self-review"], "tazuna-ownmrt": ["--data", "any", "--provider", "https://mortera.cloud/v1", "--key-env", "MORTERA_API_KEY", "--no-escalate"], "tazuna-ownshnds": ["--data", "any", "--provider", "https://api.shannonapi.xyz/v1", "--key-env", "SHANNON_DS14_KEY", "--no-escalate"], "tazuna-ownshngpt": ["--data", "any", "--provider", "https://api.shannonapi.xyz/v1", "--key-env", "SHANNON_GPT12_KEY", "--no-escalate"], "tazuna-ownshn": ["--data", "any", "--provider", "https://api.shannonapi.xyz/v1", "--key-env", "SHANNON_RUN_KEY", "--no-escalate"], "tazuna-ownsub": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", "SUBROUTER_API_KEY", "--no-escalate"], "tazuna-ownsubla": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", "SUBROUTER_LA_KEY", "--no-escalate"], "tazuna-ownsubl1": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", "SUBROUTER_LUNA1_KEY", "--no-escalate"], "tazuna-ownsubl4": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", "SUBROUTER_LUNA4_KEY", "--no-escalate"], "tazuna-ownsubhk": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", "SUBROUTER_HAIKU_KEY", "--no-escalate"], "tazuna-ownsubglm": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", "SUBROUTER_GLM_KEY", "--no-escalate"], "tazuna-ownsubglmf": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", "SUBROUTER_GLMF_KEY", "--no-escalate"], "tazuna-ownsubm": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", "SUBROUTER_MODELS_KEY", "--no-escalate"], "tazuna-ownsubgate": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", "SUBROUTER_MODELS_KEY", "--no-escalate", "--review-model", "claude-opus-5-5", "--review-effort", "high"], "tazuna-ownsubgp": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", "SUBROUTER_GROK_POOL_KEY", "--no-escalate"], "tazuna-ownsubx": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxni": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxs": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate", "--search-tools"], "tazuna-ownsubxsb": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate", "--search-tools", "--batch-own"], "tazuna-ownsubxrev": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate", "--review-model", "gpt-6-astra@https://subrouter.ai/v1", "--review-effort", "max", "--review-key-env", os.environ.get("SUBROUTER_REVIEW_KEYENV", "SUBROUTER_VET1_KEY")], "tazuna-ownsubxjg": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxth": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxans": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxca": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxtf": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxbl": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxsr": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxas": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxts": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxtn": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxp3": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-reviewed": ["--preset", "reviewed", "--data", "any", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY")], "tazuna-ownsubxopus": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate", "--review-model", "claude-opus-5-5", "--review-effort", "max"], "tazuna-ownsubxr": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxa2": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubxp2": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY"), "--no-escalate"], "tazuna-ownsubmm": ["--data", "any", "--provider", "https://subrouter.ai/v1", "--key-env", "SUBROUTER_MINIMAX_KEY", "--no-escalate", "--model", "minimax/minimax-m3.1-flash:free"], "tazuna-ownapx": ["--data", "any", "--provider", "https://api.apinex.bond/v1", "--key-env", "APINEX_API_KEY", "--no-escalate"], "tazuna-ownapxfree": ["--data", "any", "--provider", "https://api.apinex.bond/v1", "--key-env", "APINEX_API_KEY", "--no-escalate", "--model", "free/deepseek-v4.1-flash"], "tazuna-ownelide": ["--data", "any", "--provider", "https://api.cheaperinference.com/v1", "--key-env", "CHEAPER_INFERENCE_API_KEY", "--no-escalate"], "tazuna-ownplan": ["--data", "any", "--provider", "https://api.cheaperinference.com/v1", "--key-env", "CHEAPER_INFERENCE_API_KEY", "--no-escalate"], "tazuna-ownboth": ["--data", "any", "--provider", "https://api.cheaperinference.com/v1", "--key-env", "CHEAPER_INFERENCE_API_KEY", "--no-escalate"]}.get(base_name(h), [])
        # tazuna-route: no model/effort flags, so tazuna's router decides
        pin = [] if h.startswith("tazuna-route") else ["--model", model, "--effort", effort]
        # claude settings under test, passed through tazuna's environment
        lever = {"tazuna-ttl5m": {"CLAUDE_CODE_PROMPT_CACHE_TTL": "5m"}, "tazuna-owngpt": {"BENCH_JAIL_ALSO": str(Path.home() / ".config/tazuna/logins")}, "tazuna-ownqwckt": {"TAZUNA_KEEP_TESTS": "1"}, "tazuna-ownqwcdn": {"TAZUNA_DESIGN_RULE": "1"}, "tazuna-ownqwcr": {"TAZUNA_SEND_REASONING": "1"}, "tazuna-ownqwcrvi": {"TAZUNA_SEND_REASONING": "1", "TAZUNA_VERIFY_IMPORTERS": "1"}, "tazuna-ownqwcrng": {"TAZUNA_SEND_REASONING": "1", "TAZUNA_NO_GREEN": "1"}, "tazuna-ownmisvnr": {"TAZUNA_NO_SEND_REASONING": "1"}, "tazuna-ownmisvsa": {"TAZUNA_SUBAGENTS": "1"}, "tazuna-owncafph": {"TAZUNA_NO_NUDGE": "1"}, "tazuna-owndvnph": {"TAZUNA_NO_NUDGE": "1"}, "tazuna-owncafrt": {"TAZUNA_REASONING_AS_TEXT": "1"}, "tazuna-owndvnsi": {"TAZUNA_SITES_RULE": "1"}, "tazuna-owndvnfi": {"TAZUNA_FIELDS_RULE": "1"}, "tazuna-ownmisvsi": {"TAZUNA_SITES_RULE": "1"}, "tazuna-ownmisvfi": {"TAZUNA_FIELDS_RULE": "1"}, "tazuna-ownqwcrsr": {"TAZUNA_SEND_REASONING": "1"}, "tazuna-ownsubxni": {"TAZUNA_NO_IDENTITY": "1"}, "tazuna-owndskr": {"TAZUNA_SEND_REASONING": "1"}, "tazuna-ownelide": {"TAZUNA_ELIDE": "1"}, "tazuna-ownbatch": {"TAZUNA_BATCH": "1"}, "tazuna-ownplan": {"TAZUNA_PLAN": "1"}, "tazuna-ownboth": {"TAZUNA_ELIDE": "1", "TAZUNA_PLAN": "1"}, "tazuna-bash8k": {"BASH_MAX_OUTPUT_LENGTH": "8000"}, "tazuna-ownsubxp2": {"TAZUNA_PROMPT2": "1"}, "tazuna-ownsubxa2": {"TAZUNA_API2": "1"}, "tazuna-ownsubxr": {"TAZUNA_READ_MAX": "12000"}, "tazuna-ownsubxrev": {"TAZUNA_REVIEW_PRICE": "0.2,0.02,1.0"}, "tazuna-ownsubxp3": {"TAZUNA_PROMPT3": "1"}, "tazuna-ownsubxtn": {"TAZUNA_TEST_NUDGE": "1"}, "tazuna-ownsubxts": {"TAZUNA_OWN_TEST_SCOPE": "1"}, "tazuna-ownsubxca": {"TAZUNA_OWN_COVER_ALL": "1"}, "tazuna-ownsubxas": {"TAZUNA_API_SCOPE": "1"}, "tazuna-ownsubxtf": {"TAZUNA_OWN_TEST_FOCUS": "1"}, "tazuna-ownsubxbl": {"TAZUNA_BASELINE": "1"}, "tazuna-ownsubxsr": {"TAZUNA_SEND_REASONING": "1"}, "tazuna-nobossfc": {"TAZUNA_FIX_CODE": "1"}, "tazuna-nobossrc": {"TAZUNA_FIX_CODE": "1", "TAZUNA_READ_CALLERS": "1"}, "tazuna-nobosswt": {"TAZUNA_WRITE_TESTS": "1"}, "tazuna-nobossca": {"TAZUNA_COVER_ALL": "1"}, "tazuna-ownsubxth": {"TAZUNA_THOROUGH": "1"}, "tazuna-nbstrict": {"TAZUNA_EXPLORER_STRICT": "1"}, "tazuna-nbnocover": {"TAZUNA_NO_COVER_ALL": "1"}, "tazuna-nbdirect": {"TAZUNA_DIRECT_ANSWERS": "1"}, "tazuna-nbnarrow": {"TAZUNA_NARROW_CHECKS": "1"}, "tazuna-nbwide": {"TAZUNA_WIDE_CHECKS": "1"}, "tazuna-nbnotest": {"TAZUNA_WIDE_CHECKS": "1"}, "tazuna-nbplain": {"TAZUNA_WIDE_CHECKS": "1", "TAZUNA_NO_COVER_ALL": "1"}, "tazuna-nbscope2": {"TAZUNA_SCOPE_V2": "1"}, "tazuna-ownqwcnc": {"TAZUNA_NO_COVER_ALL": "1"}, "tazuna-nbquick": {"TAZUNA_QUICK_BUILD": "1"}, "tazuna-nbcm": {"TAZUNA_PLUGIN_DIR": str(CTXMODE)}, "tazuna-ownmisvprec": {"TAZUNA_PRECISE_ANSWERS": "1"}, "tazuna-ownmisvcmp": {"TAZUNA_COMPACT_AT_TOKENS": "80000"}, "tazuna-ownmisvrev": {"TAZUNA_ANSWER_REVIEW": "1"}, "tazuna-ownsubxans": {"TAZUNA_ANSWER_RULES": "1"}}.get(base_name(h), {})
        env = env_for("cc", CLAUDE_CONFIG_DIR=cfg, **lever)
        if "TAZUNA_PLUGIN_DIR" in lever:  # Context Mode: a store of the run's own, in its TMPDIR (closed to the others, gone after)
            env["CONTEXT_MODE_DATA_DIR"] = f"{os.path.realpath(w)}.tmp/ctxmode"
        if "--key-env" in extra:  # own loop: its key (tazuna drops it from its tools' environment), route keys, claude's login
            # and the arm's own settings: a lever is never a secret (TAZUNA_COMPACT_AT_TOKENS has TOKEN in its name, and the
            # filter below dropped it: the 2026-11-27 compaction arm ran without its threshold until this)
            keep = [extra[extra.index("--key-env") + 1], "CLAUDE_CODE_OAUTH_TOKEN", *lever,
                    *([extra[extra.index("--review-key-env") + 1]] if "--review-key-env" in extra else []),
                    *(r.split()[1] for r in env.get("TAZUNA_ROUTES", "").replace("\n", ";").split(";") if len(r.split()) > 1)]
            env = only_keys(env, *keep)
        jg_dir = None
        if base_name(h) == "tazuna-ownsubxjg":
            # jevgrep (dzhng 0.8.5): its config in a sealed folder of the run's own, a custom endpoint through the relay (the
            # tool holds a dummy key), on PATH; the task tells the model it is there. It sends code excerpts to TypeSafe.
            jg_dir = Path(tempfile.mkdtemp(prefix="rw-jg-"))
            jg_env = {**os.environ, "XDG_CONFIG_HOME": str(jg_dir), "XDG_CACHE_HOME": str(jg_dir)}
            subprocess.run([str(JG), "auth", "--provider", "custom", "--base-url", relay("https://api.typesafe.ai", os.environ["TYPESAFE_API_KEY"]) + "/v1",
                            "--model", "jev-latest", "--stdin"], input="relay", text=True, env=jg_env, capture_output=True, check=True)
            env = {**env, "XDG_CONFIG_HOME": str(jg_dir), "XDG_CACHE_HOME": str(jg_dir), "BENCH_JAIL_ALSO": str(jg_dir),
                   "PATH": f"{JG.parent}:{env['PATH']}"}
            pf.write_text(JG_NOTE + prompt)
        try:
            # HARNESS_BINS (label=binary,...): a binary per label, so two tazuna builds interleave in one round (2026-11-29)
            binary = dict(x.split("=", 1) for x in os.environ.get("HARNESS_BINS", "").split(",") if x).get(h.split("@")[0], HARNESS_BIN)
            r = sh([str(binary), "--run", str(pf), *turns, *pin, *extra], w, timeout=TIMEOUT, env=env)
        finally:
            if jg_dir:
                shutil.rmtree(jg_dir, ignore_errors=True)
    try:
        d = json.loads(r.stdout.strip().splitlines()[-1])
    except (IndexError, json.JSONDecodeError):
        raise RuntimeError(f"harness rc={r.returncode}: {(r.stdout + r.stderr)[-800:]}")
    if d.get("is_error"):
        raise RuntimeError(str(d.get("result")))
    u = d["usage"]
    return dict(inp=u.get("input_tokens", 0), cache_w=u.get("cache_creation_input_tokens", 0),
                cache_r=u.get("cache_read_input_tokens", 0), out=u.get("output_tokens", 0),
                turns=d.get("num_turns", 0), reported_cost=d.get("total_cost_usd", 0),
                # a follow-up task: both replies, for the judge to see the first answer and what the second turn did with it
                final="\n\n".join(f"[reply {i + 1}]\n{a}" for i, a in enumerate(d["answers"])) if d.get("answers") else d.get("result") or "",
                verify=((d.get("tazuna") or {}).get("verify") or {}).get("status"),
                # the key variables the run billed to: real costs come from the provider's account log per key (Codex and
                # tazuna's own usage figures can differ from it, 2026-10-29)
                **{k: extra[extra.index(f"--{k.replace('_', '-')}") + 1] for k in ("key_env", "review_key_env") if f"--{k.replace('_', '-')}" in extra})


def run_opencode(h, w, prompt):
    """The official OpenCode CLI (`opencode run`, auto-approve, JSON events) with the model in `h`, e.g.
    `opencode-v1@deepseek-v4.1-flash-free` (OpenCode Zen's `opencode/` prefix added): OpenCode Zen's free models answer only from within OpenCode
    (403 FreeTierError to any other client), so they are measured in their own harness. Its own clean HOME (no user
    config or plugins); the effort is OpenCode's default for the model."""
    model, effort = model_effort(h)
    effort = "" if effort == "phased" else effort  # none given: OpenCode's default
    model = model if "/" in model else "opencode/" + model  # a / in the label would break the work tree's folder name
    if effort:  # OpenCode sets effort as a model variant (`#max`); without one the model's default (the free DeepSeek: max, high)
        model += "#" + effort
    r = sh(["opencode", "run", "--standalone", "--auto", "--format", "json", "-m", model, prompt], w, timeout=TIMEOUT, env=env_for("opencode"))
    return parse_opencode(r)


def run_opencode_sub(h, w, prompt, then=None):
    """Stock OpenCode on SubRouter: an OpenAI-compatible provider through the relay (the CLI holds a dummy key), its config
    inline (OPENCODE_CONFIG_CONTENT, one per run), the run's effort as reasoningEffort, its own bench HOME (its sessions
    there, read by leakscan)."""
    model, effort = model_effort(h)
    base, key, pid = sub_target(h)
    if pid == "mistral":  # OpenCode's own Mistral provider (its catalog has the model), only the URL and key changed
        # its reasoningEffort goes out as written: thinking off is the API's "none" ("off" got a 422, 2026-11-28)
        cfg = {"provider": {"mistral": {"options": {"baseURL": relay(base, key, force=vibe_metadata(h)) + "/v1", "apiKey": "relay"},
                                        "models": {model: {"options": {"reasoningEffort": {"off": "none"}.get(effort, effort)}}}}}}
    else:  # SubRouter, or Mortera's free models (`-mfr`): an OpenAI-compatible provider under the route's id
        url = relay(base + "/v1", key)
        cfg = {"provider": {pid: {"npm": "@ai-sdk/openai-compatible", "name": pid, "options": {"baseURL": url + api_path(pid), "apiKey": "relay"},
                                          # thinking off is the API's "none" here too: "off" is no level (2026-12-12)
                                          "models": {model: {"name": model, "reasoning": True, "tool_call": True, "options": {"reasoningEffort": {"off": "none"}.get(effort, effort)},
                                                             **({"limit": {"context": FREE_WINDOWS[model], "output": 32768}} if model in FREE_WINDOWS else {})}}}}}
    # its data (the session database) in a sealed folder of the run's own: the jail closes OpenCode's usual one, where other
    # runs' sessions live, and the standalone server would not start without it
    data = Path(tempfile.mkdtemp(prefix="rw-opencode-"))
    env = only_keys(env_for(base_name(h), OPENCODE_CONFIG_CONTENT=json.dumps(cfg), OPENCODE_DISABLE_AUTOUPDATE="1",
                            XDG_DATA_HOME=str(data), BENCH_JAIL_ALSO=str(data)))
    # a follow-up task: the second message continues the session the first left in the run's data folder (-c)
    call = lambda text, more: sh(["opencode", "run", "--standalone", "--auto", "--format", "json", "-m", f"{pid}/{model}", *more, text],
                                 w, timeout=TIMEOUT, env=env)
    try:
        rs = [call(prompt, [])] + ([call(then, ["-c"])] if then else [])
    finally:
        shutil.rmtree(data, ignore_errors=True)
    t = BENCH_HOMES / base_name(h) / "transcripts"  # where leakscan.py looks
    t.mkdir(parents=True, exist_ok=True)
    (t / f"{w.name}.jsonl").write_text("".join(r.stdout for r in rs))
    return both_replies([parse_opencode(r) for r in rs])


def run_cmd_sub(h, w, prompt):
    """Stock Command Code (1.88) on SubRouter, BYOK and local-only: a provider through the relay (the CLI holds a dummy key
    in an env reference), the user's Command Code login copied into a sealed per-run HOME (it refuses to run without one),
    no turn cap (its -p default is 100). It sends no reasoning effort for a BYOK model; the relay adds the run's."""
    model, effort = model_effort(h)
    home = Path(tempfile.mkdtemp(prefix="rw-cmd-"))
    (home / ".commandcode").mkdir()
    shutil.copy(BENCH_HOMES / "command-code-sub" / ".commandcode" / "auth.json", home / ".commandcode" / "auth.json")
    url = relay("https://subrouter.ai", os.environ[os.environ.get("SUBROUTER_X_KEYENV", "SUBROUTER_MODELS_KEY")], {"reasoning_effort": effort}) + "/v1"
    (home / ".commandcode" / "providers.json").write_text(json.dumps({"provider": {"subrouter": {"name": "SubRouter", "baseURL": url,
                                                                    "apiKey": "$CMD_RELAY_KEY", "models": {model: {}}}}}))
    env = only_keys({**env_for("command-code-sub", CMD_RELAY_KEY="relay", BENCH_JAIL_ALSO=str(home)), "HOME": str(home)}, "CMD_RELAY_KEY")
    try:
        r = sh(["command-code", "-p", prompt, "--output-format", "json", "--local-only", "--yolo", "--skip-onboarding", "--no-auto-update",
                "--no-session", "--max-turns", "1000", "-m", f"subrouter/{model}"], w, timeout=TIMEOUT, env=env)
    finally:
        shutil.rmtree(home, ignore_errors=True)
    t = BENCH_HOMES / "command-code-sub" / "transcripts"  # where leakscan.py looks
    t.mkdir(parents=True, exist_ok=True)
    (t / f"{w.name}.jsonl").write_text(r.stdout)
    res, turns = {}, 0
    for line in r.stdout.splitlines():
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        turns += e.get("type") == "model_request_end"
        if e.get("type") == "result":
            res = e
    if r.returncode or res.get("subtype") != "success":
        raise RuntimeError(f"command-code rc={r.returncode}: {res.get('error') or (r.stdout + r.stderr)[-600:]}")
    u = res.get("usage") or {}
    return dict(inp=u.get("inputTokens", 0) - u.get("cacheReadTokens", 0), cache_w=u.get("cacheWriteTokens", 0), cache_r=u.get("cacheReadTokens", 0),
                out=u.get("outputTokens", 0), turns=turns, reported_cost=0.0, final=res.get("finalText") or "")


def run_omp_sub(h, w, prompt, then=None):
    """Stock oh-my-pi (omp) on SubRouter: pi's catalog entry for the model with omp's thinking format ("openai"; omp has no
    "deepseek" one), through the relay, in a fresh agent dir per run (PI_CODING_AGENT_DIR, rw-: closed to other runs). Its
    JSON events are pi's."""
    model, effort = model_effort(h)
    agent = Path(tempfile.mkdtemp(prefix="rw-omp-"))
    entry = pi_entry(model)
    entry.setdefault("compat", {})["thinkingFormat"] = "openai"
    entry["compat"].pop("requiresReasoningContentOnAssistantMessages", None)
    base, key, pid = sub_target(h)
    if pid == "mistral":  # OMP speaks OpenAI's API to Mistral; its own flag reads Mistral's streamed thinking parts
        entry["api"] = "openai-completions"
        entry["compat"]["mistralReasoningContentParts"] = True
    if pid in ("mistral", "qwc"):
        # thinking off as "none", OMP's own setting for APIs that take it: by default (thinkingFormat "openai") its
        # --thinking off sends the lowest level instead, "low", and the model thought (2026-11-28; Qwen's DeepSeek takes
        # "none" too, 2026-12-12)
        entry["compat"]["reasoningDisableMode"] = "none-effort"
    url = relay(base, key, force=vibe_metadata(h)) + api_path(pid)
    (agent / "models.yml").write_text(json.dumps({"providers": {pid: {"baseUrl": url, "apiKey": "relay", "api": "openai-completions", "models": [entry]}}}))
    env = only_keys(env_for(base_name(h), PI_CODING_AGENT_DIR=str(agent), BENCH_JAIL_ALSO=str(agent)))
    # like OMP on its own login: no proxy (its built-in web search would take it), only the relay (2026-11-14)
    env = {k: v for k, v in env.items() if k.lower() not in ("https_proxy", "http_proxy", "all_proxy", "no_proxy")}
    # a follow-up task: the session is kept (in the run's own agent dir) and the second message continues it (-c)
    call = lambda text, more: sh(["omp", "-p", "--mode", "json", *(more or (["--no-session"] if not then else [])), "--thinking", effort,
                                  "--model", f"{pid}/{model}", "--approval-mode", "yolo", text], w, timeout=TIMEOUT, env=env)
    try:
        rs = [call(prompt, [])] + ([call(then, ["-c"])] if then else [])
    finally:
        shutil.rmtree(agent, ignore_errors=True)
    t = BENCH_HOMES / base_name(h) / "transcripts"  # where leakscan.py looks
    t.mkdir(parents=True, exist_ok=True)
    (t / f"{w.name}.jsonl").write_text("".join(r.stdout for r in rs))
    return both_replies([parse_pi_events(r.stdout, r.stderr, r.returncode) for r in rs])


def parse_freehand(out, err, rc):
    """Freehand's --json stream: its `result` event holds the summary and the run's usage (input counts the cached part)."""
    res = None
    for line in out.splitlines():
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        if e.get("type") == "result":
            res = e
    if not res:
        raise RuntimeError(f"freehand rc={rc}: {(out + err)[-800:]}")
    # stopped by the plan's limit before any call ("stopped_usage_limit", ChatGPT Go, 2026-12-08): said as such, so the
    # job waits for the limit (LIMIT_RE) instead of failing as a run without a model call
    if str(res.get("status", "")).startswith("stopped_") and not (res.get("usage") or {}).get("model_calls"):
        raise RuntimeError(f"freehand {res['status']}: {res.get('summary', '')}")
    u = res.get("usage") or {}
    cached = u.get("cached_tokens", 0)
    return dict(inp=max(0, u.get("input_tokens", 0) - cached), cache_w=u.get("cache_write_tokens", 0), cache_r=cached,
                out=u.get("output_tokens", 0), turns=u.get("model_calls", 0), reported_cost=u.get("cost_usd") or 0.0,
                final=res.get("summary", ""))


FREEHAND = shutil.which("freehand") or str(Path.home() / ".local/bin/freehand")


def run_freehand(h, w, prompt, then=None):
    """Microsoft's Freehand (freehand-ai 0.1.3, arXiv 2612.02442) stock, headless: its ~200-word prompt, one bash tool, the
    model's own context, no compaction (2026-12-08). `-qwc`: Chat Completions on Qwen Cloud's Token Plan through the relay,
    the harness holding a dummy key (the user has Qwen's permission for bench use, 2026-12-08). `-gpt`: its own ChatGPT
    sign-in, in the user's own ~/.freehand (FREEHAND_HOME)."""
    model, effort = model_effort(h)
    b = base_name(h)
    # a Freehand home of this run's own (FREEHAND_HOME): a shared one let runs read each other's sessions (2026-12-08); the
    # sessions are copied to bench-homes/<harness>/.freehand afterwards, where leakscan.py reads them and the jail hides them
    fh = Path(tempfile.mkdtemp(prefix="rw-fh-"))
    env = only_keys(env_for(b, FREEHAND_HOME=str(fh), BENCH_JAIL_ALSO=str(fh)))
    mine = Path.home() / ".freehand"
    signin = None
    if b.endswith("-gpt"):
        # the user's ChatGPT sign-in, copied in; a refreshed one (Freehand replaces auth.json on every token refresh) is
        # put back after the run, so the user's own sign-in stays current
        for f in ("auth.json", "config.json", "models.json", "host_id"):
            if (mine / f).exists():
                shutil.copy2(mine / f, fh / f)
        signin = (fh / "auth.json").read_bytes()
        prov = []
    else:
        url = relay("https://token-plan.maas.qwencloudapi.com", os.environ["QWENCLOUD_TOKEN_PLAN_API_KEY"]) + "/compatible-mode/v1"
        prov = ["--provider", "openai-chat", "--api-base", url, "--api-key-env", "FREEHAND_RELAY_KEY"]
        env["FREEHAND_RELAY_KEY"] = "relay"
    # thinking off is Freehand's "none" (its --effort takes none..max, 2026-12-12)
    call = lambda text, more: sh([FREEHAND, "-p", text, "--json", *more, *prov, "--model", model, "--effort", {"off": "none"}.get(effort, effort)], w, timeout=TIMEOUT, env=env)
    try:
        rs = [call(prompt, [])] + ([call(then, ["-c"])] if then else [])
    finally:
        new = (fh / "auth.json").read_bytes() if signin is not None and (fh / "auth.json").exists() else signin
        if new != signin:
            tmp = mine / f".auth.{uuid.uuid4().hex}.tmp"
            tmp.write_bytes(new)
            os.chmod(tmp, 0o600)
            os.replace(tmp, mine / "auth.json")
        for d in ("sessions", "trace"):
            if (fh / d).is_dir():
                shutil.copytree(fh / d, BENCH_HOMES / b / ".freehand" / d, dirs_exist_ok=True)
        shutil.rmtree(fh, ignore_errors=True)
    t = BENCH_HOMES / b / "transcripts"  # where leakscan.py looks
    t.mkdir(parents=True, exist_ok=True)
    (t / f"{w.name}.jsonl").write_text("".join(r.stdout for r in rs))
    return both_replies([parse_freehand(r.stdout, r.stderr, r.returncode) for r in rs])


def run_omp_dvn(h, w, prompt, then=None):
    """Stock OMP on its own Devin provider (2026-12-02: SWE-2.1, free until Dec 9, against tazuna-owndvn): the user's OMP
    Devin login imported into a fresh agent dir (`omp auth import` of BENCH_OMP_DEVIN_AUTH, a file holding that credential
    alone), Devin's server reached through the relay as a pass-through (key None: OMP's own credential travels in the
    request), the catalog's model with its thinking level (`omp-dvn@swe-2-1:xhigh`)."""
    model, effort = model_effort(h)
    agent = Path(tempfile.mkdtemp(prefix="rw-omp-"))
    (agent / "models.yml").write_text(json.dumps({"providers": {"devin": {"baseUrl": relay("https://server.codeium.com", None)}}}))
    env = only_keys(env_for(base_name(h), PI_CODING_AGENT_DIR=str(agent), BENCH_JAIL_ALSO=str(agent)))
    env = {k: v for k, v in env.items() if k.lower() not in ("https_proxy", "http_proxy", "all_proxy", "no_proxy")}
    imp = subprocess.run(["omp", "auth", "import", os.environ["BENCH_OMP_DEVIN_AUTH"]], env=env, capture_output=True, text=True, timeout=120)
    if imp.returncode:
        shutil.rmtree(agent, ignore_errors=True)
        raise RuntimeError(f"omp auth import rc={imp.returncode}: {(imp.stderr or imp.stdout)[-300:]}")
    call = lambda text, more: sh(["omp", "-p", "--mode", "json", *(more or (["--no-session"] if not then else [])), "--thinking", effort,
                                  "--model", f"devin/{model}", "--approval-mode", "yolo", text], w, timeout=TIMEOUT, env=env)
    try:
        rs = [call(prompt, [])] + ([call(then, ["-c"])] if then else [])
    finally:
        shutil.rmtree(agent, ignore_errors=True)
    t = BENCH_HOMES / base_name(h) / "transcripts"  # where leakscan.py looks
    t.mkdir(parents=True, exist_ok=True)
    (t / f"{w.name}.jsonl").write_text("".join(r.stdout for r in rs))
    return both_replies([parse_pi_events(r.stdout, r.stderr, r.returncode) for r in rs])

def parse_opencode(r):
    """OpenCode's `input` leaves out what came from the cache, with every provider (`nonCachedInputTokens` in its
    packages/core/src/session/usage.ts). Until 2026-12-25 the cache reads were taken off once more here: in older rows whose
    `inp` is negative, the input sent is `inp + cache_r`."""
    tok, turns, final = dict(inp=0, cache_w=0, cache_r=0, out=0), 0, ""
    for line in r.stdout.splitlines():
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        part = e.get("part") or {}
        if e.get("type") == "step_finish":
            t = part.get("tokens") or {}
            c = t.get("cache") or {}
            turns += 1
            tok["inp"] += t.get("input", 0)
            tok["cache_r"] += c.get("read", 0)
            tok["cache_w"] += c.get("write", 0)
            tok["out"] += t.get("output", 0) + t.get("reasoning", 0)
        elif e.get("type") == "text":
            final = part.get("text") or final
    if not turns:
        raise RuntimeError(f"opencode rc={r.returncode}: {(r.stdout + r.stderr)[-800:]}")
    return dict(tok, turns=turns, reported_cost=0.0, final=final)


PICK_SYSTEM = """You review two candidate patches for the same task, as the maintainer who has to merge one of them. Pick the
one you would merge: it does what the task asks and handles the cases the task implies, it is correct, and it changes no
more than the task needs, in the style of the codebase. Extra features, rewrites of code the task did not touch and
speculative hardening count against a patch, not for it. Each patch comes with the result of the repository's own tests
after it: a patch whose tests failed needs a strong reason to win. Answer with JSON only: {"pick": "A" or "B", "why": "<one sentence>"}"""


def copy_tree(src, dst):
    """A copy of a work tree: the files as they are, the repository through git (a background `git gc` after the setup
    commit packed loose objects while copytree read them: v255 lost one mid-copy; v264's clone failed once)."""
    shutil.copytree(src, dst, symlinks=True, ignore=shutil.ignore_patterns(".git"))
    clone = Path(str(dst) + "-clone")
    for attempt in range(3):
        c = sh(["git", "clone", "-q", "--no-checkout", str(src), str(clone)], src)
        if c.returncode == 0:
            break
        shutil.rmtree(clone, ignore_errors=True)
        time.sleep(5)
    else:
        raise RuntimeError(f"could not clone {src}: " + c.stderr[-300:])
    (clone / ".git").rename(dst / ".git")
    shutil.rmtree(clone, ignore_errors=True)
    sh(["git", "reset", "-q"], dst)  # the index to HEAD; the files are already there


def run_best2(h, w, prompt):
    """Best of two (bench prototype): the same own-loop setup twice, in two copies of the work tree at once; Opus on the
    subscription (no tools, no reference) sees the task, both diffs and each attempt's test result and picks one; the
    pick's changes end up in `w` for scoring. `tazuna-<x>best2-vN@model:effort` runs `tazuna-<x>-vN` twice
    (tazuna-ownsubmbest2: SubRouter's default key; tazuna-ownsubxbest2: the key in SUBROUTER_X_KEYENV)."""
    single = h.replace("best2-", "-", 1)
    task = next(t for t in TASKS.iterdir() if w.name.startswith(f"rw-{t.name}-"))
    w2 = Path(str(w) + "-b")
    copy_tree(w, w2)
    try:
        with ThreadPoolExecutor(2) as ex:
            futs = [ex.submit(run_harness, single, d, prompt) for d in (w, w2)]
            res = []
            for f in futs:
                try:
                    res.append(f.result())
                except Exception as e:  # one attempt failing leaves the other
                    res.append(e)
        ok = [i for i, r in enumerate(res) if isinstance(r, dict)]
        if not ok:
            raise res[0]
        diffs = [capture_diff(d) for d in (w, w2)]
        # the second attempt's changes as a binary-safe patch for moving them into `w`: the plain diff says only
        # "Binary files differ" for a new test archive, which git apply cannot apply (smoke run v252)
        base2 = sh(["git", "rev-list", "--max-parents=0", "HEAD"], w2).stdout.split()[-1]
        patch_b = sh(["git", "diff", "--cached", "--binary", base2], w2).stdout
        pick, why, pick_cost = ok[0], "only one attempt finished", 0.0
        if len(ok) == 2 and diffs[0].strip() and diffs[1].strip():
            status = lambda r: {"passed": "passed", "failed": "FAILED"}.get(r["verify"], r["verify"] or "not run")
            text = (f"# Task\n\n{prompt}\n\n# Patch A (tests: {status(res[0])})\n\n```diff\n{diffs[0][:60000]}\n```\n\n"
                    f"# Patch B (tests: {status(res[1])})\n\n```diff\n{diffs[1][:60000]}\n```")
            r = subprocess.run(["claude", "-p", "--model", "claude-opus-5-5", "--effort", "high", "--output-format", "json",
                                "--no-session-persistence", "--setting-sources", "", "--strict-mcp-config",
                                "--disable-slash-commands", "--tools", "", "--system-prompt", PICK_SYSTEM],
                               input=text, capture_output=True, text=True, timeout=900)
            try:
                out = json.loads(r.stdout)
                t = out.get("result", "")
                p = json.loads(t[t.find("{"):t.rfind("}") + 1])
                pick, why, pick_cost = (0 if p["pick"].strip().upper().startswith("A") else 1), p.get("why", ""), out.get("total_cost_usd") or 0.0
            except (json.JSONDecodeError, KeyError, AttributeError) as e:
                why = f"pick failed ({e}); kept attempt A"
        elif len(ok) == 2 and not diffs[0].strip():
            pick, why = 1, "attempt A changed nothing"
        with (HERE / "best2-picks.jsonl").open("a") as f:  # before moving changes: a failure there keeps the record
            f.write(json.dumps(dict(harness=h, picked="AB"[pick], why=why, verify=[r["verify"] if isinstance(r, dict) else "error" for r in res],
                                    turns=[r["turns"] if isinstance(r, dict) else None for r in res], pick_cost_api=pick_cost)) + "\n")
        # each attempt scored on its own (hidden tests, its diff for the judge) as tazuna-<x>att{a,b}-vN: how often the
        # pick was the better attempt is then measured, not guessed
        for i, d in enumerate((w, w2)):
            if not isinstance(res[i], dict) or not diffs[i].strip():
                continue
            s = Path(str(w) + f"-s{i}")
            try:
                copy_tree(d, s)
                passed, total, regress = hidden_score(task, s)
            finally:
                shutil.rmtree(s, ignore_errors=True)
            att = h.replace("best2-", "att" + "ab"[i] + "-", 1)
            (RUNS / task.name).mkdir(parents=True, exist_ok=True)
            (RUNS / task.name / f"{fname(att)}-r0.diff").write_text(diffs[i])
            model, effort = model_effort(att)
            row = dict(task=task.name, harness=att, run=0, model=model, effort=effort, cost=round(res[i]["reported_cost"], 4),
                       **{k: res[i][k] for k in ("inp", "cache_w", "cache_r", "out", "turns", "reported_cost", "verify")},
                       secs=0, passed=passed, total=total, regress=regress, picked=(i == pick))
            with LOCK:
                with RESULTS.open("a") as f:
                    f.write(json.dumps(row) + "\n")
        if pick == 1:  # the second attempt's changes into the scored tree
            base = sh(["git", "rev-list", "--max-parents=0", "HEAD"], w).stdout.split()[-1]  # an agent may have committed
            sh(["git", "reset", "-q", "--hard", base], w)
            sh(["git", "clean", "-qfd"], w)
            if patch_b.strip():
                a = subprocess.run(["git", "apply", "--binary", "--whitespace=nowarn", "-"], cwd=w, input=patch_b, text=True, capture_output=True)
                if a.returncode:
                    raise RuntimeError("could not apply attempt B: " + a.stderr[-300:])
        parts = [r for r in res if isinstance(r, dict)]
        total = {k: sum(r[k] for r in parts) for k in ("inp", "cache_w", "cache_r", "out", "turns", "reported_cost")}
        return dict(total, final=parts[min(pick, len(parts) - 1)]["final"] if len(parts) == 2 else parts[0]["final"],
                    verify=res[pick]["verify"] if isinstance(res[pick], dict) else None)
    finally:
        shutil.rmtree(w2, ignore_errors=True)


PLAN_PROMPT = """You are the planner. A cheaper model will implement your plan without your context: it sees only the task and
your plan, and reads only the files the plan names. Explore the code until you know exactly what to change, then write the
plan as your final answer:
- each change: file, function or type, and exactly what to change (code for any non-trivial logic)
- tests to add or update: file, test name, what it asserts
- the exact commands that verify the change
Be as short as precision allows. Do not edit any files."""

EXEC_PROMPT = """{task}

# Plan (from the lead engineer; follow it)
{plan}

Implement exactly this plan. Do not redesign it; if a concrete detail is wrong (a name, a path, a signature), adapt it
minimally. Run the plan's verification commands and fix failures. Finish with a short summary of what you changed and the
test results."""

CHECK_PROMPT = """The implementer has finished. Its summary:
{summary}

The diff against the base:
```diff
{diff}
```
Check it against the task and your plan: anything missing, wrong or broken? Fix it directly and run the tests you need. If
everything is right, change nothing. Finish with a short summary."""


def run_plan_exec(h, w, prompt):
    """Opus plans (no edits), a cheap model executes the plan, the same Opus session checks the result and fixes gaps.
    plan-haiku: Haiku 5.5 high on the claude CLI (subscription only); plan-ds: DeepSeek V4.1 Flash max on tazuna's own loop."""
    import uuid
    model, effort = model_effort(h)
    base = base_name(h)
    sid, out, costs = str(uuid.uuid4()), dict(inp=0, cache_w=0, cache_r=0, out=0, turns=0), {}

    def add(d, key):
        u = d.get("usage") or {}
        out["inp"] += u.get("input_tokens", 0); out["cache_w"] += u.get("cache_creation_input_tokens", 0)
        out["cache_r"] += u.get("cache_read_input_tokens", 0); out["out"] += u.get("output_tokens", 0)
        out["turns"] += d.get("num_turns", 0)
        costs[key] = d.get("total_cost_usd", 0)

    def claude(text, mdl, eff, sess, cfg, key):
        cmd = ["claude", "-p", text, "--model", mdl, "--effort", eff, "--output-format", "stream-json", "--verbose",
               "--dangerously-skip-permissions", *sess]
        r = sh(cmd, w, timeout=TIMEOUT, env=env_for("cc", CLAUDE_CONFIG_DIR=cfg))
        d = sum_results(r.stdout)
        if d is None:
            raise RuntimeError(f"{key} rc={r.returncode}: {(r.stdout + r.stderr)[-600:]}")
        add({"usage": {"input_tokens": d["inp"], "cache_creation_input_tokens": d["cache_w"], "cache_read_input_tokens": d["cache_r"],
                       "output_tokens": d["out"]}, "num_turns": d["turns"], "total_cost_usd": d["reported_cost"]}, key)
        return d["final"]

    with tempfile.TemporaryDirectory() as cfg, tempfile.TemporaryDirectory() as t:
        plan = claude(f"{prompt}\n\n{PLAN_PROMPT}", model, effort, ["--session-id", sid], cfg, "plan")
        task = EXEC_PROMPT.format(task=prompt, plan=plan)
        if base == "plan-ds":
            pf = Path(t) / "prompt.txt"
            pf.write_text(task)
            r = sh([str(HARNESS_BIN), "--run", str(pf), "--model", "deepseek-v4.1-flash", "--effort", "max",
                    "--data", "any", "--provider", "https://api.cheaperinference.com/v1", "--key-env", "CHEAPER_INFERENCE_API_KEY"],
                   w, timeout=TIMEOUT, env=env_for("cc"))
            try:
                d = json.loads(r.stdout.strip().splitlines()[-1])
            except (IndexError, json.JSONDecodeError):
                raise RuntimeError(f"exec rc={r.returncode}: {(r.stdout + r.stderr)[-600:]}")
            add(d, "exec")
            summary = d.get("result") or ""
        else:
            summary = claude(task, "claude-haiku-5-5", "high", [], cfg, "exec")
        precheck = capture_diff(w)
        final = claude(CHECK_PROMPT.format(summary=summary[-4000:], diff=precheck[:30000]), model, effort, ["--resume", sid], cfg, "check_total")
    # the resumed planner session reports a running total: plan + check
    costs["check"] = costs.pop("check_total") - costs["plan"]
    return dict(**out, reported_cost=sum(costs.values()), final=final, plan=plan, precheck_diff=precheck,
                phase_cost={k: round(v, 4) for k, v in costs.items()})


HARNESSES = {"harness": run_harness, "plan-haiku": run_plan_exec, "plan-ds": run_plan_exec, "tazuna": run_harness, "tazuna-instr": run_harness, "tazuna-repo": run_harness, "tazuna-repolean": run_harness, "tazuna-lean": run_harness, "tazuna-diag": run_harness, "tazuna-review": run_harness, "tazuna-opusrev": run_harness, "tazuna-ttl5m": run_harness, "tazuna-repomap": run_harness, "tazuna-explorer": run_harness, "tazuna-explorerhk": run_harness, "tazuna-dsexplorer": run_harness, "tazuna-noexplorer": run_harness, "tazuna-noboss": run_harness, "tazuna-nbnoexp": run_harness, "tazuna-nbexplight": run_harness, "tazuna-nbstrict": run_harness, "bare-sub": run_bare_sub, "tazuna-nbnocover": run_harness, "tazuna-nbdirect": run_harness, "tazuna-nbnarrow": run_harness, "tazuna-nbwide": run_harness, "tazuna-nbnotest": run_harness, "tazuna-nbplain": run_harness, "tazuna-nbscope2": run_harness, "tazuna-ownqwcnc": run_harness, "tazuna-nbquick": run_harness, "tazuna-nbcm": run_harness, "cc-ctxmode": run_cc, "tazuna-chat": run_harness, "tazuna-ownsubxchat": run_harness, "tazuna-ownmisv": run_harness, "tazuna-ownqwc": run_harness, "tazuna-ownqwckt": run_harness, "tazuna-ownqwcdn": run_harness, "tazuna-owngpt": run_harness, "tazuna-ownqwcr": run_harness, "tazuna-ownqwcrvi": run_harness, "tazuna-ownqwcrng": run_harness, "tazuna-ownmisvnr": run_harness, "tazuna-ownmisvsa": run_harness, "tazuna-owndvn": run_harness, "tazuna-owndvnph": run_harness, "tazuna-owndvnsi": run_harness, "tazuna-owndvnfi": run_harness, "tazuna-ownmisvsi": run_harness, "tazuna-ownmisvfi": run_harness, "tazuna-ownqwcsr": run_harness, "tazuna-ownqwcrsr": run_harness, "tazuna-ownmisvcmp": run_harness, "tazuna-ownmisvprec": run_harness, "tazuna-ownmisvrev": run_harness, "tazuna-ownsubxans": run_harness, "tazuna-nobossfc": run_harness, "tazuna-nobossnx": run_harness, "tazuna-nobossnts": run_harness, "tazuna-nobosswt": run_harness, "tazuna-nobossca": run_harness, "tazuna-nobossrc": run_harness, "tazuna-rtall": run_harness, "tazuna-rtcore": run_harness, "tazuna-rtk": run_harness, "tazuna-rtbatch": run_harness, "tazuna-tscope": run_harness, "tazuna-hts": run_harness, "tazuna-lsn": run_harness, "tazuna-hist": run_harness, "tazuna-rev": run_harness, "tazuna-lhr": run_harness, "tazuna-tsson": run_harness, "tazuna-tslow": run_harness, "tazuna-hnts": run_harness, "tazuna-bhmed": run_harness, "tazuna-bhts": run_harness, "tazuna-besc": run_harness, "tazuna-bhhigh": run_harness, "tazuna-bhxhigh": run_harness, "tazuna-leanopus": run_harness, "tazuna-bpick": run_harness, "tazuna-tester": run_harness, "tazuna-fablerev": run_harness, "tazuna-own": run_harness, "tazuna-owndsk": run_harness, "tazuna-ownmis": run_harness, "tazuna-ownmisv": run_harness, "tazuna-owndskr": run_harness, "tazuna-ownbatch": run_harness, "tazuna-ownel": run_harness, "tazuna-ownapx": run_harness, "tazuna-ownuno": run_harness, "tazuna-ownunorev": run_harness, "tazuna-ownmrt": run_harness, "tazuna-ownshnds": run_harness, "tazuna-ownshngpt": run_harness, "tazuna-ownshn": run_harness, "tazuna-ownsub": run_harness, "tazuna-ownsubla": run_harness, "tazuna-ownsubl1": run_harness, "tazuna-ownsubl4": run_harness, "tazuna-ownsubhk": run_harness, "tazuna-ownsubglm": run_harness, "tazuna-ownsubglmf": run_harness, "tazuna-ownsubm": run_harness, "tazuna-ownsubgate": run_harness, "opencode": run_opencode, "tazuna-ownsubmbest2": run_best2, "tazuna-ownsubxbest2": run_best2, "tazuna-ownsubgp": run_harness, "tazuna-ownsubx": run_harness, "tazuna-ownsubxs": run_harness, "tazuna-ownsubxni": run_harness, "tazuna-ownsubxsb": run_harness, "tazuna-ownsubxp2": run_harness, "tazuna-ownsubxa2": run_harness, "tazuna-ownsubxr": run_harness, "tazuna-ownsubxrev": run_harness, "tazuna-ownsubxopus": run_harness, "tazuna-reviewed": run_harness, "tazuna-ownsubxp3": run_harness, "tazuna-ownsubxtn": run_harness, "tazuna-ownsubxts": run_harness, "tazuna-ownsubxca": run_harness, "tazuna-ownsubxas": run_harness, "tazuna-ownsubxtf": run_harness, "tazuna-ownsubxbl": run_harness, "tazuna-ownsubxsr": run_harness, "tazuna-ownsubxth": run_harness, "tazuna-ownsubxjg": run_harness, "tazuna-ownsubmm": run_harness, "tazuna-ownbeat": run_harness, "tazuna-ownapxfree": run_harness, "tazuna-ownelide": run_harness, "tazuna-ownplan": run_harness, "tazuna-ownboth": run_harness, "tazuna-boss": run_harness, "tazuna-lensrev": run_harness, "tazuna-bossrev": run_harness, "tazuna-advisor": run_harness, "tazuna-bosssonnet": run_harness, "tazuna-cascade": run_harness, "tazuna-handmed": run_harness, "tazuna-handhigh": run_harness, "tazuna-bash8k": run_harness, "tazuna-noverify": run_harness, "tazuna-nocap": run_harness, "tazuna-route": run_harness, "cc-mid-jg": run_cc, "codex": run_codex, "vibe": run_vibe, "dsh": run_dsh, "dsh-sub": run_dsh_sub, "kiro": run_kiro, "codexsub": run_codex_sub, "empryo": run_empryo, "pi": run_pi_family, "pi-sub": run_pi_sub, "kimi-sub": run_kimi_sub, "omp-sub": run_omp_sub, "opencode-sub": run_opencode_sub, "pi-misv": run_pi_sub, "omp-misv": run_omp_sub, "opencode-misv": run_opencode_sub, "omp-dvn": run_omp_dvn, "pi-mfr": run_pi_sub, "pi-caf": run_pi_sub, "omp-caf": run_omp_sub, "opencode-caf": run_opencode_sub, "tazuna-owncaf": run_harness, "tazuna-owncafph": run_harness, "tazuna-owncafrt": run_harness, "omp-mfr": run_omp_sub, "opencode-mfr": run_opencode_sub, "tazuna-ownmfr": run_harness, "cmd-sub": run_cmd_sub, "pi-qwc": run_pi_sub, "omp-qwc": run_omp_sub, "opencode-qwc": run_opencode_sub, "omp": run_pi_family, "omo": run_pi_family, "hermes": run_hermes, "freehand-qwc": run_freehand, "freehand-gpt": run_freehand,
             "cc": run_cc, "cc-lean": run_cc, "cc-mid": run_cc, "cc-ecc": run_cc, "cc-superpowers": run_cc, "cc-caveman": run_cc,
             "cc-graphify": run_cc, "cc-gstack": run_cc, "cc-allplugins": run_cc}


# ---------------------------------------------------------------- runner

def norm_cost(r):
    return sum(r[k] * PRICE[k] for k in PRICE) / 1e6


GUARD_DIR = Path(__file__).resolve().parent.parent  # bench/


def stop_file():
    """BENCH_STOP_FILE: a round's own stop (2026-12-12): once it exists, no new job starts and the round ends, while
    another round under the same guard (the shared PAUSE and ABORT) keeps going."""
    f = os.environ.get("BENCH_STOP_FILE")
    if f and Path(f).exists():
        raise SystemExit(f"stop file {f}")


def wait_gate():
    stop_file()
    if os.environ.get("BENCH_GATE") == "state":  # gate on the guard's meter reading, ignore the PAUSE file
        pause_at = float(os.environ.get("GUARD_PAUSE_AT", 85))
        while True:
            if (GUARD_DIR / "ABORT").exists():
                raise SystemExit("guard abort")
            try:
                s = json.loads((GUARD_DIR / "guard.state.json").read_text())
                # each limit with headroom for the runs already in flight (a run moves the 5h window ~3%, the week ~0.3%)
                fh, wk = s.get("five_hour", s["util"]), s.get("seven_day", s["util"])
                # a reading taken before its window reset belongs to the old window: no call has reported the new one
                # yet (2026-11-03: 64% shown four minutes after the 5-hour reset; 2026-10-31: a queue skipped everything)
                if fh >= wk and datetime.fromisoformat(s.get("reset", "9999-01-01T00:00:00+00:00")).timestamp() < time.time():
                    fh = 0
                if fh < pause_at and wk < float(os.environ.get("GUARD_WEEK_AT", 95)) and time.time() - s["at"] < 600:
                    return
                fresh = time.time() - s["at"] < 600  # a stale reading (guard just started) means wait, not skip
                if os.environ.get("BENCH_GATE_EXIT") and fresh:  # over the limit: skip the job instead of waiting for the reset
                    raise SystemExit(f"usage gate: 5h {fh}%, week {wk}%")
            except (OSError, ValueError, KeyError):
                pass
            time.sleep(30)
    while (GUARD_DIR / "PAUSE").exists():
        if (GUARD_DIR / "ABORT").exists():
            raise SystemExit("guard abort")
        stop_file()
        time.sleep(30)
    if (GUARD_DIR / "ABORT").exists():
        raise SystemExit("guard abort")


def base_name(h):
    """'tazuna-repo-v10@model:effort' -> 'tazuna-repo': a -vNN suffix labels a tazuna version, same flags."""
    return re.sub(r"-v\d+[a-z]*$", "", h.split("@")[0])  # a letter after the number: another arm of that version


def runner(h):
    return run_cc if h.startswith("cc") else HARNESSES[base_name(h)]


WARM = BENCH_HOMES / "gocache-warm"
_WARM_LOCKS = collections.defaultdict(threading.Lock)


def warm_gocache(task):
    """A Go build cache for `task`, built once at its base commit before any agent runs (2026-12-13): every run started
    on an empty cache and built Go from cold, six at once took the Mac to a load of 100 on 18 cores, and minutes and
    time-outs carried the load. Compiled here: the base's packages and their test binaries (`go test -run '^$' ./...`),
    never the hidden tests, so it holds nothing a run could learn from; each run gets a copy of its own. None for a task
    that is not a Go module, or with BENCH_COLD_GOCACHE=1 (the old behaviour, for comparisons with earlier rounds)."""
    if os.environ.get("BENCH_COLD_GOCACHE"):
        return None
    g = json.loads((task / "git.json").read_text())
    if subprocess.run(["git", "-C", repo_path(g["repo"]), "cat-file", "-e", f"{g['base']}:go.mod"], capture_output=True).returncode:
        return None
    d, stamp = WARM / task.name, WARM / f"{task.name}.done"
    with _WARM_LOCKS[task.name]:
        if stamp.exists() and stamp.read_text().strip() == g["base"]:
            return d
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True)
        t0 = time.time()
        with tempfile.TemporaryDirectory(prefix=f"warm-{task.name}-") as w:
            w = Path(w)
            prev = getattr(_TL, "gocache", None)
            _TL.gocache = str(d)  # setup_workdir's own go commands (module downloads) fill it too
            try:
                setup_workdir(task, w)
                env = {**os.environ, **cur_go_env()}
                env.pop("BENCH_JAIL", None)
                # the packages the grading tests (hidden_cmd, suite_cmd), not ./...: hugo's whole tree made a 15 GB cache, and
                # a first compile saved 4-7 s either way (2026-12-13: hugo 12 to 8 s, terraform 13 to 6 s)
                pkgs = " ".join(dict.fromkeys(re.findall(r"\s(\./[^\s'\"]+)", " " + g.get("hidden_cmd", "") + " " + g.get("suite_cmd", "")))) or "./..."
                r = subprocess.run(f"go test -count=1 -run '^$' {pkgs} >/dev/null 2>&1", cwd=w, shell=True, env=env, timeout=2400)
            finally:
                _TL.gocache = prev
        stamp.write_text(g["base"] + "\n")
        log(f"{task.name}: warm Go build cache in {time.time() - t0:.0f}s ({sum(f.stat().st_size for f in d.rglob('*') if f.is_file()) / 1e9:.1f} GB)")
        return d


def run_job(task, h, i):
    # a build cache of its own for every run, gone after it (BENCH_SHARED_GOCACHE=1 for the old shared one): the hidden
    # tests compile into the cache after each run, and DeepSeek runs found their names in the shared one with `strings`
    # (tazuna, pi and OMP on hugo and k6, 2026-11-12); a run's /tmp is its own in the jail, so no run sees another's.
    # Since 2026-12-13 it starts as a copy of the task's warm cache (warm_gocache): a clone on APFS, near instant
    if not os.environ.get("BENCH_SHARED_GOCACHE"):
        _TL.gocache = tempfile.mkdtemp(prefix="gocache-")
        warm = warm_gocache(task)
        if warm:
            clone = ["cp", "-c", "-R"] if sys.platform == "darwin" else ["cp", "-a", "--reflink=auto"]
            subprocess.run([*clone, f"{warm}/.", _TL.gocache], capture_output=True)
    try:
        return _run_job(task, h, i)
    finally:
        if getattr(_TL, "jailtmp", None):  # sh()'s TMPDIR for the jailed run
            shutil.rmtree(_TL.jailtmp, ignore_errors=True)
            _TL.jailtmp = None
        if getattr(_TL, "gocache", None):
            subprocess.run(["chmod", "-R", "u+w", _TL.gocache], capture_output=True)
            shutil.rmtree(_TL.gocache, ignore_errors=True)
            _TL.gocache = None


def _run_job(task, h, i):
    wait_gate()
    _TL.gomod = BENCH_HOMES / "gomod" / task.name
    g = json.loads((task / "git.json").read_text())
    _TL.gowork = subprocess.run(["git", "-C", repo_path(g["repo"]), "cat-file", "-e", f"{g['base']}:go.work"], capture_output=True).returncode == 0
    for attempt in range(8):
        # no ":" in the path (from a label's effort): pnpm refuses it, as the PATH delimiter (Astro tasks, 2026-11-12)
        with tempfile.TemporaryDirectory(prefix=f"rw-{task.name}-{h.replace(':', '~')}-", ignore_cleanup_errors=True) as d:
            w = Path(d).resolve()
            _TL.jailtmp = f"{w}.tmp"
            try:
                setup_workdir(task, w)
                t0 = time.time()
                # a follow-up task's second message goes to harnesses that can hold a session over two messages (ours,
                # OpenCode, pi and OMP on SubRouter); another raises TypeError, so the run fails rather than answering only
                # the first
                then = (task / "followup.txt").read_text() if (task / "followup.txt").exists() else None
                r = runner(h)(h, w, (task / "prompt.txt").read_text(), **({"then": then} if then else {}))
                r["secs"] = round(time.time() - t0, 1)
                # a run that never reached the model is a failure to run, not a result: Freehand on a ChatGPT sign-in its
                # jail could not read exited cleanly with 0 calls and was scored as an empty diff (2026-12-08)
                if not r.get("turns") and not r.get("out"):
                    raise RuntimeError("no model call made")
                diff = capture_diff(w)
                r["passed"], r["total"], r["regress"] = hidden_score(task, w)
                break
            except Exception as e:
                # a time limit says so first (its message is the whole jailed command line, cut before "timed out")
                msg = f"timeout after {e.timeout:.0f}s" if isinstance(e, subprocess.TimeoutExpired) else str(e)
                if LIMIT_RE.search(msg) and attempt < 7:
                    log(f"{task.name} {h} r{i}: limit hit, sleeping 15m ({msg[:150]})")
                    time.sleep(900)
                    continue
                log(f"{task.name} {h} r{i}: ERROR {msg[:600]}")
                try:  # a run stopped by its budget or timeout keeps its work (judge.py reads it under JUDGE_PARTIAL=1)
                    out = RUNS / task.name
                    out.mkdir(parents=True, exist_ok=True)
                    (out / f"{fname(h)}-r{i}.diff.partial").write_text(capture_diff(w))
                except Exception:
                    pass
                return
    out = RUNS / task.name
    out.mkdir(parents=True, exist_ok=True)
    (out / f"{fname(h)}-r{i}.diff").write_text(diff)
    (out / f"{fname(h)}-r{i}.final.txt").write_text(r.pop("final"))
    model, effort = model_effort(h)
    cost = r["reported_cost"] if "@" in h else norm_cost(r)  # sweep: Claude Code's own per-model pricing
    row = dict(task=task.name, harness=h, run=i, model=model, effort=effort, cost=round(cost, 4), ts=int(t0), **r)
    with LOCK:
        with RESULTS.open("a") as f:
            f.write(json.dumps(row) + "\n")
    log(f"{task.name:<28} {h:<8} r{i}: {r['passed']}/{r['total']} suite_fail={r['regress']} {r['secs']}s "
        f"turns={r['turns']} in={r['inp'] + r['cache_w'] + r['cache_r']} out={r['out']} {r['out'] / max(1, r['secs']):.1f}tok/s ${row['cost']:.3f}")


def log(msg):
    with LOCK:
        print(time.strftime("%H:%M:%S"), msg, flush=True)


def check():
    ok = True
    for task in sorted(p for p in TASKS.iterdir() if p.is_dir()):
        with tempfile.TemporaryDirectory() as d:
            w = Path(d) / "base"; w.mkdir(); setup_workdir(task, w)
            before = hidden_score(task, w)
            w2 = Path(d) / "sol"; w2.mkdir(); setup_workdir(task, w2)
            sh(["git", "apply", str(task / "solution.patch")], w2).check_returncode()
            after = hidden_score(task, w2)
        (task / "expected.json").write_text(json.dumps({"hidden_total": after[1]}))
        good = before[0] < before[1] and after[0] == after[1] and after[2] == 0
        ok &= good
        print(f"{task.name:<28} base {before[0]}/{before[1]}  solution {after[0]}/{after[1]} suite_fail={after[2]}  "
              f"{'ok' if good else 'BAD'}", flush=True)
    sys.exit(0 if ok else 1)


def rescore(task_names):
    """Re-run hidden + suite scoring from saved diffs (after a task's scoring changes)."""
    rows = [json.loads(l) for l in RESULTS.read_text().splitlines()]

    def one(r):
        task = TASKS / r["task"]
        with tempfile.TemporaryDirectory() as d:
            w = Path(d)
            setup_workdir(task, w)
            diff = RUNS / r["task"] / f"{fname(r['harness'])}-r{r['run']}.diff"
            ap = sh(["git", "apply", "--whitespace=nowarn", str(diff)], w)
            if ap.returncode:
                raise RuntimeError(f"apply failed {diff}: {ap.stderr[-300:]}")
            r["passed"], r["total"], r["regress"] = hidden_score(task, w)
        log(f"{r['task']} {r['harness']} r{r['run']}: {r['passed']}/{r['total']} suite_fail={r['regress']}")

    with ThreadPoolExecutor(8) as ex:
        list(ex.map(one, [r for r in rows if r["task"] in task_names]))
    RESULTS.write_text("".join(json.dumps(r) + "\n" for r in rows))


def summarize(rows):
    hs = sorted({r["harness"] for r in rows})
    print(f"{'task':<28} {'harness':<8} {'n':>2} {'pass':>5} {'all':>4} {'sfail':>5} {'secs':>6} {'turns':>5} "
          f"{'in_total':>9} {'hit':>4} {'out':>6} {'tok/s':>5} {'cost$':>7}")
    for task in sorted({r["task"] for r in rows}) + ["ALL"]:
        for h in hs:
            rs = [r for r in rows if r["harness"] == h and task in ("ALL", r["task"])]
            if not rs:
                continue
            med = lambda k: statistics.median(r[k] for r in rs)
            tot = [r["inp"] + r["cache_w"] + r["cache_r"] for r in rs]
            print(f"{task:<28} {h:<8} {len(rs):>2} {sum(r['passed'] for r in rs) / max(1, sum(r['total'] for r in rs)):>5.0%} "
                  f"{sum(r['passed'] == r['total'] for r in rs) / len(rs):>4.0%} {sum(r['regress'] or 0 for r in rs):>5} "
                  f"{med('secs'):>6.0f} {med('turns'):>5.0f} {statistics.median(tot):>9.0f} "
                  f"{sum(r['cache_r'] for r in rs) / max(1, sum(tot)):>4.0%} {med('out'):>6.0f} "
                  f"{statistics.median(r['out'] / max(1, r['secs']) for r in rs):>5.1f} {med('cost'):>7.3f}")
        print()
    print("pass = hidden PR tests passed; all = runs passing every hidden test; sfail = runs whose package suite failed;\n"
          "tok/s = output tokens / wall-clock seconds of the whole run (model, tools, tests);\n"
          "cost = tokens x Sonnet 5.5 list price (same table for every harness)")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--summary", action="store_true")
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--workers", type=int, default=8)
    ap.add_argument("--harness", default="pi,omp,omo,hermes,empryo,cc,cc-lean,cc-mid")
    ap.add_argument("--tasks", default="")
    ap.add_argument("--rescore", default="", help="comma-separated tasks to rescore from saved diffs")
    ap.add_argument("--skip", default="", help="comma-separated task/harness/run jobs to skip (e.g. in flight elsewhere)")
    a = ap.parse_args()
    if a.check:
        check()
    if a.rescore:
        return rescore(a.rescore.split(","))
    if a.summary:
        return summarize([json.loads(l) for l in RESULTS.read_text().splitlines()])
    if "cc" in a.harness and not os.environ.get("CLAUDE_CODE_OAUTH_TOKEN"):
        sys.exit("CLAUDE_CODE_OAUTH_TOKEN not set")
    done = {(r["task"], r["harness"], r["run"]) for r in map(json.loads, RESULTS.read_text().splitlines())} if RESULTS.exists() else set()
    done |= {(t, h, int(i)) for t, h, i in (s.split("/") for s in a.skip.split(",") if s)}
    tasks = [t for t in sorted(p for p in TASKS.iterdir() if p.is_dir()) if not a.tasks or t.name in a.tasks.split(",")]
    hs = a.harness.split(",")
    # interleave: run index outer, then task, then harness (rotated) so every harness progresses evenly
    jobs = [(t, hs[(j + k) % len(hs)], i) for i in range(a.runs) for k, t in enumerate(tasks) for j in range(len(hs))]
    jobs = [j for j in jobs if (j[0].name, j[1], j[2]) not in done]
    log(f"{len(jobs)} jobs, {a.workers} workers")
    with ThreadPoolExecutor(a.workers) as ex:
        list(ex.map(lambda j: run_job(*j), jobs))
    import leakscan
    leakscan.main()  # flags runs that copied the reference fix; summaries and the judge skip them
    summarize([json.loads(l) for l in RESULTS.read_text().splitlines()])


if __name__ == "__main__":
    main()
