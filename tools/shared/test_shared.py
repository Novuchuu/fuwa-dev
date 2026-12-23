#!/usr/bin/env python3
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
PY = sys.executable


def fail(msg: str) -> None:
    print(msg, file=sys.stderr)
    raise SystemExit(1)


def bump_updates_the_version_files() -> None:
    tmp = Path(tempfile.mkdtemp(prefix="fuwa-bump-"))
    try:
        app = tmp / "app"
        tauri = app / "src-tauri"
        tauri.mkdir(parents=True)
        (app / "package.json").write_text(json.dumps({"name": "sample", "version": "0.1.0"}) + "\n")
        (app / "package-lock.json").write_text(json.dumps({
            "version": "0.1.0",
            "packages": {"": {"version": "0.1.0"}, "node_modules/serde": {"version": "1.0.0"}},
        }) + "\n")
        (tauri / "tauri.conf.json").write_text(json.dumps({"version": "0.1.0"}) + "\n")
        (tauri / "Cargo.toml").write_text(
            '[package]\nname = "sample"\nversion = "0.1.0"\nedition = "2024"\n\n'
            '[dependencies]\nserde = { version = "1" }\n'
        )
        env = os.environ.copy()
        env["FUWA_APP"] = str(tmp)
        proc = subprocess.run([PY, str(HERE / "bump-version.py"), "9.8.7"], env=env, capture_output=True, text=True)
        if proc.returncode != 0:
            fail(proc.stderr or proc.stdout)
        for rel in ("app/package.json", "app/src-tauri/tauri.conf.json"):
            got = json.loads((tmp / rel).read_text())["version"]
            if got != "9.8.7":
                fail(f"{rel} version is {got}")
        lock = json.loads((app / "package-lock.json").read_text())
        if lock["version"] != "9.8.7" or lock["packages"][""]["version"] != "9.8.7":
            fail(f"lock versions {lock['version']} {lock['packages']['']['version']}")
        if lock["packages"]["node_modules/serde"]["version"] != "1.0.0":
            fail("bump changed a dependency version")
        cargo = (tauri / "Cargo.toml").read_text()
        if 'version = "9.8.7"' not in cargo or 'version = "1"' not in cargo:
            fail(cargo)
        print("bump-version updated package.json, package-lock.json, tauri.conf.json, Cargo.toml")
    finally:
        shutil.rmtree(tmp)


def _fixture_app_tree(app_root: Path, core_root: Path) -> None:
    (core_root / "src").mkdir(parents=True, exist_ok=True)
    (core_root / "package.json").write_text("{}\n")
    (core_root / "rust").mkdir(parents=True, exist_ok=True)
    (core_root / "rust" / "Cargo.toml").write_text('[package]\nname = "fuwa-core"\nversion = "0.0.0"\n')
    tauri = app_root / "app" / "src-tauri"
    tauri.mkdir(parents=True, exist_ok=True)
    (tauri / "Cargo.toml").write_text(
        '[package]\nname = "sample"\nversion = "0.0.0"\n\n[dependencies]\ntauri = "2"\n'
        'fuwa-core = { path = "../../../fuwa-core/rust" }\n'
    )
    (tauri / "src").mkdir(exist_ok=True)
    (tauri / "src" / "lib.rs").write_text("pub fn ok() {}\n")


