#!/usr/bin/env python3
"""Find the sibling fuwa-core and run one app's verify script.

build-all.bat verify APPDIR calls `layout.py verify APPDIR`.
The updater and install-plain.bat look for the same ../fuwa-core/src folder.
"""
import subprocess
import sys
from pathlib import Path


def core_src(app_root: Path) -> Path:
    return app_root.resolve().parent / "fuwa-core" / "src"


def verify(app_root: Path) -> int:
    core = core_src(app_root)
    if not core.is_dir():
        print(f"../fuwa-core is missing next to {app_root}", file=sys.stderr)
        return 1
    print(f"Using {core.parent}")
    return subprocess.call(["npm", "run", "verify"], cwd=app_root / "app")


def main() -> int:
    if len(sys.argv) != 3 or sys.argv[1] not in {"verify", "core"}:
        print("usage: layout.py verify|core APPDIR", file=sys.stderr)
        return 2
    app = Path(sys.argv[2])
    if sys.argv[1] == "core":
        core = core_src(app)
        print(core if core.is_dir() else "")
        return 0 if core.is_dir() else 1
    return verify(app)


if __name__ == "__main__":
    sys.exit(main())
