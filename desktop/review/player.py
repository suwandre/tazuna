"""A stand-in for the claude CLI's stream (`working.py`): it plays what the message names, with claude's own events, and never
goes on the network. "wait 3" answers after 3 s; "retry overloaded 2" fails twice first; "ask 3" asks about three calls at once;
"tool 5" runs one for 5 s and takes the messages waiting then into its turn, as claude does; "same 3" asks three times about one
command; "half" breaks off mid-answer and starts over; "agent 2" has two agents ask; "gone" takes its question back; "die" ends the
process; "fail server_error" gives up; "error limit" ends as claude's own refusals do (ERRORS); anything else answers at once."""
import json, queue, re, sys, threading, time, uuid
out_lock, box, answers, state = threading.Lock(), queue.Queue(), {}, {"stop": False, "n": 0}
SID = "11111111-2222-4333-8444-555555555555"; MODEL = next((sys.argv[i + 1] for i, a in enumerate(sys.argv) if a == "--model"), "claude-sonnet-5-5")
def out(o):
    with out_lock: sys.stdout.write(json.dumps({"session_id": SID, "uuid": str(uuid.uuid4()), **o}) + "\n"); sys.stdout.flush()
def nap(s):
    """Waits; True when the user's stop came meanwhile."""
    end = time.time() + s
    while time.time() < end:
        if state["stop"]: return True
        time.sleep(.02)
    return state["stop"]
U = {"input_tokens": 12, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 9000, "output_tokens": 40}
def ev(e, parent=None): out({"type": "stream_event", "event": e, "parent_tool_use_id": parent})
def begin(parent=None): state["n"] += 1; state["cost"] = state.get("cost", 0) + .01; ev({"type": "message_start", "message": {"id": f"msg_{state['n']}", "model": MODEL, "usage": U}}, parent)
def fold():
    """The messages waiting go into this turn, as claude takes them after a step."""
    took = []
    while not box.empty(): u, m = box.get(); out({"type": "user", "uuid": u, "isReplay": True, "message": {"role": "user", "content": m}}); took.append(m)
    return took
