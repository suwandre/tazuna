# Packaging

Release tags (`vX.Y.Z`) automatically build archives for macOS (arm64, x86_64), Linux (x86_64, arm64), and Windows (x86_64) in `.github/workflows/release.yml`, then generate:

- `SHA256SUMS.txt` — SHA-256 checksums for every archive (verified by `install.sh`, `install.ps1`, and `tazuna upgrade`).
- `tazuna.rb` — Homebrew formula rendered by `packaging/render.py`.
- `winget-manifests.tar.gz` — Winget `version`, `installer`, and `locale.en-US` manifests rendered by `packaging/render.py`.
- GitHub build provenance attestations (`actions/attest-build-provenance`) for all release archives.

## Local rendering

```sh
python3 packaging/render.py --version 0.4.5 --checksums SHA256SUMS.txt --out /tmp/tazuna-manifests
```

## Homebrew tap

Copy `tazuna.rb` from a GitHub Release into `Formula/tazuna.rb` in a tap repository (e.g. `suwandre/homebrew-tap`), or install directly from a release asset URL:

```sh
brew install --formula https://github.com/suwandre/tazuna/releases/latest/download/tazuna.rb
```

## Winget

Extract `winget-manifests.tar.gz` from a GitHub Release into `manifests/s/suwandre/tazuna/<version>/` in `microsoft/winget-pkgs` and open a PR.

## Verifying provenance

```sh
gh attestation verify tazuna-aarch64-apple-darwin.tar.gz --repo suwandre/tazuna
```
