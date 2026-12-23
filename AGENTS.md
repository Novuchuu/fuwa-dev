# AGENTS.md — fuwa-dev

## What this repo is

Fuwa is Novu’s local-first, anime-styled productivity suite (Rust + SvelteKit + Tauri 2, Windows + Android). Apps are fully local; the network is only used to sync between the owner’s own devices. Never add telemetry, cloud services, or accounts.

**This repository is Fuwa Dev:** a Windows desktop app (Tauri 2) that discovers Fuwa app folders on the PC, runs their builds, syncs them with GitHub, and publishes releases. It also holds the **canonical copy** of shared Windows release scripts in `tools/shared/`. Each consumer app repo (Focus, Note, Plan, …) keeps thin wrapper `.bat` files that call those scripts with that app’s root path. Fuwa Dev does **not** ship as an Android app and does **not** depend on `fuwa-core`; only the consumer apps do.

## Architecture map

| Path | Role |
| --- | --- |
| `app/` | SvelteKit 5 UI: cards per app, live build output, publish sheet. |
| `app/src/lib/` | Frontend modules (`api.ts`, formatting, live state). |
| `app/src-tauri/` | Rust shell: `lib.rs` (commands), `projects.rs` (`fuwa-app.json`), `runner.rs` (child processes), `git.rs` (fetch / get latest / shared `fuwa-core`). |
| `app/src-tauri/tauri.conf.json` | Product id `app.fuwadev`, dev URL port **1440**, NSIS bundle only. |
| `tools/shared/` | **Source of truth** for `build-all.bat`, `build-apk.bat`, `make-release.bat`, `sign-sums.bat`, `bump-version.py`, `layout.py`, `ci_check.py`, `release-notes.ps1`, public key `fuwa-release.pub`. |
| `tools/updater.ps1` | Rebuilds and reinstalls Fuwa Dev (`Install Fuwa Dev.bat`, `Update desktop app.bat`). |
| `tools/install-plain.bat` | Console install path for troubleshooting. |
| `CHANGELOG.md` | Fuwa Dev’s own release notes (not used by `make-release.bat` here). |

**Consumer Fuwa app layout** (what Fuwa Dev manages; lives in other repos):

- `fuwa-app.json` — slug, name, GitHub `repo`, optional overrides for build commands.
- `app/` — SvelteKit + `src-tauri` (Tauri Android + desktop).
- `build-all.bat`, `build-apk.bat` — one-liners into `tools/shared` (or a copy synced from this repo).
- `../fuwa-core/` — sibling folder: shared Rust/TS sync, saving, backups, theming. `layout.py verify` and `build-all.bat` require `../fuwa-core/src`. Fuwa Dev can clone/update it via `gh` when an app points at it in `Cargo.toml` / `svelte.config.js`.