def text(s, parent=None, err=False):
    begin(parent); ev({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}, parent)
    for i in range(0, len(s), 12): ev({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": s[i:i + 12]}}, parent); time.sleep(.01)
    ev({"type": "content_block_stop", "index": 0}, parent); out({"type": "assistant", "parent_tool_use_id": parent, "message": {"id": f"msg_{state['n']}", "model": MODEL, "content": [{"type": "text", "text": s}], "usage": U}, **({"is_api_error_message": True} if err else {})}); ev({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": U}, parent); ev({"type": "message_stop"}, parent)
def calls(cs, parent=None):
    """The calls of one message: (id, tool, input) each."""
    begin(parent)
    for i, (k, name, inp) in enumerate(cs):
        ev({"type": "content_block_start", "index": i, "content_block": {"type": "tool_use", "id": k, "name": name, "input": {}}}, parent); ev({"type": "content_block_delta", "index": i, "delta": {"type": "input_json_delta", "partial_json": json.dumps(inp)}}, parent); ev({"type": "content_block_stop", "index": i}, parent)
        out({"type": "assistant", "parent_tool_use_id": parent, "message": {"id": f"msg_{state['n']}", "model": MODEL, "content": [{"type": "tool_use", "id": k, "name": name, "input": inp}], "usage": U}})
    ev({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": U}, parent); ev({"type": "message_stop"}, parent)
def done(k, what, err=False, parent=None): out({"type": "user", "parent_tool_use_id": parent, "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": k, "content": what, "is_error": err}]}})
def ask(k, name, inp, agent=None):
    """Asks tazuna about a call: (yes, why not); None when the run is stopped first."""
    rid = "perm-" + k; q = answers[rid] = queue.Queue(); out({"type": "control_request", "request_id": rid, "request": {"subtype": "can_use_tool", "tool_name": name, "input": inp, "tool_use_id": k, **({"agent_id": agent} if agent else {})}})
    while True:
        try: a = q.get(timeout=.05); return a.get("behavior") == "allow", a.get("message", "")
        except queue.Empty:
            if state["stop"]: out({"type": "control_cancel_request", "request_id": rid}); return None
def result(ok=True, sub="success", what="", err=None): out({"type": "result", "subtype": sub, "is_error": not ok, "result": what, "num_turns": 1, "duration_ms": int((time.time() - state.get("t", time.time())) * 1000), "duration_api_ms": 800, "total_cost_usd": state.get("cost", 0), "usage": U, "modelUsage": {MODEL: {"inputTokens": 12, "outputTokens": 40, "cacheReadInputTokens": 9000, "cacheCreationInputTokens": 0, "costUSD": .01, "contextWindow": 200000}}, **({"api_error_status": err} if err else {})})
STATUS = {"rate_limit": 429, "overloaded": 529, "server_error": 500, "authentication_failed": 401, "billing_error": 402, "unknown": None}
# claude's own words for a turn it could not run (its CLI 2.1.354)
ERRORS = {"limit": "You've hit your session limit · resets 3pm (Europe/Berlin)", "week": "You've hit your weekly limit · resets Dec 26, 3am (Europe/Berlin)", "spend": "You've hit your monthly spend limit · /usage-credits to raise it",
          "login": "Login expired · Please run /login", "offline": "API Error: Unable to connect to API (ENOTFOUND)", "balance": "Credit balance is too low",
          "model": "There's an issue with the selected model (claude-opus-9). It may not exist or you may not have access to it. Run /model to pick a different model.",
          "orgkey": "Your organization has disabled API key authentication · Unset ANTHROPIC_API_KEY and run /login to sign in with your claude.ai account",
          "full": 'API Error: 529 {"type":"error","error":{"type":"overloaded_error","message":"Overloaded"},"request_id":"req_x"}'}
CMD = ["go test ./...", "rm -rf build", "git push origin main", "npm publish", "curl -X POST https://example.com/hook"]
def play(m):
    state["stop"] = False; state["t"] = time.time(); w = m.split(); n = lambda i, d: float(w[i]) if len(w) > i and re.fullmatch(r"[\d.]+", w[i]) else d
    if w[:1] == ["wait"]:
        if nap(n(1, 3)): return "stopped"
        text(f"Answered after a wait of {n(1, 3):g} s.")
    elif w[:1] == ["think"]:
        begin(); ev({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": ""}})
        if nap(n(1, 3)): return "stopped"
        ev({"type": "content_block_stop", "index": 0}); text("Thought about it.")
    elif w[:1] in (["retry"], ["fail"]):
        kind = w[1]; k = int(n(2, 2)); gap = n(3, 1.5)
        for i in range(1, k + 1):
            out({"type": "system", "subtype": "api_retry", "attempt": i, "max_retries": 10, "retry_delay_ms": gap * 1000, "error_status": STATUS.get(kind), "error": kind, **({"no_response": {"waited_ms": 90000, "retry_wait_ms": 180000}} if kind == "unknown" else {})})
            if nap(gap): return "stopped"
        if w[0] == "fail": out({"type": "assistant", "parent_tool_use_id": None, "is_api_error_message": True, "message": {"id": "err", "model": "<synthetic>", "content": [{"type": "text", "text": f"API Error: {STATUS.get(kind)} {kind}"}]}}); result(False, "success", f"API Error: {STATUS.get(kind)} {kind}", STATUS.get(kind)); return "said"
        text(f"Answered after {k} tries.")
    elif w[:1] == ["error"]: e = ERRORS[w[1]]; out({"type": "assistant", "parent_tool_use_id": None, "is_api_error_message": True, "message": {"id": "err", "model": "<synthetic>", "content": [{"type": "text", "text": e}]}}); result(False, "success", e); return "said"
    elif w[:1] == ["half"]:
        begin(); ev({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}); ev({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "The first half of an answer that"}})
        if nap(1): return "stopped"
        out({"type": "system", "subtype": "api_retry", "attempt": 1, "max_retries": 10, "retry_delay_ms": 2000, "error_status": None, "error": "unknown"})
        if nap(2): return "stopped"
        text("The whole answer, once.")
    elif w[:1] == ["gone"]:
        k = f"toolu_{state['n']}"; calls([(k, "Bash", {"command": "make all"})]); q = answers["perm-" + k] = queue.Queue(); out({"type": "control_request", "request_id": "perm-" + k, "request": {"subtype": "can_use_tool", "tool_name": "Bash", "input": {"command": "make all"}, "tool_use_id": k}})
        if nap(n(1, 2)): return "stopped"
        out({"type": "control_cancel_request", "request_id": "perm-" + k}); done(k, "a hook allowed it"); text("Your hook answered.")
    elif w[:1] == ["die"]: nap(1.5); sys.stderr.write("it crashed\n"); __import__("os")._exit(3)
    elif w[:1] in (["ask"], ["same"]):
        cs = [(f"toolu_{state['n']}_{i}", "Bash", {"command": CMD[0 if w[0] == "same" else i], "description": f"step {i + 1}"}) for i in range(int(n(1, 2)))]; calls(cs); said = {}
        def one(c): said[c[0]] = r = ask(*c); r and (nap(.15), done(c[0], "ran" if r[0] else r[1] or "declined", not r[0]))
        ts = [threading.Thread(target=one, args=(c,)) for c in cs]; [(t.start(), time.sleep(.02)) for t in ts]; [t.join() for t in ts]
        if state["stop"]: return "stopped"
        text("Answers: " + ", ".join("yes" if said[c[0]][0] else "no" for c in cs) + ".")
    elif w[:1] == ["tool"]:
        k = f"toolu_{state['n']}"; calls([(k, "Bash", {"command": f"make all  # {n(1, 5):g} s"})]); r = ask(k, "Bash", {"command": f"make all  # {n(1, 5):g} s"}) if "asked" in w else (True, "")
        if r is not None and not r[0]: done(k, r[1], True); text("Not built."); return "ok"
        if r is None or nap(n(1, 5)): return "stopped"
        done(k, "built"); more = fold(); text("The build is through." + "".join(f" And about “{m}”: noted." for m in more))
    elif w[:1] == ["agent"]:
        cs = [(f"toolu_a{state['n']}_{i}", "Agent", {"description": f"look at part {i + 1}", "prompt": "look", "subagent_type": "Explore"}) for i in range(int(n(1, 2)))]; calls(cs)
        for i, c in enumerate(cs): out({"type": "system", "subtype": "task_started", "task_id": f"a{i}", "tool_use_id": c[0], "description": c[2]["description"], "task_type": "local_agent", "prompt": "look", "subagent_type": "Explore"})
        def one(c, i): k = f"{c[0]}_x"; calls([(k, "Bash", {"command": CMD[i]})], c[0]); r = ask(k, "Bash", {"command": CMD[i]}, f"a{i}"); r and (done(k, "ran" if r[0] else "declined", not r[0], c[0]), text("Seen.", c[0]), out({"type": "system", "subtype": "task_notification", "task_id": f"a{i}", "tool_use_id": c[0], "status": "completed", "output_file": "", "summary": "fine"}), done(c[0], f"Part {i + 1} is fine."))
        ts = [threading.Thread(target=one, args=(c, i)) for i, c in enumerate(cs)]; [t.start() for t in ts]; [t.join() for t in ts]
        if state["stop"]: return "stopped"
        text("Both looked.")
    else: text(f"You said: {m}")
    return "ok"
def runs():
    first = True
    while True:
        u, m = box.get()
        if first: out({"type": "system", "subtype": "init", "model": MODEL, "cwd": ".", "tools": ["Bash", "Agent"], "mcp_servers": [], "permissionMode": "default", "claude_code_version": "2.1.354", "capabilities": ["interrupt_receipt_v1", "interrupt_cancel_queued_v1"]}); first = False
        out({"type": "user", "uuid": u, "isReplay": True, "message": {"role": "user", "content": m}}); how = play(m)
        if how == "stopped": out({"type": "user", "message": {"role": "user", "content": [{"type": "text", "text": "[Request interrupted by user]"}]}}); result(False, "error_during_execution")
        elif how == "ok": result(True, what="ok")
threading.Thread(target=runs, daemon=True).start()
LOG = open(__import__("os").environ["PLAYER_LOG"], "a") if "PLAYER_LOG" in __import__("os").environ else None
for l in sys.stdin:
    if LOG: LOG.write(l); LOG.flush()
    try: e = json.loads(l)
    except ValueError: continue
    if e.get("type") == "user": c = e["message"]["content"]; box.put((e.get("uuid") or str(uuid.uuid4()), c if isinstance(c, str) else " ".join(b.get("text", "") for b in c)))
    elif e.get("type") == "control_response": answers.get(e["response"]["request_id"], queue.Queue()).put(e["response"].get("response") or {})
    elif e.get("type") == "control_request":
        r = {"subtype": "success", "request_id": e["request_id"], "response": {}}
        if e["request"]["subtype"] == "interrupt":
            gone = []
            if e["request"].get("cancel_queued"):
                while not box.empty(): gone.append(box.get()[0])
            state["stop"] = True; r["response"] = {"still_queued": [], "cancelled": gone}
        out({"type": "control_response", "response": r})
