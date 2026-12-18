#!/usr/bin/env python3
"""Probe one Antseed seller before any run is paid on it (docs/WORKING.md, Money): identity, cache rate on an agent-like
conversation, a long reasoning call with tools, effort levels, a streamed reply's usage, and what each call was billed
against the seller's price. 2026-12-18, after Antseed joined the providers.

    antseedprobe.py MODEL PEER_ID [REF_PEER ...]   -> bench/antseedprobe.jsonl, and a summary

Every call is pinned to the seller (<peer>@<model> on the gateway at localhost:8379, ANTSEED_API_KEY from the
environment or ~/.config/tazuna/keys.json) with one session key. Identity: the same fixed text to the seller and to
REF_PEERs (other sellers of the model); a model's tokenizer counts it the same way on every honest seller, so another
count means another model or added text. Billing: the gateway's own ledger (~/.antseed/gateway/gateway.db, read only)
per request, against price x tokens and the `estimated_cost` the reply carried. Stops past MAX_USD of reported cost."""
import json, os, sqlite3, sys, time, urllib.error, urllib.request, uuid
from pathlib import Path

# ANTSEED_URL=http://127.0.0.1:8377/v1: the keyless local buyer, for free sellers (no key cap; billing not checked)
GATEWAY = os.environ.get("ANTSEED_URL", "http://localhost:8379/v1")
MAX_USD = 0.10
HERE = Path(__file__).resolve().parent
SRC = HERE.parent / "src"
OUT = HERE / "antseedprobe.jsonl"
DB = Path.home() / ".antseed/gateway/gateway.db"
TEXT = ("Fingerprint check. Repeat nothing; answer with the single word OK.\n"
        + "Die Quellcode-Überprüfung prüft 1234567 Zeilen, émojis 🙂🚀, 中文字符, and identifiers like snake_case_name, "
        "CamelCaseName, kebab-case-name, 0x7FFF_FFFF,  non-breaking spaces and tabs\tinside.\n") * 3
TOOL = {"type": "function", "function": {"name": "bash", "description": "Run a shell command in the repository and return its output.",
        "parameters": {"type": "object", "properties": {"command": {"type": "string"}}, "required": ["command"]}}}
PUZZLE = ("A ladder 10 m long leans on a wall; its foot slides away at 0.5 m/s. How fast does the top slide down when the "
          "foot is 6 m from the wall? Give the number only.")

MODEL, PEER, REFS = sys.argv[1], sys.argv[2], sys.argv[3:]
KEY = os.environ.get("ANTSEED_API_KEY") or json.load(open(Path.home() / ".config/tazuna/keys.json"))["ANTSEED_API_KEY"]
SESSION = str(uuid.uuid4())
spent = 0.0
rows = []


def post(body, peer=PEER, stream=False):
    """One call pinned to `peer`: (reply or error, response headers, seconds)."""
    global spent
    body = {**body, "model": f"{peer}@{MODEL}"}
    if stream:
        body |= {"stream": True, "stream_options": {"include_usage": True}}
    q = urllib.request.Request(f"{GATEWAY}/chat/completions", json.dumps(body).encode(), {
        "Authorization": f"Bearer {KEY}", "Content-Type": "application/json", "x-session-affinity": SESSION, "User-Agent": "antseedprobe"})
    t = time.time()
    try:
        with urllib.request.urlopen(q, timeout=600) as r:
            h = {k.lower(): v for k, v in r.headers.items()}
            if not stream:
                out = json.load(r)
            else:
                out, text, reasoning = {"chunks": 0}, "", ""
                for line in r:
                    line = line.decode().strip()
                    if not line.startswith("data:") or line == "data: [DONE]":
                        continue
                    c = json.loads(line[5:])
                    out["chunks"] += 1
                    for ch in c.get("choices") or []:
                        d = ch.get("delta") or {}
                        text += d.get("content") or ""
                        reasoning += d.get("reasoning_content") or ""
                    if c.get("usage"):
                        out["usage"] = c["usage"]
                    out["model"] = c.get("model", out.get("model"))
                out["text"], out["reasoning_chars"] = text, len(reasoning)
    except urllib.error.HTTPError as e:
        return {"error": f"HTTP {e.code} {e.read()[:200]!r}"}, {}, round(time.time() - t, 1)
    except Exception as e:  # noqa: BLE001
        return {"error": repr(e)[:200]}, {}, round(time.time() - t, 1)
    spent += float((out.get("usage") or {}).get("estimated_cost") or 0)
    return out, h, round(time.time() - t, 1)


