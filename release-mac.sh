#!/usr/bin/env bash
# The Mac files of a release, built on this Mac: for when GitHub has no macOS machine and drops that job. The same steps as
# in release.yml and desktop.yml, from the tag alone, in a folder of its own. GitHub still signs for the updater and publishes.
#   ./release-mac.sh v0.33.0              builds and checks, uploads nothing
#   ./release-mac.sh desktop-v0.33.0      the same for the app
#   ./release-mac.sh TAG --publish        then ends GitHub's waiting run, uploads, and has sign.yml sign and publish
# The app's certificate is ~/.tauri/tazuna-macos-signing.p12 (docs/DESKTOP.md), the one every release is signed with.
set -euo pipefail
cd "$(dirname "$0")"
tag="${1:-}"; publish="${2:-}"; repo=suwandre/tazuna
stop() { echo "$*" >&2; exit 1; }
[ "$(uname -s) $(uname -m)" = "Darwin arm64" ] || stop "this needs a Mac with Apple's chip"
case "$tag" in desktop-v[0-9]*) what=desktop ;; v[0-9]*) what=terminal ;; *) stop "usage: ./release-mac.sh vX.Y.Z|desktop-vX.Y.Z [--publish]" ;; esac
case "$publish" in ""|--publish) ;; *) stop "not known: $publish" ;; esac
v="${tag#desktop-}"; v="${v#v}"

# the commit GitHub has under this tag, nothing local
commit=$(git ls-remote --tags origin "refs/tags/$tag" "refs/tags/$tag^{}" | tail -1 | cut -f1)
[ -n "$commit" ] || stop "$tag is not on GitHub"
git cat-file -e "$commit" 2>/dev/null || git fetch -q origin "refs/tags/$tag"
home="$HOME/.cache/tazuna-release-mac"; src="$home/src"; out="$home/$tag"
mkdir -p "$home"
# (one at a time: they share the folder)
mkdir "$home/busy" 2>/dev/null || stop "another one is at work (else: rmdir $home/busy)"
keychain="$home/sign.keychain-db"; before=""
end() {
  if [ -n "$before" ]; then
    # (the list as it was, a path a line)
    old=(); while IFS= read -r k; do old+=("$k"); done <<< "$before"
    security list-keychains -d user -s "${old[@]}"
  fi
  security delete-keychain "$keychain" 2>/dev/null || true
  rmdir "$home/busy"
}
trap end EXIT; trap 'exit 130' INT TERM
free=$(df -g "$home" | awk 'NR==2 {print $4}')
[ "$free" -ge 5 ] || stop "only $free GB free: it takes up to 5"

if [ -e "$src/.git" ]; then git -C "$src" checkout -q --detach --force "$commit"; else git worktree prune; git worktree add -q --detach "$src" "$commit"; fi
git -C "$src" clean -fdq
[ "$(git -C "$src" rev-parse HEAD)" = "$commit" ] && [ -z "$(git -C "$src" status --porcelain)" ] || stop "$src is not $tag as it is on GitHub"
rm -rf "$out"; mkdir -p "$out"
echo "$tag is ${commit:0:8}, built in $src"

# Apple's SDK of the last public release, not the newest here: macOS gives an app the window looks and behavior of the SDK it
# was built with (2026-12-31: GitHub's machine had 26.5, this Mac's Xcode 27.3)
sdkof() { vtool -show-build "$1" | awk '$1 == "sdk" {print $2; exit}'; }
if [ "$what" = desktop ]; then kind=desktop-v; last=tazuna.app.tar.gz; in=tazuna.app/Contents/MacOS/tazuna-desktop; else kind=v; last=tazuna-aarch64-apple-darwin.tar.gz; in=tazuna; fi
public=$(gh release list --repo $repo --exclude-drafts --limit 40 --json tagName -q ".[].tagName | select(test(\"^${kind}[0-9]\")) | select(. != \"$tag\")" | sort -rV | head -1)
rm -rf "$home/last"; mkdir "$home/last"
gh release download "$public" --repo $repo -p "$last" -D "$home/last"; tar -xzf "$home/last/$last" -C "$home/last" "$in"
sdk=$(sdkof "$home/last/$in"); rm -rf "$home/last"
sdkroot=$(ls -d "/Library/Developer/CommandLineTools/SDKs/MacOSX$sdk.sdk" "$(xcode-select -p)/Platforms/MacOSX.platform/Developer/SDKs/MacOSX$sdk.sdk" 2>/dev/null | head -1 || true)
[ -n "$sdk" ] && [ -n "$sdkroot" ] || stop "$public was built with Apple's SDK ${sdk:-?}, which is not on this Mac"
echo "Apple's SDK $sdk, as in $public"
# (cargo does not link again for another SDK)
[ "$(cat "$home/sdk" 2>/dev/null)" = "$sdk" ] || rm -rf "$src/target" "$src/desktop/src-tauri/target"
echo "$sdk" > "$home/sdk"

