#!/usr/bin/env python3
import hashlib
import json
import sys
from pathlib import Path

MAX_SUMS = 16 * 1024
MAX_FILE = 512 * 1024 * 1024


def fail(msg: str) -> None:
    print(msg, file=sys.stderr)
    raise SystemExit(1)


def sha256_hex(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while True:
            chunk = f.read(1 << 20)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: verify_release.py APPDIR RELEASEDIR", file=sys.stderr)
        return 2
    app = Path(sys.argv[1])
    rel = Path(sys.argv[2])
    if (app / "apk" / "test-key-signing").is_file():
        fail("The Android app was signed with the TEST key (apk\\test-key-signing is set).")
    text = (app / "app" / "package.json").read_text(encoding="utf-8")
    version = json.loads(text)["version"]
    manifest = json.loads((app / "fuwa-app.json").read_text(encoding="utf-8"))
    slug = manifest["slug"]
    names = manifest.get("releaseFiles") or [
        f"{{slug}}-{{version}}-setup.exe",
        f"{{slug}}-{{version}}.apk",
        "SHA256SUMS.txt",
        "SHA256SUMS.txt.minisig",
    ]
    artifacts = []
    for pattern in names:
        name = pattern.replace("{slug}", slug).replace("{version}", version)
        if name in {"SHA256SUMS.txt", "SHA256SUMS.txt.minisig"}:
            continue
        artifacts.append(name)
    sums_path = rel / "SHA256SUMS.txt"
    raw = sums_path.read_bytes()
    if len(raw) > MAX_SUMS:
        fail("SHA256SUMS.txt is far too large.")
    listed: dict[str, str] = {}
    for line in raw.decode("utf-8", errors="replace").splitlines():
        line = line.rstrip("\r")
        if not line.strip():
            continue
        if "  " not in line:
            fail(f"SHA256SUMS.txt has a bad line: {line}")
        digest, fname = line.split("  ", 1)
        if len(digest) != 64 or not all(c in "0123456789abcdefABCDEF" for c in digest):
            fail("SHA256SUMS.txt has a bad hash.")
        listed[fname] = digest.lower()
    for name in artifacts:
        if name not in listed:
            fail(f"SHA256SUMS.txt doesn't list {name}.")
        path = rel / name
        if not path.is_file():
            fail(f"{name} is missing from the release folder.")
        if path.stat().st_size > MAX_FILE:
            fail(f"{name} is far too large to check.")
        got = sha256_hex(path)
        if got != listed[name]:
            fail(f"{name} doesn't match SHA256SUMS.txt.")
    print("release artifacts match SHA256SUMS.txt")
    return 0


if __name__ == "__main__":
    sys.exit(main())