def usage(r):
    u = r.get("usage") or {}
    det = u.get("prompt_tokens_details") or {}
    cached = det.get("cached_tokens") or u.get("prompt_cache_hit_tokens") or 0
    reasoning = (u.get("completion_tokens_details") or {}).get("reasoning_tokens")
    return {"prompt": u.get("prompt_tokens"), "cached": cached, "out": u.get("completion_tokens"), "reasoning": reasoning,
            "estimated_cost": u.get("estimated_cost")}


def keep(step, r, h, secs, **extra):
    row = {"step": step, "model": MODEL, "peer": h.get("x-antseed-peer-id", "")[:10] or None, "served": r.get("model"),
           "request_id": h.get("x-antseed-request-id"), "secs": secs, "error": r.get("error"), **usage(r), **extra}
    rows.append(row)
    with open(OUT, "a") as f:
        f.write(json.dumps({"ts": int(time.time()), "pinned": PEER, **row}) + "\n")
    print(json.dumps(row), flush=True)
    if spent > MAX_USD:
        sys.exit(f"stopped: ${spent:.4f} reported, past ${MAX_USD}")
    return row


def message(r):
    return ((r.get("choices") or [{}])[0]).get("message") or {}


t0 = int(time.time() * 1000)

# 1. identity: the same text to the seller and to other sellers of the model
for p in [PEER, *REFS]:
    r, h, s = post({"messages": [{"role": "user", "content": TEXT}], "max_tokens": 5}, peer=p)
    keep("identity", r, h, s, asked=p[:10])

# 2. cache: one conversation growing as an agent's does (a system prompt, then a file a turn), tools sent each call
system = "You are a coding agent working in a Rust repository. Context:\n" + (SRC / "live.rs").read_text()[:40000]
msgs = [{"role": "system", "content": system}, {"role": "user", "content": "Review the files I paste, one per turn: one sentence each on what it does."}]
files = ["engine.rs", "models.rs", "session.rs", "mcp.rs", "verify.rs", "accounts.rs", "labels.rs", "oauth.rs"]
for i, f in enumerate(files):
    p = SRC / f
    msgs.append({"role": "user", "content": f"{f}:\n" + (p.read_text()[:16000] if p.exists() else "(missing)")})
    r, h, s = post({"messages": msgs, "tools": [TOOL], "max_tokens": 300, "reasoning_effort": "high"})
    row = keep("cache", r, h, s, turn=i + 1)
    msgs.append({"role": "assistant", "content": message(r).get("content") or "(no reply)"})

# 3. a long reasoning call with tools: it should call bash, with its reasoning, at max
r, h, s = post({"messages": [{"role": "system", "content": "You are a coding agent. Use the bash tool to inspect the repository; never guess file contents."},
                             {"role": "user", "content": "Which function in src/engine.rs decides the price of a model on a provider, and what does it do for Antseed? Start by searching."}],
                "tools": [TOOL], "max_tokens": 8000, "reasoning_effort": "max"})
m = message(r)
keep("tools", r, h, s, finish=((r.get("choices") or [{}])[0]).get("finish_reason"), tool_calls=[c["function"]["name"] + " " + c["function"]["arguments"][:80] for c in m.get("tool_calls") or []],
     reasoning_chars=len(m.get("reasoning_content") or ""))

