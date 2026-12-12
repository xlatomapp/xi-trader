#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
out="$(realpath -m "${1:?absolute wheelhouse path required}")"
mkdir -p "$out"
cd "$root"
python scripts/verify-vendor.py
(cd vendor/nautilus/python && maturin build --locked --interpreter "$(command -v python)" --out "$out")
python -m pip wheel --no-deps --no-build-isolation --wheel-dir "$out" ./xi/python
