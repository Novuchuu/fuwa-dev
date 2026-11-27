# Fuwa Dev: where things stand (26 November 2026)

Written so that anyone picking this up, you or an assistant, can carry on without the earlier chats. The design is
the "Fuwa Dev – one app for building all the Fuwa apps" canvas: B (cards) as the home, A (side list) as an app's page.

| Piece | State |
| --- | --- |
| Page (SvelteKit 5 + TypeScript) | Built. Type check, 5 page tests and the production build pass. Looked at in Chrome with sample data (home and an app's page). |
| Native (Rust, Tauri 2) | Compiles (Linux check); 9 Rust tests pass. The Windows-only parts (cmd.exe, taskkill, installing) haven't been compiled or run on Windows yet. |
| Version control | Private GitHub repo `Novuchuu/fuwa-dev` (27 Nov 2026). The PC folder is not a git checkout; changes are pushed from a copy, like the other Fuwa apps. |
| Windows app | Not built yet: `Install Fuwa Dev.bat` opens `tools/updater.ps1` (the Fuwa apps' updater window). |

## How it works

- `src-tauri/src/projects.rs`: the manifest (`fuwa-app.json`) and its defaults, finding apps (Documents + added
  folders, one level deep), reading and setting the version, the changelog section, release files, git state.
  Everything from a manifest is checked: paths stay inside the app's folder.
- `src-tauri/src/runner.rs`: runs an action (`cmd /d /c <run>` in the app's folder, no console window), sends each
  output line to the page (`fuwadev-line`, with the step from the manifest's markers) and to `logs\`, then
  `fuwadev-end`. Update this PC installs the newest `*-setup.exe` with `/S` after closing the app, then opens it.
  Publish runs `gh release create`. Stop: `taskkill /T /F`. History gives "about N min left".
- `src/lib/live.svelte.ts`: the apps and the runs on screen. `Card.svelte` (home), `AppPage.svelte`,
  `PublishSheet.svelte`.

## Try next

1. `Install Fuwa Dev.bat` on the PC, then open it: both apps should show up from Documents.
2. Fuwa Note → Update this PC (its first Windows build), then Build release, then Publish 0.2.0.
3. Ideas for later: a "New app" template; NixOS build for the desktop.
