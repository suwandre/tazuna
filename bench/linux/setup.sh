#!/usr/bin/env bash
# Linux bench machine: a `bench` user, the CLIs at the Mac round's versions in /home/bench/stage, and a firewall that
# lets the bench user reach loopback only (the Linux stand-in for the Mac screens' sandbox-exec profile).
#
#   bash bench/linux/setup.sh install     # as a sudoer, network open: user, Node, Python, the CLIs
#   bash bench/linux/setup.sh close       # bench user: loopback only (nftables, meta skuid)
#   bash bench/linux/setup.sh open        # lift it again (to update a CLI)
#
# Run the screens as the bench user: sudo -iu bench, then cd ~/tz and the commands in bench/PC.md with STAGE=~/stage.
set -euo pipefail

TAZUNA=0.4.24
NODE=26.9.0
U=bench
H=/home/$U
S=$H/stage
gh_asset() { echo "https://github.com/$1/releases/download/$2/$3"; }

as_bench() { sudo -u $U -H env PATH=/opt/node/bin:$H/.local/bin:/usr/local/bin:/usr/bin:/bin "$@"; }

install() {
  id $U >/dev/null 2>&1 || sudo useradd -m -s /bin/bash $U
  sudo apt-get update -qq && sudo apt-get install -y -qq git curl ca-certificates xz-utils bzip2 unzip nftables >/dev/null
  if [ "$(/opt/node/bin/node --version 2>/dev/null)" != "v$NODE" ]; then
    curl -fsSL https://nodejs.org/dist/v$NODE/node-v$NODE-linux-x64.tar.xz | sudo tar xJ -C /opt
    sudo rm -rf /opt/node && sudo mv /opt/node-v$NODE-linux-x64 /opt/node
  fi
  sudo cp "$(command -v uv)" /usr/local/bin/uv 2>/dev/null || true
  as_bench mkdir -p $S/bin $S/tools $S/setup $H/tz
  as_bench bash -euxo pipefail -c "
    cd $S
    fetch() { curl -fsSL \"\$1\" -o \"setup/\$2\"; }
    # single-binary releases
    fetch $(gh_asset suwandre/tazuna v$TAZUNA tazuna-x86_64-unknown-linux-gnu.tar.gz) tazuna.tar.gz
    tar xzf setup/tazuna.tar.gz -C setup && install -m755 \$(find setup -name tazuna -type f | head -1) bin/tazuna
    fetch $(gh_asset charmbracelet/crush v1.0.0 crush_1.0.0_Linux_x86_64.tar.gz) crush_1.0.0_Linux_x86_64.tar.gz
    tar xzf setup/crush_1.0.0_Linux_x86_64.tar.gz -C setup && install -m755 \$(find setup -name crush -type f | head -1) bin/crush
    fetch $(gh_asset aaif-goose/goose v1.63.0 goose-x86_64-unknown-linux-gnu.tar.gz) goose-x86_64-unknown-linux-gnu.tar.gz
    tar xzf setup/goose-x86_64-unknown-linux-gnu.tar.gz -C setup && install -m755 \$(find setup -name goose -type f | head -1) bin/goose
    fetch $(gh_asset dirge-code/dirge v0.27.1 dirge-x86_64-unknown-linux-gnu.tar.gz) dirge-x86_64-unknown-linux-gnu.tar.gz
    tar xzf setup/dirge-x86_64-unknown-linux-gnu.tar.gz -C setup && install -m755 \$(find setup -name dirge -type f | head -1) bin/dirge
    fetch $(gh_asset tontinton/maki v0.7.4 maki-v0.7.4-x86_64-unknown-linux-musl.tar.gz) maki.tar.gz
    tar xzf setup/maki.tar.gz -C setup && install -m755 \$(find setup -name maki -type f | head -1) bin/maki
    fetch $(gh_asset can1357/oh-my-pi v19.6.1 omp-linux-x64) omp && install -m755 setup/omp bin/omp
    fetch https://opencode.ai/files/bin/2.5.1/opencode-linux-x64-baseline.tar.gz opencode.tar.gz
    mkdir -p tools/opencode/bin && tar xzf setup/opencode.tar.gz -C tools/opencode/bin && ln -sf ../tools/opencode/bin/opencode bin/opencode
    # Claude Code: the official installer, pinned
    curl -fsSL https://claude.ai/install.sh | bash -s 2.1.346 >/dev/null && ln -sf $H/.local/bin/claude bin/claude
    # npm CLIs, one prefix each
    npmi() { mkdir -p tools/\$1 && (cd tools/\$1 && npm init -y >/dev/null && npm i --no-fund --no-audit \$2 >/dev/null) && ln -sf ../tools/\$1/node_modules/.bin/\$3 bin/\$3; }
    npmi codex @openai/codex@0.177.4 codex
    npmi pi @earendil-works/pi-coding-agent@1.10.0 pi
    npmi kilo @kilocode/cli@7.8.40 kilo
    npmi cline cline@3.0.76 cline
    npmi gemini-cli @google/gemini-cli@0.73.0 gemini
    npmi copilot @github/copilot@1.0.125 copilot
    npmi qwen-code @qwen-code/qwen-code@0.30.0 qwen
    # Python CLIs
    export UV_TOOL_DIR=$S/tools/uv UV_TOOL_BIN_DIR=$S/tools/uv/bin
    uv tool install -q aider-chat==0.86.2 --python 3.12 && ln -sf ../tools/uv/bin/aider bin/aider
    uv tool install -q mistral-vibe==3.2.3 && ln -sf ../tools/uv/bin/vibe bin/vibe
    uv tool install -q freehand-ai==0.1.5 && ln -sf ../tools/uv/bin/freehand bin/freehand
    # the screens' interpreter and pyte, cached before the network closes
    uv run -q --no-project --python 3.14 --with pyte==0.8.2 python -c 'import pyte'
  "
  ls -la $S/bin
}

close() {
  sudo nft -f - <<EOF
table inet tzbench
delete table inet tzbench
table inet tzbench {
  chain out {
    type filter hook output priority 0; policy accept;
    meta skuid $U oif lo accept
    meta skuid $U counter reject
  }
}
EOF
  if sudo -u $U curl -s -m 5 -o /dev/null https://1.1.1.1; then echo "still open" >&2; exit 1; fi
  sudo -u $U curl -s -m 5 -o /dev/null http://127.0.0.1:9 || true
  echo "bench user: loopback only"
}

open() { sudo nft delete table inet tzbench 2>/dev/null || true; echo "bench user: network open"; }

"${1:-install}"