# GitHub's machines know nothing of this user, so neither do the builds here: no variable of this shell, no path of this home
flags="--remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$HOME/.rustup=/rustup --remap-path-prefix=$src=/tazuna"
clean() { env -i HOME="$HOME" USER="$USER" PATH="$PATH" TMPDIR="${TMPDIR:-/tmp}" LANG=en_US.UTF-8 SDKROOT="$sdkroot" CI=true CARGO_INCREMENTAL=0 COPYFILE_DISABLE=1 RUSTFLAGS="$flags" "$@"; }
right() {
  ! LC_ALL=C grep -aqF "$HOME" "$1" || stop "$1 holds paths of this home folder"
  [ "$(sdkof "$1")" = "$sdk" ] || stop "$1 was built with Apple's SDK $(sdkof "$1"), not $sdk"
}
(cd "$src/desktop" && clean npm ci --no-audit --no-fund --loglevel=error)

if [ "$what" = terminal ]; then
  (cd "$src/desktop" && clean npm run phone)
  for t in aarch64-apple-darwin x86_64-apple-darwin; do
    (cd "$src" && clean cargo build --release --locked --features page --target "$t")
    exe="$src/target/$t/release/tazuna"
    right "$exe"; [ "$(lipo -archs "$exe")" = "$([ $t = aarch64-apple-darwin ] && echo arm64 || echo x86_64)" ] || stop "$exe is for another chip"
    COPYFILE_DISABLE=1 tar --no-xattrs --no-mac-metadata -czf "$out/tazuna-$t.tar.gz" -C "$src" LICENSE THIRD-PARTY-LICENSES.txt -C "$src/target/$t/release" tazuna
  done
  [ "$("$src/target/aarch64-apple-darwin/release/tazuna" --version)" = "tazuna $v" ] || stop "the build does not say $v"
