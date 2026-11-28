#!/bin/bash
# 2026-11-28: R0 of the README refresh on the bench VM, after bench/tier0.sh: a whole agent run's memory and CPU
# (bench/agent_footprint.py, one small Python fix) for tazuna 0.1.235's own loop (DeepSeek V4.1 Flash 1017 at high on the
# Mistral Vibe plan), its Claude path (Haiku 5.5 low through the claude CLI) and OpenCode, OMP and pi on the same Mistral
# model through their own Mistral providers (the key in MISTRAL_API_KEY, as they read it). Two runs each.
set -u
cd ~/tazuna/bench || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.mistral-vibe-key; source ~/.bench-token
TZ_BIN=$HOME/bench-homes/tz-v1235/tazuna M=deepseek-v4-1-flash-1017
out=realwork/fp-1235.jsonl
one() { echo "{\"setup\": \"$1\", \"result\": $(python3 agent_footprint.py "${@:2}")}" >> $out; }
for i in 1 2; do
  # its --provider URL needs a price for the $1 cap (a first try without one stopped at once): Mistral's list price
  TAZUNA_PRICE=0.3,0.007,1.2 one "tazuna 0.1.235 own loop" "$TZ_BIN" --data any --provider https://api.mistral.ai/v1 --key-env MISTRAL_VIBE_API_KEY --model $M --effort high --no-escalate
  one "tazuna 0.1.235 on the claude CLI $(claude --version | cut -d' ' -f1)" "$TZ_BIN" --model claude-haiku-5-5 --effort low
  MISTRAL_API_KEY=$MISTRAL_VIBE_API_KEY one "pi $(pi --version)" --cmd pi -p {prompt} --no-session --provider mistral --model $M --thinking high
  MISTRAL_API_KEY=$MISTRAL_VIBE_API_KEY OPENCODE_DISABLE_AUTOUPDATE=1 \
    OPENCODE_CONFIG_CONTENT="{\"provider\":{\"mistral\":{\"models\":{\"$M\":{\"options\":{\"reasoningEffort\":\"high\"}}}}}}" \
    one "$(opencode --version)" --cmd opencode run --standalone --auto --format json -m mistral/$M {prompt}
  MISTRAL_API_KEY=$MISTRAL_VIBE_API_KEY one "omp $(omp --version)" --cmd omp -p --no-session --thinking high --model mistral/$M --approval-mode yolo {prompt}
done
echo FP-DONE >> realwork/fp-1235.log
