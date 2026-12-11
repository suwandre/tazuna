#!/usr/bin/env python3
"""2026-12-11: a whole agent run's peak memory and CPU (bench/agent_footprint.py, its one tiny Python fix) on the Mac, for
tazuna 0.4.5 and 0.1.235 (built from their tags) on both paths, stock Claude Code, and pi, OMP, OpenCode and Freehand on
the same model as tazuna's own loop: DeepSeek V4.1 Flash 1017 at high on Qwen Cloud's Token Plan (the user has Qwen's
permission for bench use, 2026-12-08). The Claude side runs Haiku 5.5 low through the official claude CLI with the bench
token and an empty config folder (no user plugins or MCP servers in the count). Rivals talk to Qwen directly with their
own OpenAI-compatible support; each gets a fresh config folder, deleted afterwards. Two runs each, one at a time.

  python3 fp_045.py [runs] [label-substring]   -> appends to fp-045.jsonl
"""
import json, os, shutil, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run  # noqa: E402  (pi's own catalog entry for the model: run.pi_entry)

MODEL = "deepseek-v4.1-flash-1017"
URL = "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1"
KEYENV = "QWENCLOUD_TOKEN_PLAN_API_KEY"
FOOT = str(HERE.parent / "agent_footprint.py")
OUT = HERE / "fp-045.jsonl"
BINS = {v: str(Path.home() / f"bench-homes/tz-src-v{t}/target/release/tazuna") for v, t in (("0.4.5", "045"), ("0.1.235", "1235"))}


def keys():
    env = dict(os.environ)
    env[KEYENV] = json.load(open(Path.home() / ".config/tazuna/keys.json"))[KEYENV]
    for line in (Path.home() / ".bench-token").read_text().splitlines():
        if line.startswith("export CLAUDE_CODE_OAUTH_TOKEN="):
            env["CLAUDE_CODE_OAUTH_TOKEN"] = line.split("=", 1)[1].strip().strip('"')
    return env


def setups(tmp, key):
    """(label, agent_footprint argv, env changes), each config in its own folder under tmp."""
    out = []
    for v, b in BINS.items():
        out.append((f"tazuna {v} own loop", [b, "--data", "any", "--provider", URL, "--key-env", KEYENV, "--model", MODEL,
                                              "--effort", "high", "--no-escalate"], {"TAZUNA_PRICE": "0,0,0"}))
        out.append((f"tazuna {v} on the claude CLI", [b, "--model", "claude-haiku-5-5", "--effort", "low"], {}))
    out.append(("Claude Code", ["--cmd", "claude", "-p", "{prompt}", "--model", "claude-haiku-5-5", "--effort", "low",
                                "--dangerously-skip-permissions", "--no-session-persistence"], {}))
    # pi: its own DeepSeek catalog entry with only the URL and model id changed (as run.py's pi-sub). pi takes apiKey
    # literally (an env name got a 401, where OMP resolves it), so the key goes into this temporary file, owner-only
    pi = Path(tmp, "pi"); pi.mkdir()
    (pi / "models.json").write_text(json.dumps({"providers": {"qwc": {"baseUrl": URL, "apiKey": key, "models": [run.pi_entry(MODEL)]}}}))
    os.chmod(pi / "models.json", 0o600)
    out.append(("pi", ["--cmd", "pi", "-p", "{prompt}", "--no-session", "--thinking", "high", "--provider", "qwc", "--model", MODEL],
                {"PI_CODING_AGENT_DIR": str(pi), "PI_TELEMETRY": "0", "PI_SKIP_VERSION_CHECK": "1"}))
    # OMP: the same entry with OMP's OpenAI thinking format (as run.py's omp-sub)
    omp = Path(tmp, "omp"); omp.mkdir()
    e = run.pi_entry(MODEL)
    e.setdefault("compat", {})["thinkingFormat"] = "openai"
    e["compat"].pop("requiresReasoningContentOnAssistantMessages", None)
    (omp / "models.yml").write_text(json.dumps({"providers": {"qwc": {"baseUrl": URL, "apiKey": KEYENV, "api": "openai-completions", "models": [e]}}}))
    out.append(("OMP", ["--cmd", "omp", "-p", "--no-session", "--thinking", "high", "--model", f"qwc/{MODEL}", "--approval-mode", "yolo", "{prompt}"],
                {"PI_CODING_AGENT_DIR": str(omp)}))
    # OpenCode: an OpenAI-compatible provider (as run.py's opencode-sub), its data in a folder of its own
    oc = {"provider": {"qwc": {"npm": "@ai-sdk/openai-compatible", "name": "qwc", "options": {"baseURL": URL, "apiKey": "{env:%s}" % KEYENV},
                               "models": {MODEL: {"name": MODEL, "reasoning": True, "tool_call": True, "options": {"reasoningEffort": "high"}}}}}}
    out.append(("OpenCode", ["--cmd", "opencode", "run", "--standalone", "--auto", "--format", "json", "-m", f"qwc/{MODEL}", "{prompt}"],
                {"OPENCODE_CONFIG_CONTENT": json.dumps(oc), "OPENCODE_DISABLE_AUTOUPDATE": "1", "XDG_DATA_HOME": str(Path(tmp, "oc"))}))
    # Freehand: Chat Completions on Qwen (as run.py's freehand-qwc), a home of its own
    out.append(("Freehand", ["--cmd", run.FREEHAND, "-p", "{prompt}", "--json", "--provider", "openai-chat", "--api-base", URL,
                             "--api-key-env", KEYENV, "--model", MODEL, "--effort", "high"], {"FREEHAND_HOME": str(Path(tmp, "fh"))}))
    return out


def version(label):
    cmd = {"Claude Code": ["claude", "--version"], "pi": ["pi", "--version"], "OMP": ["omp", "--version"],
           "OpenCode": ["opencode", "--version"], "Freehand": [run.FREEHAND, "--version"]}.get(label)
    if not cmd:
        return ""
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
    return (r.stdout or r.stderr).strip().splitlines()[0] if (r.stdout or r.stderr).strip() else ""


def main():
    runs = int(sys.argv[1]) if len(sys.argv) > 1 else 2
    only = sys.argv[2] if len(sys.argv) > 2 else ""
    base = keys()
    with tempfile.TemporaryDirectory(prefix="fp045-") as tmp:
        os.chmod(tmp, 0o700)
        for label, argv, extra in setups(tmp, base[KEYENV]):
            if only and only.lower() not in label.lower():
                continue
            ver = version(label)
            for i in range(runs):
                home = Path(tempfile.mkdtemp(prefix="home-", dir=tmp))
                cfg = Path(tempfile.mkdtemp(prefix="claude-", dir=tmp))
                # a clean HOME and claude config folder; tools that need a cache keep theirs through their own variables
                env = {**base, **extra, "HOME": str(home), "CLAUDE_CONFIG_DIR": str(cfg)}
                if label in ("OpenCode",):  # its provider package is cached in the bench home it ran from before
                    env["HOME"] = str(run.BENCH_HOMES / "opencode-sub")
                r = subprocess.run([sys.executable, FOOT, *argv], capture_output=True, text=True, env=env, timeout=1800)
                try:
                    res = json.loads(r.stdout.strip().splitlines()[-1])
                except (ValueError, IndexError):
                    res = {"error": (r.stdout + r.stderr)[-400:]}
                row = {"setup": label, "version": ver, "run": i, "machine": "mac", "result": res}
                with open(OUT, "a") as f:
                    f.write(json.dumps(row) + "\n")
                print(json.dumps(row), flush=True)
                shutil.rmtree(home, ignore_errors=True)


if __name__ == "__main__":
    main()
