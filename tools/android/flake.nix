{
  description = "Fuwa Android build shell (Tauri 2 APKs on NixOS/Linux). Per-repo use: nix develop <fuwa-dev>/tools/android";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { nixpkgs, rust-overlay, ... }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
        # The Android SDK is unfree; accept it for this shell only, never system-wide.
        config = { allowUnfree = true; android_sdk.accept_license = true; };
      };
      buildToolsVersion = "37.0.0";
      ndkVersion = "30.0.16248370";
      android = pkgs.androidenv.composeAndroidPackages {
        platformVersions = [ "37.0" "37.2" "36" ]; # AGP maps compileSdk 37 to android-37.0
        buildToolsVersions = [ buildToolsVersion "36.0.0" ];
        includeNDK = true;
        ndkVersions = [ ndkVersion ];
        includeEmulator = false;
        includeSystemImages = false;
        includeSources = false;
      };
      sdk = android.androidsdk;
      sdkRoot = "${sdk}/libexec/android-sdk";
      # Tauri's beforeBuildCommand may also build the desktop fuwa-syncd helper on the host, which links GTK/WebKit.
      desktopLibs = with pkgs; [ glib gtk3 webkitgtk_4_1 libsoup_3 cairo pango gdk-pixbuf atk openssl librsvg dbus ];
      rust = pkgs.rust-bin.stable.latest.default.override {
        targets = [
          "aarch64-linux-android"
          "armv7-linux-androideabi"
          "i686-linux-android"
          "x86_64-linux-android"
        ];
      };
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        packages = [ sdk rust pkgs.jdk17 pkgs.nodejs_22 pkgs.pkg-config pkgs.minisign pkgs.python3 ];
        buildInputs = desktopLibs;
        # The prebuilt @tauri-apps/cli binary from npm needs liblzma at runtime.
        LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [ pkgs.xz ];
        JAVA_HOME = "${pkgs.jdk17.home}";
        ANDROID_HOME = sdkRoot;
        ANDROID_SDK_ROOT = sdkRoot;
        NDK_HOME = "${sdkRoot}/ndk/${ndkVersion}";
        ANDROID_NDK_HOME = "${sdkRoot}/ndk/${ndkVersion}";
        # Gradle's Maven aapt2 is a generic Linux binary that NixOS can't run; use the SDK's patched one.
        GRADLE_OPTS = "-Dorg.gradle.project.android.aapt2FromMavenOverride=${sdkRoot}/build-tools/${buildToolsVersion}/aapt2";
        shellHook = ''
          export PATH="${sdkRoot}/build-tools/${buildToolsVersion}:$PATH"
        '';
      };
    };
}
