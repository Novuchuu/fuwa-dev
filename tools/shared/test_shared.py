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


def layout_finds_core_and_runs_verify() -> None:
    tmp = Path(tempfile.mkdtemp(prefix="fuwa-layout-"))
    try:
        app_root = tmp / "fuwa-plan"
        (app_root / "app").mkdir(parents=True)
        core = tmp / "fuwa-core" / "src"
        core.mkdir(parents=True)
        (core / "marker.txt").write_text("ok\n")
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
        print("layout.py finds ../fuwa-core and runs npm run verify in the app")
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
        body = path.read_text(encoding="utf-8")
        match = re.search(prefix + re.escape(version) + suffix, body)
        if not match or not match.group(1).strip():
            fail(f"{path.name} has no notes for {version}")
        print(f"release notes match {path.parent.name} {version}")


def bats_point_at_one_core_check() -> None:
    build_all = (HERE / "build-all.bat").read_text(encoding="utf-8")
    updater = (HERE / "updater.ps1").read_text(encoding="utf-8")
    plain = (HERE / "install-plain.bat").read_text(encoding="utf-8")
    if "layout.py\" verify" not in build_all and 'layout.py" verify' not in build_all:
        fail("build-all.bat does not call layout.py verify")
    for name, text in (("build-all.bat", build_all), ("updater.ps1", updater), ("install-plain.bat", plain)):
        if "fuwa-core" not in text:
            fail(f"{name} does not look for fuwa-core")
    print("build-all, updater, and install-plain look for ../fuwa-core")


if __name__ == "__main__":
    bump_updates_the_version_files()
    layout_finds_core_and_runs_verify()
    release_notes_pattern_matches_each_changelog()
    bats_point_at_one_core_check()
    print("shared script checks passed")