else
  p12="$HOME/.tauri/tazuna-macos-signing.p12"
  [ -f "$p12" ] || stop "no certificate at $p12: an app without it is another app to macOS"
  # a keychain of its own for as long as this takes, as on GitHub's machine; its password guards nothing
  security delete-keychain "$keychain" 2>/dev/null || true
  security create-keychain -p local "$keychain"; security set-keychain-settings -lut 7200 "$keychain"; security unlock-keychain -p local "$keychain"
  security import "$p12" -k "$keychain" -P "$(cat "${p12%.p12}.password")" -T /usr/bin/codesign > /dev/null
  security set-key-partition-list -S apple-tool:,apple: -s -k local "$keychain" > /dev/null
  before=$(security list-keychains -d user | sed 's/^ *"//; s/"$//')
  now=("$keychain"); while IFS= read -r k; do now+=("$k"); done <<< "$before"
  security list-keychains -d user -s "${now[@]}"
  rm -rf "$src/desktop/src-tauri/target/release/bundle"
  (cd "$src/desktop" && clean APPLE_SIGNING_IDENTITY="tazuna desktop" npx tauri build)
  b="$src/desktop/src-tauri/target/release/bundle"; app="$b/macos/tazuna.app"
  codesign --verify --deep --strict "$app"
  codesign -d --entitlements - "$app" 2>/dev/null | grep -q com.apple.security.device.audio-input || stop "it could not use the microphone"
  plutil -extract NSMicrophoneUsageDescription raw "$app/Contents/Info.plist" > /dev/null || stop "it does not say why it needs the microphone"
  leaf=$(openssl x509 -in "${p12%.p12}.cert.pem" -noout -fingerprint -sha1 | sed 's/.*=//; s/://g' | tr A-F a-f)
  codesign -d -r- "$app" 2>&1 | grep -qF "identifier \"dev.tazuna.desktop\" and certificate leaf = H\"$leaf\"" || stop "not signed with tazuna's certificate"
  [ "$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$app/Contents/Info.plist")" = "$v" ] || stop "the app is not $v"
  [ "$("$app/Contents/MacOS/tazuna" --version)" = "tazuna $v" ] || stop "the tazuna in the app is not $v"
  for exe in "$app"/Contents/MacOS/*; do right "$exe"; done
  # opened once, hidden and in an empty home (never this user's: a later version there takes over the phone's host): it must
  # start the tazuna it carries within 30 s, as in desktop.yml
  empty="$home/empty"; rm -rf "$empty"; mkdir "$empty"
  open -n -g -j --env HOME="$empty" --env CFFIXED_USER_HOME="$empty" --env TAZUNA_PHONE_RELAY= "$app"
  found=""; for i in $(seq 1 30); do pgrep -f "^$app/Contents/MacOS/tazuna app-server" > /dev/null && { found=$i; break; }; sleep 1; done
  sleep 2; pkill -f "^$app/Contents/MacOS/" || true; sleep 1; rm -rf "$empty"
  [ -n "$found" ] || stop "the app did not start its tazuna"
  echo "the app started its tazuna after $found s"
  COPYFILE_DISABLE=1 tar --format ustar --no-xattrs --no-mac-metadata -C "$b/macos" -czf "$out/tazuna.app.tar.gz" tazuna.app
  cp "$b"/dmg/*.dmg "$out/"
fi
(cd "$out" && ls -l | awk 'NR>1 {print $5, $9}' && shasum -a 256 ./*)
[ -n "$publish" ] || { echo "built and checked, nothing uploaded: $out"; exit 0; }

state=$(gh release view "$tag" --repo $repo --json isDraft,assets) || stop "GitHub has no release $tag"
[ "$(jq -r .isDraft <<< "$state")" = true ] || stop "$tag is public already: nothing uploaded"
if [ "$what" = desktop ]; then others="amd64.AppImage amd64.deb x86_64.rpm x64-setup.exe x64_en-US.msi"; else others="aarch64-unknown-linux-gnu.tar.gz x86_64-unknown-linux-gnu.tar.gz x86_64-pc-windows-msvc.zip"; fi
for o in $others; do jq -e --arg o "$o" '[.assets[].name | select(endswith($o))] | length == 1' <<< "$state" > /dev/null || stop "the release has no $o yet: Linux and Windows come from GitHub, wait for them"; done
# GitHub's run must not build them once more over these: it is ended, and so is retry.yml, which starts it again after two minutes
wf=$([ "$what" = desktop ] && echo desktop.yml || echo release.yml)
run=$(gh run list --repo $repo --workflow $wf --branch "$tag" --event push --limit 1 --json databaseId -q '.[0].databaseId')
since=$(date -u +%Y-%m-%dT%H:%M:%SZ)
if [ -n "$run" ] && [ "$(gh run view "$run" --repo $repo --json status -q .status)" != completed ]; then
  # (a Mac that came after all is left to it: 15 minutes, and nothing to upload)
  works=$(gh run view "$run" --repo $repo --json jobs -q '[.jobs[] | select((.name | test("macos")) and .status == "in_progress" and (.steps | length) > 0)] | length')
  [ "$works" = 0 ] || stop "GitHub has a Mac now and builds $tag (gh run watch $run): nothing uploaded"
  gh run cancel "$run" --repo $repo > /dev/null
  for _ in $(seq 1 30); do [ "$(gh run view "$run" --repo $repo --json status -q .status)" = completed ] && break; sleep 4; done
  [ "$(gh run view "$run" --repo $repo --json status -q .status)" = completed ] || stop "GitHub's run $run does not end: nothing uploaded"
  sleep 15
fi
# (the one that came after this run's end; another release's stays)
ended=$([ -z "$run" ] || gh run view "$run" --repo $repo --json updatedAt -q .updatedAt)
for r in $(gh run list --repo $repo --workflow retry.yml --limit 5 --json databaseId,status,createdAt -q ".[] | select(.status != \"completed\" and .createdAt >= \"${ended:-9}\") | .databaseId"); do gh run cancel "$r" --repo $repo > /dev/null; done
[ "$(gh release view "$tag" --repo $repo --json isDraft -q .isDraft)" = true ] || stop "$tag went public meanwhile: nothing uploaded"
gh release upload "$tag" "$out"/* --repo $repo --clobber
for f in "$out"/*; do
  there=$(gh release view "$tag" --repo $repo --json assets -q ".assets[] | select(.name == \"$(basename "$f")\") | .digest")
  [ "$there" = "sha256:$(shasum -a 256 "$f" | cut -d' ' -f1)" ] || stop "$(basename "$f") did not arrive whole ($there): run this again"
done
gh workflow run sign.yml --repo $repo -f tag="$tag" > /dev/null
for _ in $(seq 1 60); do sleep 10; [ "$(gh release view "$tag" --repo $repo --json isDraft -q .isDraft)" = false ] && { rm -rf "$out" "$src/target" "$src/desktop/src-tauri/target"; echo "$tag is public"; exit 0; }; done
stop "signed and published it should be by now: see gh run list --workflow sign.yml (since $since)"
