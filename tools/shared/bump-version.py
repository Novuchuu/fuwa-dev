#!/usr/bin/env python3
"""Set the app version everywhere it is written, so the desktop app, the APK and the tag agree.

    python3 tools/shared/bump-version.py 0.2.0

Run it from the app folder, or set FUWA_APP to that folder. The app's tools/bump-version.py
sets FUWA_APP and calls this file.

Changes app/package.json, app/package-lock.json, app/src-tauri/tauri.conf.json and app/src-tauri/Cargo.toml.
Tauri derives the Android versionCode from this (major*1000000 + minor*1000 + patch), so it only ever goes up.
"""
import json
import os
import re
import sys
from pathlib import Path


def app_root() -> Path:
    env = os.environ.get("FUWA_APP")
    if env:
        return Path(env)
    cwd = Path.cwd()
    if (cwd / "app" / "package.json").is_file():
        return cwd
    print("usage: bump-version.py MAJOR.MINOR.PATCH", file=sys.stderr)
    print("run it from the app folder, or set FUWA_APP", file=sys.stderr)
    raise SystemExit(2)


def set_json(path: Path, update) -> None:
    raw = path.read_bytes().decode("utf-8")
    nl = "\r\n" if "\r\n" in raw else "\n"
    data = json.loads(raw)
    update(data)
    path.write_bytes((json.dumps(data, indent=2, ensure_ascii=False) + "\n").replace("\n", nl).encode("utf-8"))


def main() -> int:
    if len(sys.argv) != 2 or not re.fullmatch(r"\d+\.\d+\.\d+", sys.argv[1]):
        print("usage: bump-version.py MAJOR.MINOR.PATCH", file=sys.stderr)
        return 2
    v = sys.argv[1]
    root = app_root()
    app = root / "app"

    def top(d):
        d["version"] = v

    def lock(d):
        d["version"] = v
        if "" in d.get("packages", {}):
            d["packages"][""]["version"] = v

    set_json(app / "package.json", top)
    set_json(app / "src-tauri" / "tauri.conf.json", top)
    if (app / "package-lock.json").exists():
        set_json(app / "package-lock.json", lock)

    cargo = app / "src-tauri" / "Cargo.toml"
    text = cargo.read_bytes().decode("utf-8")
    # Only the version line inside [package], never a dependency's.
    new, n = re.subn(r'(\[package\][^\[]*?\nversion\s*=\s*")[^"]+(")', rf"\g<1>{v}\g<2>", text, count=1)
    if n != 1:
        print("could not find the [package] version in Cargo.toml", file=sys.stderr)
        return 1
    cargo.write_bytes(new.encode("utf-8"))

    print(f"version is now {v}. Add a section for it at the top of CHANGELOG.md.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