def layout_finds_core_and_runs_verify() -> None:
    tmp = Path(tempfile.mkdtemp(prefix="fuwa-layout-"))
    try:
        app_root = tmp / "fuwa-plan"
        _fixture_app_tree(app_root, tmp / "fuwa-core")
        bin_dir = tmp / "bin"
        bin_dir.mkdir()
        npm = bin_dir / "npm"
        log = tmp / "npm-args.txt"
        npm.write_text(
            "#!/bin/sh\n"
            f"pwd > '{log}'\n"
            "printf '%s\\n' \"$@\" >> '" + str(log) + "'\n"
            "exit 0\n"
        )
        npm.chmod(0o755)
        env = os.environ.copy()
        env["PATH"] = str(bin_dir) + os.pathsep + env.get("PATH", "")
        proc = subprocess.run([PY, str(HERE / "layout.py"), "verify", str(app_root)], env=env, capture_output=True, text=True)
        if proc.returncode != 0:
            fail(proc.stderr or proc.stdout)
        if "fuwa-core" not in proc.stdout:
            fail(f"verify did not name fuwa-core: {proc.stdout}")
        recorded = log.read_text().splitlines()
        if recorded[0] != str(app_root / "app") or recorded[1:] != ["run", "verify"]:
            fail(f"npm was not the app verify path: {recorded}")
        shutil.rmtree(tmp / "fuwa-core")
        missing = subprocess.run([PY, str(HERE / "layout.py"), "core", str(app_root)], capture_output=True, text=True)
        if missing.returncode == 0:
            fail("missing core was reported as present")
        hollow = Path(tempfile.mkdtemp(prefix="fuwa-hollow-"))
        try:
            app_only = hollow / "fuwa-sample"
            (app_only / "app" / "src-tauri").mkdir(parents=True)
            (hollow / "fuwa-core" / "src").mkdir(parents=True)
            bad = subprocess.run([PY, str(HERE / "layout.py"), "verify", str(app_only)], capture_output=True, text=True)
            if bad.returncode == 0 or "package.json" not in bad.stderr:
                fail(f"verify should reject hollow fuwa-core: {bad.stderr}")
        finally:
            shutil.rmtree(hollow)
        print("layout.py finds ../fuwa-core and runs npm run verify in the app")
    finally:
        shutil.rmtree(tmp)


def ci_check_catches_deps_and_plugins() -> None:
    tmp = Path(tempfile.mkdtemp(prefix="fuwa-ci-"))
    try:
        app_root = tmp / "fuwa-sample"
        _fixture_app_tree(app_root, tmp / "fuwa-core")
        ok = subprocess.run([PY, str(HERE / "ci_check.py"), str(app_root)], capture_output=True, text=True)
        if ok.returncode != 0:
            fail(ok.stderr or ok.stdout)
        cargo = app_root / "app" / "src-tauri" / "Cargo.toml"
        cargo.write_text(
            cargo.read_text()
            + '\ntauri-plugin-dialog = "2"\n'
        )
        (app_root / "app" / "src" / "pages").mkdir(parents=True)
        (app_root / "app" / "src" / "pages" / "x.svelte").write_text(
            "import { open } from '@tauri-apps/plugin-dialog';\n"
        )
        bad = subprocess.run([PY, str(HERE / "ci_check.py"), str(app_root)], capture_output=True, text=True)
        if bad.returncode == 0:
            fail("ci_check should refuse npm plugin without Rust wiring")
        if "tauri_plugin_" not in bad.stderr:
            fail(bad.stderr)
        focus = Path("/agent/repos/fuwa-focus")
        if focus.is_dir() and (focus.parent / "fuwa-core").is_dir():
            live = subprocess.run([PY, str(HERE / "ci_check.py"), str(focus)], capture_output=True, text=True)
            if live.returncode != 0:
                fail(live.stderr or live.stdout)
            print("ci_check passes fuwa-focus against sibling fuwa-core")
        print("ci_check catches path, core layout, and plugin mismatches")
    finally:
        shutil.rmtree(tmp)


def release_notes_pattern_matches_each_changelog() -> None:
    text = (HERE / "release-notes.ps1").read_text(encoding="utf-8")
    prefix = "(?ms)^## \\[?"
    suffix = "\\b[^\\r\\n]*\\r?\\n(.*?)(?=^## |\\z)"
    if prefix not in text or suffix not in text:
        fail("release-notes.ps1 pattern changed")
    suffix = suffix.replace("\\z", "\\Z")
    samples = {
        "0.1.1": Path("/agent/repos/fuwa-plan/CHANGELOG.md"),
        "0.3.2": Path("/agent/repos/fuwa-note/CHANGELOG.md"),
        "0.6.0": Path("/agent/repos/fuwa-focus/CHANGELOG.md"),
    }
    for version, path in samples.items():
        if not path.is_file():
            print(f"skip release notes {path.parent.name} (no CHANGELOG on this machine)")
            continue
        body = path.read_text(encoding="utf-8")
        match = re.search(prefix + re.escape(version) + suffix, body)
        if not match or not match.group(1).strip():
            fail(f"{path.name} has no notes for {version}")
        print(f"release notes match {path.parent.name} {version}")


