<p align="center">
  <img src="docs/images/fuwa-dev-icon.png" width="96" alt="Fuwa Dev icon — a soft five-petal flower">
</p>

<h1 align="center">Fuwa Dev</h1>

<p align="center"><em>One cozy desktop home to build, refresh, and release every Fuwa app on your PC.</em></p>

<p align="center">
  <img src="docs/images/fuwa-dev-hero.jpg" alt="Soft illustration of Fuwa Dev’s card grid with Build, Update PC, and Publish">
</p>

**Fuwa Dev** is Novu’s local-first build and release companion for the Fuwa family — [Fuwa Focus](https://github.com/Novuchuu/fuwa-focus), [Fuwa Note](https://github.com/Novuchuu/fuwa-note), [Fuwa Plan](https://github.com/Novuchuu/fuwa-plan), and whatever sweet app you add next. No accounts, no cloud backends: everything runs on your machine and talks to GitHub only when *you* choose to sync or publish.

<p align="center">
  <img src="docs/images/fuwa-apps-together.jpg" alt="Gentle promotional art of the Fuwa app mascots together" width="720">
</p>

---

## What it feels like

Open Fuwa Dev and you get a **card per app** — version at a glance, whether your folder matches GitHub, and the actions you reach for most: **Build**, **Update PC**, and **Publish**.

Tap **More** on a card and you step into that app’s page: the same buttons plus **Build APK**, the version editor, changelog peek, release folder, last log, and — while something runs — live steps, time remaining, and streaming output. Builds keep humming in the background while you peek at another app.

That’s the whole idea: less juggling folders and batch files, more finishing releases with a calm UI.

---

## Install

Double-click **`Install Fuwa Dev.bat`** (or **Update Fuwa Dev on this PC**): the same small window as the Fuwa apps’ updater (`tools/updater.ps1`) builds Fuwa Dev, installs it, and opens it. Run it again after you change Fuwa Dev’s code; it installs over the old copy.

You’ll want **Node.js** and **Rust**, same as the Fuwa apps. The build log lives at `tools/last-update-log.txt`. For troubleshooting in a console, use `tools/install-plain.bat`.

---

## How it finds your apps

Fuwa Dev scans **Documents** (where Focus and Note usually live) plus any folder you add with **Add an app**. Each app needs a `fuwa-app.json` beside the usual Fuwa layout:

```json
{ "name": "Fuwa Focus", "slug": "fuwa-focus", "repo": "Novuchuu/fuwa-focus", "color": "#4c7d67", "tint": "#dcebe3" }
```

That’s enough for a new app. Everything else has sensible defaults you can override:

| Key | Default | What it is |
| --- | --- | --- |
| `icon` | `app/src-tauri/icons/128x128.png` | The card’s picture |
| `version` | `app/package.json` | Where the version is read |
| `versionFiles` | package.json, package-lock.json, tauri.conf.json, Cargo.toml, Cargo.lock | Where **Version** writes it |
| `changelog` | `CHANGELOG.md` | Release notes from this version’s section (`## [1.2.0]` or `## 1.2.0 (date)`) |
| `releaseDir` / `releaseFiles` | `release/{version}` / `{slug}-{version}-setup.exe`, `{slug}-{version}.apk`, `SHA256SUMS.txt`, `SHA256SUMS.txt.minisig` | What **Publish** uploads |
| `build` | `build-all.bat nopause` | **Build release** |
| `apk` | `build-apk.bat` | **Build APK** |
| `pc` | `npm run tauri build -- --bundles nsis` in `app` | **Update this PC** (then quietly installs the newest `*-setup.exe` from `installers` and opens the app) |
| `installDir` | the name | Install folder under `%LOCALAPPDATA%` |

Each action is `{ "run": "...", "cwd": "...", "steps": [["text it prints", "Step name"], ...] }`. Commands run as written — like scripts in a `package.json` — so only point Fuwa Dev at folders you trust.

**Add an app** on a folder with no `fuwa-app.json` writes one from its `app/package.json` and `tauri.conf.json`.

---

## Shared release scripts (`tools/shared`)

The Windows build scripts every Fuwa app uses live here. Each consumer repo keeps a one-line wrapper of the same name and passes its own folder. `fuwa-app.json` supplies the friendly name, slug, and GitHub repo.

<p align="center">
  <img src="docs/images/fuwa-dev-release-flow.jpg" alt="Illustration of build, sign, and publish flow" width="640">
</p>

**APK signing modes.** `build-apk.bat` takes a signing mode. Plan and Note pass `make`, which creates `signing\<slug>-release.keystore` when that file is missing. Focus and Cards pass `test`, which signs with the test key when the release key is missing. Note’s key alias is `fuwanote`; Plan, Focus, and Cards use `fuwa`. Changing an alias would make an existing keystore stop signing updates.

**Verify before you ship.** `build-all.bat verify` checks that `../fuwa-core` sits next to the app, then runs that app’s `npm run verify`. The updater and `install-plain.bat` look for the same `../fuwa-core/src` folder and clone it once with `gh` when it’s missing.

**Checksum signatures.** After the checksum file is written, `build-all.bat` signs it. fuwa-core checks these two files in `release\<version>\`:

- `SHA256SUMS.txt`
- `SHA256SUMS.txt.minisig`

The secret key is the passwordless Ed25519 file `signing\fuwa-release.key`. Its public half is `tools/shared/fuwa-release.pub`. `minisign.exe` is `signing\minisign.exe`, or `minisign` on PATH. The build runs `minisign -S -s signing\fuwa-release.key -m SHA256SUMS.txt -x SHA256SUMS.txt.minisig`, then checks that signature. If the key or minisign is missing, or the signature does not match, the build stops and nothing is published. The scripts **never** create a release key. A minisign 2 key of the other kind does not check out. `make-release.bat` uploads `SHA256SUMS.txt.minisig` with the installer and the checksum file.

`signing\` stays in each app’s `.gitignore` (the line is `signing/`). That folder also holds the Android keystore. The secret key is not committed.

**Per-app Windows helpers** (in consumer repos, not fuwa-dev): `files.rs` stays in each app — Plan and Focus save `.fuwa` and `.org` files; Note saves `.json`, `.md`, and `.txt`. `pc.rs` is the Windows tray and start-with-Windows entry (label = product name). Note has no tray module.

---

## Staying in sync with GitHub

Fuwa Dev builds whatever is in the folder on your PC, so the folder needs GitHub’s newest code first. Every few minutes it checks GitHub (`git fetch` only — it never changes your files). When the folder isn’t the same as GitHub, the card shows a gentle note:

| Note | What the button does |
| --- | --- |
| GitHub has N newer updates | **Get latest** — brings the folder up to GitHub’s `main` |
| This folder has N changed files | **Use GitHub’s** — same, for a folder whose files are old or edited |
| This folder isn’t linked to GitHub yet | **Link and get latest** — makes it a git repo of the app’s remote, then the same |
| This folder has N commits that GitHub doesn’t | Nothing to press — push those to GitHub first |

**Get latest** first restores files that builds change by themselves (`Cargo.lock`, `package-lock.json`, `gradlew`; the next build makes them again). Any other changed files are kept in git’s **stash** — a safe shelf inside the folder’s git: `git stash list` shows them, and `git stash pop` brings the newest back. Then it moves the folder up to GitHub. It never deletes files GitHub doesn’t have (like `release\` or `signing\`).

**Shared `fuwa-core`.** An app whose `app/src-tauri/Cargo.toml` or `app/svelte.config.js` points at a sibling folder (Fuwa Plan uses `../fuwa-core`) builds with that folder. Fuwa Dev discovers it from those paths — nothing extra in `fuwa-app.json`. **Get latest** and every build bring that folder up to GitHub first (a missing one is downloaded from the app’s GitHub owner, e.g. `Novuchuu/fuwa-core`). The card’s note shows when it’s behind, and **Publish** waits until it matches GitHub.

---

## Publish

**Publish** uses the GitHub CLI, like the apps’ `make-release.bat`: a release `v<version>` on `main` with the release files and the changelog section as notes. It shows everything first and needs a press of **Publish**.

If the GitHub CLI isn’t installed or signed in, the sheet says so and offers a button that opens the one-time setup (`winget install GitHub.cli`, `gh auth login`) — then **Check again**. It also won’t publish while the folder differs from GitHub, because the release is tagged on GitHub’s `main` and should match it.

Recent Fuwa Dev versions mirror `make-release.bat` gates: no test-key APKs, bad `SHA256SUMS.txt.minisig`, or duplicate GitHub release tags.

---

## Where Fuwa Dev keeps its own data

Inside `%APPDATA%\app.fuwadev`:

| File / folder | Purpose |
| --- | --- |
| `history.json` | What ran and how long (“about 4 min left”) |
| `logs\` | Full output of each app’s last run of each action |
| `folders.json` | Paths you added with **Add an app** |

---

<p align="center">
  <img src="docs/images/fuwa-dev-icon.png" width="48" alt="">
  <br>
  <sub>Local-first. Private. Built with care for the Fuwa apps you actually use.</sub>
</p>