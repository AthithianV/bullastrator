#!/usr/bin/env python3
"""Bump or verify Bullastrator workspace version files in sync."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

WORKSPACE_CRATES = (
    "bullastrator-cli",
    "bullastrator-core",
    "bullastrator-desktop",
    "bullastrator-storage",
    "bullastrator-web",
)

SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$")


def repo_root() -> Path:
    return Path(__file__).resolve().parents[4]


def replace_once(text: str, pattern: str, replacement: str, label: str, flags: int = 0) -> tuple[str, bool]:
    regex = re.compile(pattern, flags)
    match = regex.search(text)
    if not match:
        raise ValueError(f"Could not locate {label}")
    new_text = regex.sub(replacement, text, count=1)
    return new_text, new_text != text


def process_file(path: Path, updates: list[tuple[str, str, str, int]], check_only: bool) -> list[str]:
    text = path.read_text(encoding="utf-8")
    updated = text
    changed_labels: list[str] = []

    for pattern, replacement, label, flags in updates:
        next_text, changed = replace_once(updated, pattern, replacement, f"{path.name}: {label}", flags)
        if changed:
            changed_labels.append(label)
            updated = next_text

    if changed_labels and not check_only:
        path.write_text(updated, encoding="utf-8")

    return changed_labels


def main() -> int:
    parser = argparse.ArgumentParser(description="Bump or verify Bullastrator release version files.")
    parser.add_argument("version", help="Target semantic version (e.g. 0.2.8 or v0.2.8).")
    parser.add_argument("--check", action="store_true", help="Only verify files match the target version.")
    args = parser.parse_args()

    version = args.version.removeprefix("v").strip()
    if not SEMVER_RE.match(version):
        print(f"Error: invalid version '{args.version}' (expected X.Y.Z)", file=sys.stderr)
        return 2

    root = repo_root()
    file_specs: list[tuple[Path, list[tuple[str, str, str, int]]]] = [
        (
            root / "package.json",
            [(r'("version"\s*:\s*")[^"]+(")', rf"\g<1>{version}\g<2>", "version", 0)],
        ),
        (
            root / "package-lock.json",
            [
                (r'(\A\{\s*"name"\s*:\s*"bullastrator",\s*"version"\s*:\s*")[^"]+(")', rf"\g<1>{version}\g<2>", "top-level version", re.DOTALL),
                (r'("packages"\s*:\s*\{\s*""\s*:\s*\{\s*"name"\s*:\s*"bullastrator",\s*"version"\s*:\s*")[^"]+(")', rf"\g<1>{version}\g<2>", 'packages[""].version', re.DOTALL),
            ],
        ),
        (
            root / "crates" / "Cargo.toml",
            [(r'(\[workspace\.package\][^\[]*?version\s*=\s*")[^"]+(")', rf"\g<1>{version}\g<2>", "workspace.package.version", re.DOTALL)],
        ),
        (
            root / "crates" / "Cargo.lock",
            [
                (rf'(\[\[package\]\]\s*name\s*=\s*"{re.escape(crate)}"\s*version\s*=\s*")[^"]+(")', rf"\g<1>{version}\g<2>", crate, 0)
                for crate in WORKSPACE_CRATES
            ],
        ),
        (
            root / "crates" / "bullastrator_desktop" / "tauri.conf.json",
            [(r'("version"\s*:\s*")[^"]+(")', rf"\g<1>{version}\g<2>", "version", 0)],
        ),
    ]

    out_of_sync = False
    for path, updates in file_specs:
        if not path.exists():
            print(f"Error: missing file {path}", file=sys.stderr)
            return 1
        changed = process_file(path, updates, check_only=args.check)
        rel = path.relative_to(root)
        if changed:
            out_of_sync = True
            verb = "needs update" if args.check else "updated"
            print(f"{verb}: {rel} ({', '.join(changed)})")
        else:
            print(f"ok: {rel}")

    if args.check and out_of_sync:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
