---
name: fuwa-release
description: Use when cutting a Fuwa app release
---

# Fuwa app release (make-release)

Applies to **consumer Fuwa app folders** (with `fuwa-app.json`), not fuwa-dev itself. Runs on Novu’s Windows PC with Git, GitHub CLI, Node, Rust, Android SDK, and local `signing\` keys.

## Pre-flight

- Folder is a git checkout of the app’s GitHub repo; working tree should match what will ship (scripts reset to `origin/main` or prompt).
- `gh auth status` succeeds.
- `signing\fuwa-release.key` and APK keystore exist where expected; scripts **do not** create the minisign release key.
- `../fuwa-core` is present and matches GitHub if the app builds against it (Fuwa Dev **Publish** enforces this, test-key APKs, `SHA256SUMS.txt.minisig`, and duplicate tags — same gates as `make-release.bat`).

## Version bump

From app root:

```bat
python3 tools\shared\bump-version.py X.Y.Z
```

(or the app’s thin wrapper that sets `FUWA_APP` and calls this file). Touches `app/package.json`, `app/package-lock.json`, `app/src-tauri/tauri.conf.json`, `app/src-tauri/Cargo.toml` `[package].version` only.

Add a matching section at the top of `CHANGELOG.md` (`## [X.Y.Z]` or `## X.Y.Z (date)`). Commit and push to `main`.

## Build

```bat
tools\shared\make-release.bat APPDIR
```

Without `nobuild`: `git fetch` / align with `main`, read version from `app/package.json`, refuse if `gh release view vX.Y.Z` exists, call `build-all.bat nopause` (NSIS + APK, copy to `release\X.Y.Z\`, write `SHA256SUMS.txt`, run `sign-sums.bat APPDIR release\X.Y.Z`).

`build-all.bat` exit **3** = APK signed with test key — stop; do not publish.

## SHA256SUMS + minisign

- `sign-sums.bat APPDIR RELEASEDIR` — `minisign -S -s signing\fuwa-release.key -m SHA256SUMS.txt -x SHA256SUMS.txt.minisig`, verify with `tools/shared/fuwa-release.pub`.
- `make-release.bat` always runs `sign-sums.bat … verify` before upload and refuses APK if `apk\build-log.txt` contains `No release key found`.

## GitHub release upload

After interactive confirm, `make-release.bat` runs:

`gh release create vX.Y.Z --repo OWNER/REPO --target COMMIT --title "Name X.Y.Z" --notes-file release\X.Y.Z\notes.md` plus setup exe, apk, `SHA256SUMS.txt`, `SHA256SUMS.txt.minisig`.

**Tag format:** `vX.Y.Z` (literal `v` + semver).

**Already built:** `make-release.bat APPDIR nobuild` — verify artifacts and signature only, then same `gh release create`.

## Post-checks

- Open the release URL; confirm four assets and notes match `CHANGELOG.md`.
- fuwa-core’s updater validates `SHA256SUMS.txt` against `SHA256SUMS.txt.minisig` with the bundled public key.
- Never paste keys or keystore passwords into chat, commits, or CI logs.