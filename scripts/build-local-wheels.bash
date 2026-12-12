#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
out="$(python -c 'import pathlib,sys; print(pathlib.Path(sys.argv[1]).resolve())' "${1:?wheelhouse path required}")"
mkdir -p "$out"
if compgen -G "$out/*.whl" > /dev/null; then
    echo "Use an empty wheelhouse to prevent stale wheel selection." >&2
    exit 1
fi
cd "$root"
python scripts/verify-vendor.py
(cd vendor/nautilus/python && maturin build --locked --interpreter "$(command -v python)" --out "$out")
python -m pip wheel --no-deps --no-build-isolation --wheel-dir "$out" ./xi/python
