# Changelog

## Unreleased

- **Publish** now matches `make-release.bat`: it refuses test-key APKs, bad `SHA256SUMS.txt.minisig`, and versions that already have a GitHub release.
- `make-release.bat` calls `tools/shared/release-notes.ps1` with `-AppRoot` directly (no per-app wrapper required).
- `build-apk.bat` stops with a clear error when Android build-tools are missing under `ANDROID_HOME`.

## 0.2.3 (27 November 2026)

- The APK "Access denied" error came back with 0.2.2 (Note 0.3.1): the locked folder was an empty one Gradle makes
  again each build, held open by another program, not by Gradle. Android builds now clear Gradle's generated
  folders first, trying for a few seconds if something holds them.
- If it's still locked, the message names the likely cause. When Google Drive, OneDrive or Dropbox is backing up the
  app's folder, it says so and suggests pausing it while building.

## 0.2.2 (27 November 2026)

- Build release and Build APK stop Gradle's leftover helper first (`gradlew --stop`). It kept the Android build
  folder open, so the next APK build failed with "AccessDeniedException" (Focus 0.6.0, Note 0.3.1). It's left alone
  while another app is building for Android.
- If a build still fails that way, Fuwa Dev says what happened in plain words, stops the helper, and asks you to
  press Build again.

## 0.2.1 (27 November 2026)

- Apps that build with fuwa-core (Fuwa Plan) bring the fuwa-core folder next to them up to GitHub first, on Get
  latest and before every build (a missing folder is downloaded). The card's note also says when fuwa-core is behind,
  and Publish waits until it's the same as GitHub.
- Link and get latest no longer seems to ask to link again: the card shows the end of a run once it has the new state.
- Get latest works on PCs where git has no name or email set up (keeping your files aside needs one).

## 0.2.0 (27 November 2026)

Fixes from the first real releases on Windows (Fuwa Note 0.3.0, Fuwa Focus 0.6.0).

- **Get latest**: Fuwa Dev looks at GitHub every few minutes. When GitHub has newer code, or the folder has files that
  differ from GitHub, a note on the card offers Get latest. It puts aside files you changed (in git's stash), so
  nothing is lost. A folder that isn't linked to GitHub yet can be linked from the same note.
- Build release no longer stays on "Building" after the Android step. The run ends when the build script does, even
  though Gradle's helper keeps running in the background. The progress bar follows the steps too: once every step
  is done it says "finishing up" instead of "about 3 min left".
- Publish checks first that the GitHub CLI is installed and signed in, and has buttons to install it or sign in.
  It also won't publish from a folder that isn't the same as GitHub.
- Files that builds change by themselves (Cargo.lock, package-lock.json, gradlew) no longer count as
  "changes not on GitHub". An app's page lists the changed files.
- git and gh are found in their usual install folders even when they were installed after Fuwa Dev started.

## 0.1.0 (26 November 2026)

The first Fuwa Dev.

- A card per Fuwa app (any folder with a fuwa-app.json): version, whether it matches GitHub, Build / Update PC / Publish.
- An app's page: Build release, Update this PC, Build APK, Publish; Version, Changelog, Release folder, Last log.
- Runs show their steps, how long is left (from earlier runs), the output as it comes, and Stop.
- Publish shows the files and notes first, then makes the GitHub release with the GitHub CLI.
- Add an app: pick its folder; one in the usual Fuwa shape gets a fuwa-app.json made for it.
