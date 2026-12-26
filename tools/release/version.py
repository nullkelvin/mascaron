#!/usr/bin/env python3
"""One version for everything.

    tools/release/version.py          shows it, and fails if a file disagrees
    tools/release/version.py 0.2.0    sets it everywhere
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
V = r"(\d+\.\d+\.\d+)"
FILES = {
    "pyproject.toml": [rf'^version = "{V}"'],
    "src/mascaron/__init__.py": [rf'__version__ = "{V}"'],
    "players/js/package.json": [rf'"version": "{V}"'],
    "players/python/pyproject.toml": [rf'^version = "{V}"'],
    "players/java/gradle.properties": [rf"^VERSION_NAME={V}"],
    "players/csharp/Directory.Build.props": [rf"<Version>{V}</Version>"],
    "players/dart/pubspec.yaml": [rf"^version: {V}"],
    "players/rust/Cargo.toml": [rf'^version = "{V}"'],
    "players/rust/egui/Cargo.toml": [rf'^version = "{V}"', rf'^mascaron = {{ version = "{V}"'],
    "players/rust/iced/Cargo.toml": [rf'^version = "{V}"', rf'^mascaron = {{ version = "{V}"'],
    "players/rust/slint/Cargo.toml": [rf'^version = "{V}"', rf'^mascaron = {{ version = "{V}"'],
    "players/cpp/CMakeLists.txt": [rf"VERSION {V} LANGUAGES", rf"GIT_TAG {V}"],
    "maker/core/Cargo.toml": [rf'^version = "{V}"'],
    "maker/Cargo.lock": [rf'^name = "mascaron-maker"\nversion = "{V}"', rf'^name = "mascaron-maker-wasm"\nversion = "{V}"'],
    "maker/wasm/Cargo.toml": [rf'^version = "{V}"'],
    "maker/js/package.json": [rf'"version": "{V}"'],
    "maker/dart/pubspec.yaml": [rf"^version: {V}"],
    "maker/c/CMakeLists.txt": [rf"VERSION {V} LANGUAGES", rf"GIT_TAG {V}"],
    "maker/readme.md": [rf'dev\.mascaron:[a-z-]+:{V}"', rf"GIT_TAG {V}"],
    "readme.md": [rf'dev\.mascaron:[a-z-]+:{V}"'],
    "site/public/index.html": [rf'dev\.mascaron:[a-z-]+:{V}\\"', rf"mascaron/{V}/players"],
    "site/public/llms.txt": [rf'dev\.mascaron:[a-z-]+:{V}"', rf"from version {V}", rf"mascaron/{V}/players"],
    "players/readme.md": [rf'dev\.mascaron:[a-z-]+:{V}"', rf'from: "{V}"', rf"GIT_TAG {V}", rf"mascaron/{V}/players"],
}


def main():
    new = sys.argv[1] if len(sys.argv) > 1 else None
    if new and not re.fullmatch(V, new):
        sys.exit("A version looks like 0.2.0")
    found = {}
    for name, patterns in FILES.items():
        path = ROOT / name
        text = path.read_text()
        for pattern in patterns:
            hits = re.findall(pattern, text, re.M)
            if not hits:
                sys.exit(f"{name} has no version where one is expected: {pattern}")
            for hit in hits:
                found.setdefault(hit, set()).add(name)
            if new:
                text = re.sub(pattern, lambda m: m[0].replace(m[1], new), text, flags=re.M)
        if new:
            path.write_text(text)
    if new:
        print(f"{', '.join(found)} -> {new}. Now run maker/build.sh, and add a line to players/dart/CHANGELOG.md and maker/dart/CHANGELOG.md.")
    elif len(found) > 1:
        sys.exit("The versions differ:\n" + "\n".join(f"  {v}: {', '.join(sorted(f))}" for v, f in found.items()))
    else:
        print(*found)


main()
