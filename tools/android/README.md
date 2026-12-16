# Android build shell (Linux / NixOS)

A standalone flake with everything a Fuwa app needs to build its signed APK on Linux, without touching the system config:
JDK 17, the Android SDK (platform 37.2/36, build-tools 37.0.0, NDK 30), Rust with the four Android targets, Node 22, minisign.
The unfree SDK licence is accepted inside this flake only.

From an app repo (with `fuwa-core` and `fuwa-dev` checked out beside it):

```sh
nix develop path:../fuwa-dev/tools/android
cd app && npm ci && npm run tauri android build -- --apk --target aarch64
apksigner sign --ks ../signing/<slug>-release.keystore --ks-key-alias <alias> --ks-pass file:../signing/keystore-password.txt \
  --out ../release/<version>/<slug>-<version>.apk src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk
```

Use `path:` so Nix reads the flake without it being committed. Aliases: `fuwa` (Focus, Plan, Cards), `fuwanote` (Note).
Never generate a new keystore: a new key breaks updates on installed phones. `GRADLE_OPTS` points Gradle at the SDK's aapt2, because the Maven one does not run on NixOS.
