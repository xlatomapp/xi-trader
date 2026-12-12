#!/usr/bin/env python3
"""Inventory inherited names and reject stale Cargo executable environment keys."""
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# Inventory tracked source, tests, configuration and documentation; no build caches.
paths = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT).decode().split("\0")
old = re.compile(r"nautilus", re.IGNORECASE)
bad_exe = re.compile(r"CARGO_BIN_EXE_" + "nauti" + r"lus", re.IGNORECASE)
HISTORICAL_GENERATORS = {"test_data/nautilus/catalog_1_231_0/generate.py"}
hits = []
errors = []
old_python = re.compile(r"\b(?:from|import)\s+(?:nautilus_trader|xi_trading)\b")
old_binding = re.compile(r'["\'](?:nautilus_trader|xi_trading)\.(?:_libxi|_libnautilus)\b')
for name in paths:
    if not name:
        continue
    path = ROOT / name
    if path.is_symlink() or not path.is_file():
        continue
    data = path.read_bytes()
    if b"\0" in data:
        continue
    try:
        source = data.decode("utf-8")
    except UnicodeDecodeError:
        continue
    if old.search(name):
        hits.append(f"{name}: path")
    for line_no, line in enumerate(source.splitlines(), 1):
        if old.search(line):
            hits.append(f"{name}:{line_no}: {line.strip()[:240]}")
        if name in HISTORICAL_GENERATORS:
            continue  # Exact historical fixture generator, pinned to original version.
        if ((path.suffix == ".rs" and bad_exe.search(line))
            or (path.suffix in {".py", ".pyi"} and name != "scripts/migrate-xi-trader.py" and old_python.search(line))
            or (path.suffix == ".rs" and old_binding.search(line))):
            errors.append(f"{name}:{line_no}: {line.strip()}")
out = ROOT / "ci-evidence"
out.mkdir(exist_ok=True)
(out / "namespace-inventory.txt").write_text("\n".join(hits) + "\n", encoding="utf-8")
print(f"Namespace inventory: {len(hits)} entries (includes attribution and protocol compatibility)")
if errors:
    raise SystemExit("Stale executable or Python package references:\n" + "\n".join(errors))
print("PASS: no stale Cargo executable or Python import/binding identifiers")
