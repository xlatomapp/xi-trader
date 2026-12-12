#!/usr/bin/env python3
"""Conservative M0 cleanup of active source documentation, not wire values."""
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
UPSTREAM = "https://github.com/nautechsystems/nautilus_trader"
LOCAL = "https://github.com/xlatomapp/xi-trader"
paths = set(subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT).decode().split("\0"))
changes = {}
for name in sorted(paths):
    p = ROOT / name
    if not name.startswith(("crates/", "python/", "docs/", "examples/")) or not p.is_file():
        continue
    if any(part in {"test_data", "fixtures", "benches"} for part in p.relative_to(ROOT).parts):
        continue
    if p.suffix not in {".rs", ".md", ".toml"}:
        continue
    old = p.read_text(encoding="utf-8")
    new = []
    fenced = False
    for line in old.splitlines(keepends=True):
        stripped = line.lstrip()
        if p.suffix == ".md" and stripped.startswith(("~~~", chr(96)*3)):
            fenced = not fenced
            new.append(line)
            continue
        prose = (
            (p.suffix == ".rs" and stripped.startswith(("//!", "///")))
            or (p.suffix == ".md" and not fenced)
            or (p.name == "Cargo.toml" and stripped.startswith("description ="))
        )
        if not prose or re.search(r"copyright|license|disclaimer|attribution|upstream|historical|legacy|regression|hash|referrer|referral|partner|broker.tag|builder.code|compatib|fixture", line, re.I):
            new.append(line)
            continue
        # Only retarget repository paths that actually exist in the tracked tree.
        def local_link(m):
            kind, target = m.groups()
            if target in paths or any(x.startswith(target.rstrip("/") + "/") for x in paths):
                return f"{LOCAL}/{kind}/main/{target}"
            return m.group(0)
        line = re.sub(re.escape(UPSTREAM) + r"/(tree|blob)/develop/([A-Za-z0-9_./-]+)", local_link, line)
        line = re.sub(r"\[(?:XiTrader|Xi Trader)\]\(https://nautilustrader\.io/?\)", "Xi Trader", line)
        line = re.sub(r"\[xi_trader\]\(https://pypi\.org/project/nautilus_trader/?\)", chr(96)+"xi_trader"+chr(96), line)
        line = re.sub(r"\bNautilus(?:Trader)?\b", "Xi Trader", line) if "http" not in line and chr(96) not in line else line
        new.append(line)
    updated = "".join(new)
    if updated != old:
        changes[name] = sum(a != b for a,b in zip(old.splitlines(),updated.splitlines()))
        p.write_text(updated, encoding="utf-8")
print(json.dumps({"files": len(changes), "lines": sum(changes.values()), "changes": changes}, indent=2))
