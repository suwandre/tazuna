#!/usr/bin/env python3
"""Which tokenizer really serves a model? (tokdelta.py URL KEY_ENV [MODEL...] > out.jsonl; no models: every text model
the route lists) 2026-11-30, for the user's question which of Mortera's models are real: a provider can serve a cheaper
model behind a dear one's name. Three calls per model with the same short instruction A, then A+B, then A+B+B. B mixes
German, emoji, Chinese, code identifiers and numbers, which every tokenizer family splits differently. The delta
(A+B minus A) is B's length in the model's own tokenizer: a provider's hidden system prompt and chat template cancel out,
and the second delta must match the first. A model whose delta differs from its trusted route's (Mistral, SubRouter, Qwen
Cloud, the claude CLI) runs on another tokenizer, so it is another model. The reply's shape (model echoed, id prefix,
usage fields, system_fingerprint) is kept too: a proxy often echoes the model it really called. Under a cent per model
on Mortera."""
import concurrent.futures, json, os, re, sys, time, urllib.error, urllib.request

URL, KEY = sys.argv[1].rstrip("/"), os.environ.get(sys.argv[2], "")
A = "Reply with the single word OK and nothing else."
B = ("\n\nDie Quellcode-Überprüfung prüft 1234567 Zeilen; émojis 🙂🚀🧪, 中文字符和标点，日本語のテキスト, "
     "identifiers snake_case_name CamelCaseName kebab-case-name 0x7FFF_FFFF, a run of    spaces,\ttabs, "
     "and 3.14159265358979 ≈ π. Здравствуй, мир! ")
SKIP = re.compile(r"image|video|tts|speech|whisper|embedding|parakeet|seedance|seedream|veo|kling|wan-3|magi|nova-3|kokoro|banana|imagine|jev-omni")


def post(model, text, effort):
    body = {"model": model, "messages": [{"role": "user", "content": text}], "max_tokens": 1024, "stream": False}
    if effort:
        body["reasoning_effort"] = effort
    q = urllib.request.Request(URL + "/chat/completions", data=json.dumps(body).encode(),
                               headers={"Authorization": f"Bearer {KEY}", "Content-Type": "application/json", "User-Agent": "curl/8"})
    t = time.time()
    try:
        with urllib.request.urlopen(q, timeout=120) as r:
            d = json.load(r)
    except urllib.error.HTTPError as e:
        return {"error": f"HTTP {e.code} {e.read()[:160].decode(errors='replace')}"}
    except Exception as e:  # noqa: BLE001
        return {"error": repr(e)[:160]}
    d["_s"] = round(time.time() - t, 1)
    return d


def check(m):
    model, effort = m["id"], (m.get("reasoning_efforts") or [None])[0]
    calls = [post(model, A + B * n, effort) for n in (0, 1, 2)]
    if any("error" in c for c in calls) and effort:  # a route that refuses the effort field
        calls = [post(model, A + B * n, None) for n in (0, 1, 2)]
    p = [(c.get("usage") or {}).get("prompt_tokens") for c in calls]
    ok = all(isinstance(x, int) for x in p)
    c0 = next((c for c in calls if "error" not in c), {})
    u = c0.get("usage") or {}
    msg = ((c0.get("choices") or [{}])[0].get("message") or {})
    return {"model": model, "prompt": p, "delta": p[1] - p[0] if ok else None, "delta2": p[2] - p[1] if ok else None,
            "echo": c0.get("model"), "id": re.sub(r"[0-9a-f]{6,}.*", "", str(c0.get("id")))[:24], "fp": c0.get("system_fingerprint"),
            "usage_keys": sorted(u), "out": [(c.get("usage") or {}).get("completion_tokens") for c in calls],
            "reasoning": [((c.get("usage") or {}).get("completion_tokens_details") or {}).get("reasoning_tokens") for c in calls],
            "reply": str(msg.get("content"))[:40], "has_reasoning_text": bool(msg.get("reasoning_content") or msg.get("reasoning")),
            "s": [c.get("_s") for c in calls], "errors": sorted({c["error"] for c in calls if "error" in c})}


if __name__ == "__main__":
    if len(sys.argv) > 3:
        # MODEL:effort; OpenRouter's ":free" is part of the id
        cut = lambda x: x.rsplit(":", 1) if x.rsplit(":", 1)[-1] in ("none", "minimal", "low", "medium", "high", "xhigh", "max") else (x, None)
        models = [{"id": cut(x)[0], "reasoning_efforts": [cut(x)[1]] if cut(x)[1] else None} for x in sys.argv[3:]]
    else:
        q = urllib.request.Request(URL + "/models", headers={"Authorization": f"Bearer {KEY}", "User-Agent": "curl/8"})
        models = [m for m in json.load(urllib.request.urlopen(q, timeout=60))["data"]
                  if not SKIP.search(m["id"]) and (m.get("architecture") or {}).get("output_modalities", ["text"]) == ["text"]]
    with concurrent.futures.ThreadPoolExecutor(8) as ex:
        for f in concurrent.futures.as_completed([ex.submit(check, m) for m in models]):
            print(json.dumps(f.result(), ensure_ascii=False), flush=True)
