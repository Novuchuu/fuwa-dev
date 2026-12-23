#!/usr/bin/env python3
"""Find the sibling fuwa-core and run one app's verify script.

build-all.bat verify APPDIR calls `layout.py verify APPDIR`.
The updater and install-plain.bat look for the same ../fuwa-core/src folder.
"""
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def core_src(app_root: Path) -> Path:
    return app_root.resolve().parent / "fuwa-core" / "src"


def verify(app_root: Path) -> int:
    errors = _load_ci_check().check(app_root)
    if errors:
        for msg in errors:
            print(msg, file=sys.stderr)
        return 1
    core = core_src(app_root)
    print(f"Using {core.parent}")
    r = subprocess.call(["npm", "run", "verify"], cwd=app_root / "app")
    if r != 0:
        return r
    return 0


def _load_ci_check():
    import importlib.util

    spec = importlib.util.spec_from_file_location("fuwa_ci_check", HERE / "ci_check.py")
    mod = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(mod)
    return mod


def main() -> int:
    if len(sys.argv) != 3 or sys.argv[1] not in {"verify", "core"}:
        print("usage: layout.py verify|core APPDIR", file=sys.stderr)
        return 2
    app = Path(sys.argv[2])
    if sys.argv[1] == "core":
        mod = _load_ci_check()
        errs = mod.check_core(app)
        if errs:
            for msg in errs:
                print(msg, file=sys.stderr)
            return 1
        print(core_src(app))
        return 0
    return verify(app)


if __name__ == "__main__":
    sys.exit(main())
