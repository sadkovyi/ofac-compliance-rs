"""Check a proposed Git tag against the crate version (Python 3.11+)."""

import sys
import tomllib
from pathlib import Path

if len(sys.argv) != 2:
    sys.exit("Usage: check-release-tag.py <tag>")

manifest = Path(__file__).resolve().parents[2] / "Cargo.toml"
with manifest.open("rb") as source:
    version = tomllib.load(source)["package"]["version"]

expected = f"v{version}"
if sys.argv[1] != expected:
    sys.exit(f"Tag {sys.argv[1]!r} differs from the Cargo release tag {expected!r}")
print(f"{expected} matches Cargo.toml")
