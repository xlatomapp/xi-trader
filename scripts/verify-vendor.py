#!/usr/bin/env python3
"""Stage exact reference source and independent Xi Rust facade, without modifying old source."""
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import stat
import sys
import subprocess
import tempfile
import zipfile

PIN = "163e3df71ddc28b79b516b57b68e852bf09eb025"
EXPECTED = "cbe4c105b48f47935d9863340da523184252e3ab37a8a3f968fd2f1f71ca5503"
ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "vendor/nautilus"
XI = ROOT / "xi"

def digest(entries):
    return hashlib.sha256(json.dumps(sorted(entries), separators=(",", ":"), ensure_ascii=True).encode()).hexdigest()

def tree(root):
    rows = []
    for name in subprocess.check_output(["git", "ls-files", "-z", "--", "vendor/nautilus"], cwd=ROOT).decode().split("\0"):
        if not name:
            continue
        p = ROOT / name
        if not p.is_file() and not p.is_symlink():
            raise ValueError(f"Missing tracked vendor file: {name}")
        if p.is_symlink():
            mode, data = "120000", os.readlink(p).encode()
        elif p.is_file():
            mode, data = ("100755" if p.stat().st_mode & 0o111 else "100644"), p.read_bytes()
        else:
            continue
        rows.append([p.relative_to(root).as_posix(), mode, hashlib.sha256(data).hexdigest()])
    return rows

def verify(root):
    rows = tree(root)
    if len(rows) != 5895 or digest(rows) != EXPECTED:
        raise ValueError(f"vendor tree mismatch: {len(rows)} files, {digest(rows)}")
    print(json.dumps({"pin": PIN, "files": len(rows), "tree_sha256": EXPECTED, "verified": True}))


if __name__ == "__main__":
    verify(TARGET)
