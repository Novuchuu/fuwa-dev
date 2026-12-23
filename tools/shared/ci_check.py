#!/usr/bin/env python3
import json
import re
import sys
from pathlib import Path

PLUGIN_CRATE = re.compile(r"^\s*(tauri-plugin-[a-z0-9-]+)\s*=")
PATH_INLINE = re.compile(r"path\s*=\s*\"([^\"]+)\"")
TS_PLUGIN = re.compile(r"@tauri-apps/plugin-([a-z0-9-]+)")


def core_root(app_root: Path) -> Path:
    return app_root.resolve().parent / "fuwa-core"


def check_core(app_root: Path) -> list[str]:
    errors: list[str] = []
    core = core_root(app_root)
    if not (core / "src").is_dir():
        errors.append(f"../fuwa-core/src is missing next to {app_root}")
        return errors
    for rel in ("package.json", "rust/Cargo.toml"):
        if not (core / rel).is_file():
            errors.append(f"../fuwa-core/{rel} is missing")
    return errors


def plugin_slug(crate: str) -> str:
    return crate.removeprefix("tauri-plugin-")


def parse_plugin_crates(cargo_toml: str) -> set[str]:
    slugs: set[str] = set()
    for line in cargo_toml.splitlines():
        m = PLUGIN_CRATE.match(line)
        if m:
            slugs.add(plugin_slug(m.group(1)))
    return slugs


def parse_conf_plugins(conf: dict) -> set[str]:
    plugins = conf.get("plugins")
    if not isinstance(plugins, dict):
        return set()
    return set(plugins.keys())


def scan_ts_plugins(app_dir: Path) -> set[str]:
    slugs: set[str] = set()
    src = app_dir / "src"
    if src.is_dir():
        for path in src.rglob("*"):
            if path.suffix not in {".ts", ".svelte", ".js", ".mjs"}:
                continue
            try:
                text = path.read_text(encoding="utf-8")
            except OSError:
                continue
            slugs.update(m.group(1) for m in TS_PLUGIN.finditer(text))
    for name in ("vite.config.js", "vite.config.ts"):
        cfg = app_dir / name
        if cfg.is_file():
            slugs.update(m.group(1) for m in TS_PLUGIN.finditer(cfg.read_text(encoding="utf-8")))
    return slugs


def rust_mentions_plugin(src_tauri: Path, slug: str) -> bool:
    ident = "tauri_plugin_" + slug.replace("-", "_")
    root = src_tauri / "src"
    if not root.is_dir():
        return False
    for path in root.rglob("*.rs"):
        try:
            if ident in path.read_text(encoding="utf-8"):
                return True
        except OSError:
            continue
    return False


def check_path_deps(manifest: Path) -> list[str]:
    if not manifest.is_file():
        return [f"missing {manifest}"]
    errors: list[str] = []
    root = manifest.parent
    section = ""
    for line in manifest.read_text(encoding="utf-8").splitlines():
        sec = re.match(r"^\[([^\]]+)\]", line)
        if sec:
            section = sec.group(1).lower()
            continue
        if "dependencies" not in section and not section.startswith("bin"):
            continue
        if section.startswith("build-dependencies"):
            continue
        m = PATH_INLINE.search(line)
        if not m:
            continue
        rel = m.group(1)
        if not (root / rel).resolve().exists():
            errors.append(f"missing path dependency {rel} in {manifest.name}")
    return errors


def check_plugins(app_root: Path) -> list[str]:
    errors: list[str] = []
    app = app_root / "app"
    cargo_path = app / "src-tauri" / "Cargo.toml"
    conf_path = app / "src-tauri" / "tauri.conf.json"
    src_tauri = app / "src-tauri"
    if not cargo_path.is_file():
        return errors
    crates = parse_plugin_crates(cargo_path.read_text(encoding="utf-8"))
    conf_slugs: set[str] = set()
    if conf_path.is_file():
        conf_slugs = parse_conf_plugins(json.loads(conf_path.read_text(encoding="utf-8")))
    ts_slugs = scan_ts_plugins(app)

    for slug in sorted(conf_slugs):
        if slug not in crates:
            errors.append(f"tauri.conf.json plugins.{slug} needs tauri-plugin-{slug} in Cargo.toml")
    for slug in sorted(ts_slugs):
        if slug not in crates:
            errors.append(f"@tauri-apps/plugin-{slug} is used in the frontend but Cargo.toml has no tauri-plugin-{slug}")
        elif not rust_mentions_plugin(src_tauri, slug):
            errors.append(f"@tauri-apps/plugin-{slug} needs a matching tauri_plugin_* registration in src-tauri/src")
    return errors


def check(app_root: Path) -> list[str]:
    app_root = app_root.resolve()
    errors = check_core(app_root)
    app = app_root / "app"
    errors.extend(check_path_deps(app / "src-tauri" / "Cargo.toml"))
    errors.extend(check_plugins(app_root))
    return errors


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: ci_check.py APPDIR", file=sys.stderr)
        return 2
    errors = check(Path(sys.argv[1]))
    for msg in errors:
        print(msg, file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())