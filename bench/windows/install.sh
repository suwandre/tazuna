#!/usr/bin/env bash
# Windows bench machine, first step: the CLIs in C:\tz-bench\stage, in Git Bash, without administrator rights.
#
#   bash bench/windows/install.sh            # everything that is missing
#   bash bench/windows/install.sh pi maki    # these only
#
# Then bench/windows/setup.ps1 close, as administrator: the bench user and its network block.
#
# One list of versions for the Windows, Mac and Linux rounds (ROADMAP decision log 2026-12-22). Each CLI has a folder of
# its own, stage/tools/NAME; stage/bin/NAME.json holds its command (pc_preflight.argv). tazuna and claude are programs in
# stage/bin, since tazuna finds claude on the PATH. The user's own installs, npm prefix and Python stay untouched.
set -uo pipefail

TAZUNA=0.9.0 CLAUDE=2.1.355 CODEX=0.179.0 PI=1.11.0 KILO=7.10.0 GEMINI=0.74.1 COPILOT=1.0.129
CRUSH=1.1.0 GOOSE=1.64.0 DIRGE=0.27.1 MAKI=0.8.1 OMP=19.8.9 OPENCODE=2.6.7
AIDER=0.86.2 VIBE=3.2.7
# Freehand 0.1.6, on the Mac and Linux, has no Windows version.

ROOT=${TZ_BENCH:-/c/tz-bench}
S=$ROOT/stage
mkdir -p "$S"/{bin,tools,setup} "$ROOT"/{tmp,logs,site}
# Python and its packages where the bench user can read them, not in the user's profile
# copied, not linked from the user's cache: a link keeps the cache's permissions, which shut the bench user out
export UV_LINK_MODE=copy UV_PYTHON_INSTALL_DIR; UV_PYTHON_INSTALL_DIR=$(cygpath -w "$ROOT/python")

launcher() { # NAME PART...: stage/bin/NAME.json
  local name=$1; shift
  node -e 'require("fs").writeFileSync(process.argv[1], JSON.stringify(process.argv.slice(2)))' \
    "$(cygpath -m "$S/bin/$name.json")" "$@"
}

release() { # NAME REPO TAG ASSET: a GitHub release's file, checked against the checksum GitHub lists
  local file=$S/setup/$4 want
  want=$(gh release view "$3" -R "$2" --json assets --jq ".assets[] | select(.name==\"$4\") | .digest") || return 1
  [ -f "$file" ] && [ "sha256:$(sha256sum "$file" | cut -d' ' -f1)" = "$want" ] && return 0
  curl -fsSL --retry 3 -o "$file" "https://github.com/$2/releases/download/$3/$4" || return 1
  [ -n "$want" ] && [ "sha256:$(sha256sum "$file" | cut -d' ' -f1)" = "$want" ] || { echo "$1: checksum mismatch"; return 1; }
}

unpacked() { # NAME ARCHIVE: into its own new folder; its one program becomes the command
  local dir=$S/tools/$1 exe
  mkdir "$dir" && unzip -q "$S/setup/$2" -d "$dir" || return 1
  exe=$(find "$dir" -name "$1.exe" -type f | head -1)
  [ -n "$exe" ] && launcher "$1" "$(cygpath -m "$exe")"
}

npmcli() { # NAME PACKAGE VERSION: node and the package's script, without npm's .cmd shim
  local dir=$S/tools/$1 entry
  mkdir -p "$dir" && cd "$dir" && npm init -y >/dev/null && npm i --no-fund --no-audit --loglevel=error "$2@$3" >/dev/null || return 1
  entry=$(node -p "const b=require('./node_modules/$2/package.json').bin; typeof b==='string'?b:(b['$1']??Object.values(b)[0])") || return 1
  entry=$(cygpath -m "$dir/node_modules/$2/$entry")
  case $entry in *.exe) launcher "$1" "$entry";; *) launcher "$1" "$(cygpath -m "$(command -v node)")" "$entry";; esac
}

