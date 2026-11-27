# Fuwa Dev: where things stand (27 November 2026)

Written so that anyone picking this up, you or an assistant, can carry on without the earlier chats. The design is
the "Fuwa Dev – one app for building all the Fuwa apps" canvas: B (cards) as the home, A (side list) as an app's page.

| Piece | State |
| --- | --- |
| Page (SvelteKit 5 + TypeScript) | Built. Type check, 5 page tests and the production build pass. Looked at in Chrome with sample data (home and an app's page). |
| Native (Rust, Tauri 2) | 13 Rust tests pass (Linux), including Get latest on real git folders and a build whose helper keeps the output open. `cargo check --target x86_64-pc-windows-msvc` passes. |
| Version control | Private GitHub repo `Novuchuu/fuwa-dev` (27 Nov 2026). The PC folder is not a git checkout; changes are pushed from a copy, like the other Fuwa apps. |
| Windows app | 0.1.0 was first built and used on the PC on 27 Nov 2026 to release Fuwa Note 0.3.0 and Fuwa Focus 0.6.0. 0.2.0 fixes what came up then; install it with `Install Fuwa Dev.bat`. |

## How it works

- `src-tauri/src/projects.rs`: the manifest (`fuwa-app.json`) and its defaults, finding apps (Documents + added
  folders, one level deep), reading and setting the version, the changelog section, release files, git state.
  Everything from a manifest is checked: paths stay inside the app's folder.
- `src-tauri/src/runner.rs`: runs an action (`cmd /d /c <run>` in the app's folder, no console window), sends each
  output line to the page (`fuwadev-line`, with the step from the manifest's markers) and to `logs\`, then
  `fuwadev-end`. Update this PC installs the newest `*-setup.exe` with `/S` after closing the app, then opens it.
  Publish runs `gh release create`. Stop: `taskkill /T /F`. History gives "about N min left".
- `src-tauri/src/git.rs`: how a folder compares with GitHub (changed files, ahead, behind), looking at GitHub in the
  background every 5 minutes, **Get latest** (link if needed, put back build-made files, stash the rest, fast-forward
  to origin/main), and the GitHub CLI check for Publish. git runs with `GIT_OPTIONAL_LOCKS=0` and no prompts.
- Shared folders: `git::shared_dirs` finds sibling folders an app builds with (fuwa-core) from `../` paths in its
  Cargo.toml and svelte.config.js; Get latest and builds (`runner::build_with_shared`) catch those up first.
- Android builds run `gradlew --stop` first (`runner::gradle_stop`, skipped while another app builds for Android):
  the leftover daemon locks gen\android\app\build. A failed build whose output or apk\build-log.txt says
  AccessDeniedException gets a plain message.
- Android builds also clear `gen/android/app/build/generated` first (`runner::clear_generated`, 5 tries). On the PC
  the lock on `buildConfig` wasn't Gradle's: Documents is backed up by Google Drive (`.tmp.driveupload`), which
  `runner::syncer` detects and names in the error.
- The run ends when the command exits, not when its output closes (Gradle's daemon inherits the pipe and never
  closes it); output still on its way is read for 1.5 s more.
- `src/lib/live.svelte.ts`: the apps and the runs on screen. `Card.svelte` (home), `AppPage.svelte`,
  `PublishSheet.svelte`.

## Try next

1. Install 0.2.0 on the PC. Fuwa Focus should offer **Use GitHub's** (its folder had 0.5.0 files under 0.6.0's git).
2. Ideas for later: a "New app" template; NixOS build for the desktop; Fuwa Dev's own PC folder as a git checkout so
   it can show up in itself.
