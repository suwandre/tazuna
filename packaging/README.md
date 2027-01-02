# Packaging

Release tags (`vX.Y.Z`) automatically build archives for macOS (arm64, x86_64), Linux (x86_64, arm64), and Windows (x86_64) in `.github/workflows/release.yml`, then generate and upload in `.github/workflows/sign.yml`:

- `SHA256SUMS.txt` — SHA-256 checksums for every archive (verified by `install.sh`, `install.ps1`, and `tazuna upgrade`).
- `tazuna.rb` — Homebrew formula rendered by `packaging/render.py`.
- `winget-manifests.tar.gz` — Winget v1.28.0 `version`, `installer`, and `locale.en-US` manifests rendered by `packaging/render.py`.
- GitHub build provenance attestations (`actions/attest-build-provenance`) for all release archives.

## Local rendering

```sh
python3 packaging/render.py --version 0.39.0 --checksums SHA256SUMS.txt --out /tmp/tazuna-manifests --release-date 2027-01-01
```

## Homebrew tap (`suwandre/homebrew-tap`)

Users install and update with:

```sh
brew install suwandre/tap/tazuna
brew upgrade tazuna
```

(Or directly from a release asset without tapping:
`brew install --formula https://github.com/suwandre/tazuna/releases/latest/download/tazuna.rb`.)

Automatic updates on every CLI release:
- `.github/workflows/packages.yml` runs on `release: [published]` (and `workflow_dispatch`) and pushes `Formula/tazuna.rb` to `suwandre/homebrew-tap` when the `HOMEBREW_TAP_TOKEN` repository secret is set (a fine-grained PAT with `Contents: Read and write` scoped only to `suwandre/homebrew-tap`).
- `suwandre/homebrew-tap` also includes a self-contained sync workflow that pulls `tazuna.rb` from the latest `suwandre/tazuna` release using its own `GITHUB_TOKEN` (no cross-repo PAT required).

## WinGet (`microsoft/winget-pkgs`)

Users install and update on Windows with:

```powershell
winget install suwandre.tazuna
winget upgrade suwandre.tazuna
```

First-time submission:
1. Fork `microsoft/winget-pkgs` to `suwandre/winget-pkgs`.
2. Extract `winget-manifests.tar.gz` from the latest release into `manifests/s/suwandre/tazuna/<version>/`.
3. Validate locally on Windows (`winget validate --manifest manifests/s/suwandre/tazuna/<version>`), then open a PR titled `New package: suwandre.tazuna version <version>` and sign Microsoft's CLA.

Subsequent releases:
- Once `suwandre/winget-pkgs` exists and the `WINGET_PR_TOKEN` repository secret is set (fine-grained PAT with `Contents: Read and write` on `suwandre/winget-pkgs` and `Pull requests: Read and write`), `.github/workflows/packages.yml` opens the version-bump PR automatically on every published `v*` release.

## Verifying provenance

```sh
gh attestation verify tazuna-aarch64-apple-darwin.tar.gz --repo suwandre/tazuna
```