pycli() { # NAME PACKAGE VERSION PYTHON
  UV_TOOL_DIR=$(cygpath -w "$S/tools/$1") UV_TOOL_BIN_DIR=$(cygpath -w "$S/tools/$1/bin") \
    uv tool install -q "$2==$3" --python "$4" --python-preference only-managed || return 1
  launcher "$1" "$(cygpath -m "$S/tools/$1/bin/$1.exe")"
}

one() {
  case $1 in
    tazuna) release tazuna suwandre/tazuna v$TAZUNA tazuna-x86_64-pc-windows-msvc.zip && mkdir -p "$S/tools/tazuna" &&
      unzip -qo "$S/setup/tazuna-x86_64-pc-windows-msvc.zip" -d "$S/tools/tazuna" && ln -f "$S/tools/tazuna/tazuna.exe" "$S/bin/tazuna.exe";;
    claude) npmcli claude @anthropic-ai/claude-code $CLAUDE && rm -f "$S/bin/claude.json" &&
      ln -f "$S/tools/claude/node_modules/@anthropic-ai/claude-code/bin/claude.exe" "$S/bin/claude.exe";;
    codex) npmcli codex @openai/codex $CODEX;;
    pi) npmcli pi @earendil-works/pi-coding-agent $PI;;
    kilo) npmcli kilo @kilocode/cli $KILO;;
    gemini) npmcli gemini @google/gemini-cli $GEMINI;;
    copilot) npmcli copilot @github/copilot $COPILOT;;
    crush) release crush charmbracelet/crush v$CRUSH crush_${CRUSH}_Windows_x86_64.zip && unpacked crush crush_${CRUSH}_Windows_x86_64.zip;;
    goose) release goose aaif-goose/goose v$GOOSE goose-x86_64-pc-windows-msvc.zip && unpacked goose goose-x86_64-pc-windows-msvc.zip;;
    dirge) release dirge dirge-code/dirge v$DIRGE dirge-x86_64-pc-windows-msvc.zip && unpacked dirge dirge-x86_64-pc-windows-msvc.zip;;
    maki) release maki tontinton/maki v$MAKI maki-v$MAKI-x86_64-pc-windows-msvc.zip && unpacked maki maki-v$MAKI-x86_64-pc-windows-msvc.zip;;
    omp) release omp can1357/oh-my-pi v$OMP omp-windows-x64.exe && mkdir -p "$S/tools/omp" &&
      cp "$S/setup/omp-windows-x64.exe" "$S/tools/omp/omp.exe" && launcher omp "$(cygpath -m "$S/tools/omp/omp.exe")";;
    opencode) curl -fsSL --retry 3 -o "$S/setup/opencode.zip" https://opencode.ai/files/bin/$OPENCODE/opencode-windows-x64-baseline.zip && unpacked opencode opencode.zip;;
    aider) pycli aider aider-chat $AIDER 3.12;;
    vibe) pycli vibe mistral-vibe $VIBE 3.13;;
    runner) uv python install -q 3.14 && uv pip install -q --python 3.14 --target "$(cygpath -w "$ROOT/site")" pyte==0.8.2 &&
      uv python find 3.14 --python-preference only-managed > "$ROOT/python.txt";;
    *) echo "unknown: $1"; return 1;;
  esac
}

lane() { # one after the other, so a slow line is not split over sixteen downloads
  local name
  for name in "$@"; do
    if [ -e "$S/bin/$name.exe" ] || [ -e "$S/bin/$name.json" ] || { [ "$name" = runner ] && [ -s "$ROOT/python.txt" ]; }; then echo "$name: there"
    elif (one "$name"); then echo "$name: installed"
    else echo "$name: FAILED"; fi
  done
}

if [ $# -gt 0 ]; then lane "$@"
else
  lane tazuna dirge maki crush goose opencode &
  lane runner vibe aider omp &
  lane codex pi kilo &
  lane claude gemini copilot &
  wait
fi
