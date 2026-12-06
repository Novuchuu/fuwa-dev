# Fuwa Dev

One place to build, update and release every Fuwa app on this PC (Fuwa Focus, Fuwa Note, and any later ones).

It opens on a card per app: its version, whether it matches GitHub, and **Build**, **Update PC** and **Publish**.
A card's **More** opens that app's page: the same buttons plus **Build APK**, the version, the changelog, the release
folder and the last log, and while something runs, its steps, how long is left and the output as it comes. Builds
keep going while you look at another app.

## Shared scripts

The Windows build scripts for every Fuwa app live in `tools/shared`. Each app keeps a one-line file of the same name and passes its own folder. `fuwa-app.json` supplies the name, the slug and the GitHub repo.

`build-apk.bat` takes a signing mode. Plan and Note pass `make`, which creates `signing\<slug>-release.keystore` when that file is missing. Focus and Cards pass `test`, which signs with the test key when the release key is missing. Note's key alias is `fuwanote`. Plan, Focus and Cards use `fuwa`. Changing an alias would make an existing keystore stop signing updates.

`build-all.bat verify` checks that `../fuwa-core` sits next to the app, then runs that app's `npm run verify`. The updater and `install-plain.bat` look for the same `../fuwa-core/src` folder and clone it once with `gh` when it is missing.

After the checksum file is written, `build-all.bat` signs it. fuwa-core checks these two files in `release\<version>\`:

- `SHA256SUMS.txt`
- `SHA256SUMS.txt.minisig`

The secret key is the passwordless Ed25519 file `signing\fuwa-release.key`. Its public half is `tools/shared/fuwa-release.pub`. `minisign.exe` is `signing\minisign.exe`, or `minisign` on PATH. The build runs `minisign -S -s signing\fuwa-release.key -m SHA256SUMS.txt -x SHA256SUMS.txt.minisig`, then checks that signature. If the key or minisign is missing, or the signature does not match, the build stops and nothing is published. The scripts never create a key. A minisign 2 key of the other kind does not check out. `make-release.bat` uploads `SHA256SUMS.txt.minisig` with the installer and the checksum file.

`signing\` stays in each app's `.gitignore` (the line is `signing/`). That folder also holds the Android keystore. The secret key is not committed.

`files.rs` stays in each app. Plan and Focus save `.fuwa` and `.org` files. Note saves `.json`, `.md` and `.txt`. `pc.rs` stays too. It is the Windows tray and the start-with-Windows entry, and the label is the product name. Note has no tray module.

## Install

Double-click **`Install Fuwa Dev.bat`** (or the **Update Fuwa Dev on this PC** shortcut): the same small window as
the Fuwa apps' updater (`tools/updater.ps1`) builds Fuwa Dev, installs it and opens it. Run it again after changing
Fuwa Dev's code; it installs over the old copy. Needs Node.js and Rust, the same as the Fuwa apps. The build log is
`tools/last-update-log.txt`; `tools/install-plain.bat` does the same in a console window, for troubleshooting.

## How it finds the apps

Any folder in Documents (or added with **Add an app**) that has a `fuwa-app.json`:

```json
{ "name": "Fuwa Focus", "slug": "fuwa-focus", "repo": "Novuchuu/fuwa-focus", "color": "#4c7d67", "tint": "#dcebe3" }
```

Everything else follows the usual Fuwa layout, so that's all a new app needs. Each part can be changed in the file:

| Key | Default | What it is |
| --- | --- | --- |
| `icon` | `app/src-tauri/icons/128x128.png` | The card's picture |
| `version` | `app/package.json` | Where the version is read |
| `versionFiles` | package.json, package-lock.json, tauri.conf.json, Cargo.toml, Cargo.lock | Where **Version** writes it |
| `changelog` | `CHANGELOG.md` | The release notes come from this version's section (`## [1.2.0]` or `## 1.2.0 (date)`) |
| `releaseDir` / `releaseFiles` | `release/{version}` / `{slug}-{version}-setup.exe`, `{slug}-{version}.apk`, `SHA256SUMS.txt`, `SHA256SUMS.txt.minisig` | What **Publish** uploads |
| `build` | `build-all.bat nopause` | **Build release** |
| `apk` | `build-apk.bat` | **Build APK** |
| `pc` | `npm run tauri build -- --bundles nsis` in `app` | **Update this PC** (then installs the newest `*-setup.exe` from `installers` quietly and opens the app) |
| `installDir` | the name | Where the app is installed under %LOCALAPPDATA% |

Each action is `{ "run": "...", "cwd": "...", "steps": [["text it prints", "Step name"], ...] }`. The commands are
run as written, like the scripts in a package.json, so only put a fuwa-app.json in your own app folders.

**Add an app** on a folder with no `fuwa-app.json` writes one from its `app/package.json` and `tauri.conf.json`.

## Keeping a folder the same as GitHub

Fuwa Dev builds whatever is in the folder on this PC, so the folder needs GitHub's newest code first. Every few
minutes it looks at GitHub (`git fetch`, which only downloads; it never changes your files). When the folder isn't
the same as GitHub, the card shows a note:

| Note | What the button does |
| --- | --- |
| GitHub has N newer updates | **Get latest**: brings the folder up to GitHub's main |
| This folder has N changed files | **Use GitHub's**: the same, for a folder whose files are old or edited |
| This folder isn't linked to GitHub yet | **Link and get latest**: makes it a git folder of the app's repo, then the same |
| This folder has N commits that GitHub doesn't | Nothing to press: those need putting on GitHub first |

Get latest first puts back files that builds change by themselves (Cargo.lock, package-lock.json, gradlew; the
next build makes them again). Any other changed files are kept in git's **stash**, a safe shelf inside the folder's
git: `git stash list` shows them, and `git stash pop` brings the newest back. Then it moves the folder up to GitHub.
It never deletes files GitHub doesn't have (like `release\` or `signing\`).

**Shared folders (fuwa-core).** An app whose `app/src-tauri/Cargo.toml` or `app/svelte.config.js` points at a folder
next to it (Fuwa Plan uses `../fuwa-core`) builds with that folder. Fuwa Dev finds it from those paths, so nothing goes
in fuwa-app.json. Get latest and every build bring that folder up to GitHub first (a missing one is downloaded from
the app's GitHub owner, e.g. `Novuchuu/fuwa-core`), the card's note shows when it's behind, and Publish waits until
it's the same as GitHub.

## Publish

Uses the GitHub CLI, like the apps' `make-release.bat`: a release `v<version>` on `main` with the release files and
the changelog section as notes. It shows everything first and needs a press of **Publish**. If the GitHub CLI isn't
installed or signed in, the sheet says so and has a button that opens the one-time step in a window
(`winget install GitHub.cli`, `gh auth login`); then press **Check again**. It also won't publish while the folder
differs from GitHub, because the release is tagged on GitHub's main and should match it.

## Where Fuwa Dev keeps things

In its own data folder (`%APPDATA%\app.fuwadev`): `history.json` (what ran, how long: the "about 4 min left"),
`logs\` (the full output of each app's last run of each action) and `folders.json` (folders added with Add an app).