def checksums_are_signed_and_the_secret_stays_out() -> None:
    import base64

    pub_path = HERE / "fuwa-release.pub"
    pub = pub_path.read_text(encoding="utf-8")
    line = next(
        (ln.strip() for ln in pub.splitlines() if ln.strip() and not ln.startswith("untrusted comment:")),
        "",
    )
    raw = base64.b64decode(line)
    if len(raw) != 42 or raw[:2] != b"Ed":
        fail("fuwa-release.pub is not an Ed25519 minisign public key")
    key_id = raw[2:10][::-1].hex().upper()
    if key_id not in pub or line != "RWSN03CLnMgIN8rq+RsYDunRnAH0lh1MSnABtFNEhzHP6xBbLqarR0lw":
        fail(f"public key does not match the release key {key_id}")
    root = HERE.parent.parent
    sign = (HERE / "sign-sums.bat").read_text(encoding="utf-8")
    build = (HERE / "build-all.bat").read_text(encoding="utf-8")
    release = (HERE / "make-release.bat").read_text(encoding="utf-8")
    notes = (HERE / "release-notes.ps1").read_text(encoding="utf-8")
    readme = (root / "README.md").read_text(encoding="utf-8")
    ignore = (root / ".gitignore").read_text(encoding="utf-8")
    projects = (root / "app/src-tauri/src/projects.rs").read_text(encoding="utf-8")
    for name, text in (
        ("sign-sums.bat", sign),
        ("build-all.bat", build),
        ("make-release.bat", release),
    ):
        if "-G" in text:
            fail(f"{name} would generate a key")
    if 'signing\\fuwa-release.key' not in sign or "SHA256SUMS.txt.minisig" not in sign:
        fail("sign-sums.bat does not sign SHA256SUMS.txt with signing\\fuwa-release.key")
    if "signing\\minisign.exe" not in sign or "where minisign" not in sign:
        fail("sign-sums.bat does not look for minisign.exe in signing\\ or on PATH")
    if 'sign-sums.bat" "%HERE%" "%REL%"' not in build:
        fail("build-all.bat does not sign after writing SHA256SUMS.txt")
    if 'sign-sums.bat" "%HERE%" "%REL%" verify' not in release:
        fail("make-release.bat does not check the signature before publishing")
    if '-AppRoot "%HERE%"' not in release or "release-notes.ps1" not in release:
        fail("make-release.bat does not call release-notes.ps1 with -AppRoot")
    if "verify_release.py" not in release:
        fail("make-release.bat does not verify release artifacts before publishing")
    apk = (HERE / "build-apk.bat").read_text(encoding="utf-8")
    if "test-key-signing" not in apk:
        fail("build-apk.bat does not leave a test-key marker")
    if '"%REL%\\SHA256SUMS.txt.minisig"' not in release:
        fail("make-release.bat does not upload SHA256SUMS.txt.minisig")
    if "SHA256SUMS.txt.minisig" not in notes or "SHA256SUMS.txt.minisig" not in projects:
        fail("the release notes or the publish file list omit SHA256SUMS.txt.minisig")
    if "signing/" not in ignore or "signing/" not in readme:
        fail("signing/ is not kept gitignored in the docs")
    print("checksum signing uses fuwa-release.key and publishes SHA256SUMS.txt.minisig")


def bats_point_at_one_core_check() -> None:
    build_all = (HERE / "build-all.bat").read_text(encoding="utf-8")
    updater = (HERE / "updater.ps1").read_text(encoding="utf-8")
    plain = (HERE / "install-plain.bat").read_text(encoding="utf-8")
    if "layout.py\" verify" not in build_all and 'layout.py" verify' not in build_all:
        fail("build-all.bat does not call layout.py verify")
    if "layout.py\" core" not in build_all and 'layout.py" core' not in build_all:
        fail("build-all.bat does not call layout.py core")
    for name, text in (("build-all.bat", build_all), ("updater.ps1", updater), ("install-plain.bat", plain)):
        if "fuwa-core" not in text:
            fail(f"{name} does not look for fuwa-core")
    print("build-all, updater, and install-plain look for ../fuwa-core")


if __name__ == "__main__":
    bump_updates_the_version_files()
    layout_finds_core_and_runs_verify()
    ci_check_catches_deps_and_plugins()
    release_notes_pattern_matches_each_changelog()
    bats_point_at_one_core_check()
    checksums_are_signed_and_the_secret_stays_out()
    print("shared script checks passed")