# 4. effort levels: the same puzzle at each, how much it thinks and whether it is right (0.375)
for e in ["low", "high", "xhigh", "max"]:
    r, h, s = post({"messages": [{"role": "user", "content": PUZZLE}], "max_tokens": 6000, "reasoning_effort": e})
    m = message(r)
    keep("effort", r, h, s, effort=e, answer=(m.get("content") or "")[:40], reasoning_chars=len(m.get("reasoning_content") or ""))

# 5. a streamed reply: its last chunk's usage (cache fields, Antseed's estimated cost)
r, h, s = post({"messages": msgs[:2] + [{"role": "user", "content": "In one sentence: what is this repository?"}], "max_tokens": 200, "reasoning_effort": "high"}, stream=True)
keep("stream", r, h, s, chunks=r.get("chunks"), usage_keys=sorted((r.get("usage") or {}).keys()))

# 6. billing: the gateway's ledger for each request, against price x tokens and the reported estimate
time.sleep(3)
price = None
with urllib.request.urlopen(urllib.request.Request(f"{GATEWAY}/models", headers={"Authorization": f"Bearer {KEY}"}), timeout=30) as resp:
    for mm in json.load(resp)["data"]:
        if mm["id"] == MODEL or MODEL in (mm.get("aliases") or []):
            price = next((p for p in mm["peers"] if p["peerId"] == PEER), None)
db = sqlite3.connect(f"file:{DB}?mode=ro", uri=True)
ledger = {rid: (amt, tin, tcached, tout, served) for rid, amt, tin, tcached, tout, served in db.execute(
    "select g.buyer_request_id, l.amount_usdc, l.input_tokens, l.cached_input_tokens, l.output_tokens, l.served_model "
    "from gateway_requests g left join ledger_entries l on l.request_tag = g.tag where g.started_at >= ?", (t0,))}
print("\nseller price per M:", price and {k: price.get(k) for k in ("inputUsdPerMillion", "cachedInputUsdPerMillion", "outputUsdPerMillion")})
pi, pc, po = ((price or {}).get(k) or 0 for k in ("inputUsdPerMillion", "cachedInputUsdPerMillion", "outputUsdPerMillion"))
tot = {"expected": 0.0, "reported": 0.0, "ledger_raw": 0}
for row in rows:
    if row["error"] or row["step"] == "identity" and row["asked"] != PEER[:10]:
        continue
    exp = ((row["prompt"] or 0) - row["cached"]) * pi / 1e6 + row["cached"] * pc / 1e6 + (row["out"] or 0) * po / 1e6
    led = ledger.get(row["request_id"])
    tot["expected"] += exp
    tot["reported"] += float(row["estimated_cost"] or 0)
    tot["ledger_raw"] += -(led[0] or 0) if led else 0
    print(f"{row['step']:8} prompt {row['prompt']} cached {row['cached']} out {row['out']}: expected ${exp:.7f}, reported {row['estimated_cost']}, "
          f"ledger {led and led[:4]}")
print("totals:", tot, "(ledger amounts are in the gateway's own unit: compare their ratio)")

# summary
cache = [r for r in rows if r["step"] == "cache" and not r["error"] and r["prompt"]]
later = cache[1:]
rate = sum(r["cached"] for r in later) / max(1, sum(r["prompt"] for r in later))
ids = {r["asked"]: r["prompt"] for r in rows if r["step"] == "identity"}
print("\nidentity (prompt tokens for the fixed text):", ids)
print(f"cache rate after the first call: {rate:.1%} over {len(later)} calls ({[round(r['cached'] / r['prompt'], 2) for r in later]})")
print("served as:", sorted({r["served"] for r in rows if r["served"]}), "by:", sorted({r["peer"] for r in rows if r["peer"]}))
print(f"reported spend ${spent:.6f}")
