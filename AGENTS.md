# Fuwa Dev

This Windows app discovers projects and runs builds and releases. Edit shared build logic in `tools/shared/` first, then sync affected app wrappers. Keep app-specific JNI and R8 guards in the apps.

## Verification

- From `app/`, run `npm install`, then `npm run dev` (1440) or `npm run tauri dev`. Run `npm run verify` before a PR.
- In `app/src-tauri/`, use `cargo fmt` and `cargo test`.
- From the root, run `python3 tools/shared/test_shared.py`. Some tests read sibling changelogs when present.
- Preserve path, slug and repository validation in `projects.rs`. Manifest commands execute in a shell. Only run trusted manifests.
- Keep app data local and avoid telemetry, accounts and cloud services.

## Release safety

- Only sign or publish on explicit request from the signing PC. Never log or commit keys, passwords or keystores. Keep `signing/` ignored. Never generate a replacement minisign key or regenerate Android signing identities.
- For consumer apps, use their version wrapper and matching changelog section. Publishing requires clean trees matching GitHub main. `make-release.bat APPDIR` produces the installer, APK, checksums and signature for `vX.Y.Z`.
- Keep signature verification before upload. Ship both `SHA256SUMS.txt` and `SHA256SUMS.txt.minisig`. Never use minisign `-G` in release scripts.
- Reject test-signed APKs (`build-all.bat` exit 3) and logs reporting “No release key found”. Preserve existing keystore aliases.
- Fuwa Dev itself has no app manifest. Align versions in the npm manifest and lockfile, Tauri config and Cargo manifest. Update `CHANGELOG.md` and use `Install Fuwa Dev.bat` or `tools/updater.ps1` for installation.