**Data outside the repo:** `%APPDATA%\app.fuwadev\` — `history.json`, `logs\`, `folders.json` (paths added with “Add an app”).

## Commands

Work from `app/` unless noted. Needs Node.js and Rust (same as Fuwa apps).

### fuwa-dev (this repo)

| Command | Purpose |
| --- | --- |
| `npm install` | Install frontend deps (run in `app/`). |
| `npm run dev` | Vite dev server (port 1440; Tauri uses `beforeDevCommand`). |
| `npm run tauri dev` | Full desktop dev loop. |
| `npm run check` | `svelte-check` (types). |
| `npm test` | Vitest (`app/src/tests/`). |
| `npm run verify` | `check` + `test` + `vite build` (frontend only; no full Tauri bundle). |
| `cd app/src-tauri && cargo test` | Rust unit tests in `projects.rs`, `runner.rs`, `git.rs`. |
| `python3 tools/shared/test_shared.py` | Guard tests for shared scripts (bump-version, layout, signing wiring). Needs sibling app changelogs if those paths exist on the machine. |
| `npm run tauri build -- --bundles nsis` | Windows installer (what `tools/updater.ps1` uses). |

**CI:** This repo has **no** GitHub Actions workflow. Rely on local `npm run verify`, `cargo test`, and `test_shared.py` before PRs. Fuwa Dev **Publish** refuses test-key APKs, bad `SHA256SUMS.txt.minisig`, and tags that already exist on GitHub (same gates as `make-release.bat`).

### Fuwa consumer apps (scripts maintained here)

Run from the **app root** (folder containing `fuwa-app.json`), on Novu’s Windows PC:

| Command | Purpose |
| --- | --- |
| `tools\shared\build-all.bat verify APPDIR` or app’s `build-all.bat verify` | `layout.py` / `ci_check.py` ensure `../fuwa-core` is complete, path deps resolve, and frontend `@tauri-apps/plugin-*` imports match Cargo/Rust; then runs `npm run verify` in `app/`. |
| `build-all.bat` / `build-all.bat nopause` | NSIS installer + signed APK → `release\<version>\`, writes and minisigns `SHA256SUMS.txt`. |
| `build-apk.bat make SLUG` / `test` | APK only; `make` may create `signing\<slug>-release.keystore` once; `test` uses release keystore or falls back to test key. |
| `tools\shared\bump-version.py X.Y.Z` | Bumps version in `app/package.json`, lockfile, `tauri.conf.json`, `Cargo.toml` `[package]` only. |
| `tools\shared\make-release.bat APPDIR` | Fetch `main`, build, verify checksum signature, prompt, `gh release create vX.Y.Z`. |
| `tools\shared\make-release.bat APPDIR nobuild` | Publish existing `release\<version>\` after signature verify. |

**CI (consumer app repos, e.g. fuwa-focus):** on PR/push to `main` — checkout private `fuwa-core` with `FUWA_CORE_TOKEN`, `npm run verify` in `app/`, `npm run build:syncd`, `cargo check` in `app/src-tauri`. Does **not** build NSIS/APK or run `make-release.bat`.

## Release

### Fuwa apps (Focus, Note, Plan, …)

Performed on Novu’s PC; agents must not run signing or `gh release create` unless explicitly asked.

1. **Version bump:** `python3 tools/shared/bump-version.py M.m.p` from the app root (or app-specific wrapper). Updates `app/package.json`, `app/package-lock.json`, `app/src-tauri/tauri.conf.json`, `app/src-tauri/Cargo.toml` (`[package].version` only). Tauri derives Android `versionCode` from this semver.
2. **Changelog:** Add a section at the top of that app’s `CHANGELOG.md` (`## [1.2.0]` or `## 1.2.0 (date)`). `release-notes.ps1` extracts it into `release\<version>\notes.md`.
3. **Commit and push** to `main` on the app repo (and `fuwa-core` if needed). Publish refuses dirty trees vs GitHub `main`.
4. **Build:** `make-release.bat APPDIR` (or Fuwa Dev **Publish** after **Build release**). Output in `release\<version>\`: `{slug}-{version}-setup.exe`, `{slug}-{version}.apk`, `SHA256SUMS.txt`, `SHA256SUMS.txt.minisig`.
5. **Signing:** `sign-sums.bat` signs checksums with passwordless Ed25519 `signing\fuwa-release.key` (never in git); public key is `tools/shared/fuwa-release.pub`. `make-release.bat` calls `sign-sums.bat … verify` before upload. APK uses `signing\` keystore per app; **never commit keys, keystores, passwords, or create a new release minisign key.** `build-apk.bat make` may create an Android keystore once; do not regenerate aliases casually (Note uses alias `fuwanote`; others often `fuwa`).
6. **Tag:** GitHub release tag **`vX.Y.Z`**, title from manifest name + version, assets include `.minisig`. Scripts reference `RELEASING.md` in app repos for human steps.

Exit code **3** from `build-all.bat`: APK signed with **test** key — do not publish.

### Fuwa Dev itself

Bump version in the same four files under `app/`, edit this repo’s `CHANGELOG.md`, commit. Install/reinstall via **`Install Fuwa Dev.bat`** or **`tools/updater.ps1`** (not `make-release.bat` — there is no `fuwa-app.json` here).

## Conventions

- **Rust:** edition 2024, `cargo fmt` with `app/src-tauri/rustfmt.toml` (`max_width = 140`). Module-level `//!` docs on `lib.rs`, `projects.rs`, `runner.rs`.
- **TypeScript/Svelte:** Svelte 5, static adapter, tests with Vitest.
- **Commits/PRs:** Short descriptive subjects; version bumps like `Fuwa Dev 0.2.3: …`; refactors scoped (`refactor(scripts): …`). Merge PRs to `main`; no mandated conventional-commit type for all commits.
- **Manifest safety:** `projects.rs` sanitizes `fuwa-app.json` paths (`safe_rel`, slug/repo validation). Commands in manifests run through the shell as written — only trusted folders.
- **Guard scripts:** `tools/shared/test_shared.py` asserts `sign-sums.bat` / `build-all.bat` / `make-release.bat` never use minisign `-G`, always sign/verify/upload `SHA256SUMS.txt.minisig`, and keep `signing/` gitignored. Consumer app repos may have additional guards (Android JNI `@JvmStatic`, R8 keep rules); fix those when touching JNI or ProGuard config there, not in fuwa-dev.
- **Gotchas:** Android builds may fail with “Access denied” on Gradle codegen folders — Fuwa Dev clears them and warns about cloud backup (Drive/OneDrive/Dropbox). `gradlew --stop` runs between APK builds. `make-release.bat` refuses publish if APK log contains “No release key found”. `test_shared.py` and `release-notes.ps1` assume real Fuwa app changelogs when those repos are present on disk. Shared scripts are copied to app repos — change behavior **here** first, then sync wrappers.

When install commands, CI, directory layout, or release steps change, update this file in the same PR.