#!/usr/bin/env python3
"""Inspect and stage a candidate upstream snapshot without touching active vendor."""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]

def fingerprint(rows):
    return hashlib.sha256(json.dumps(sorted(rows), separators=(",", ":"), ensure_ascii=True).encode()).hexdigest()

def entries(archive):
    result = {}
    with zipfile.ZipFile(archive) as z:
        roots = {PurePosixPath(i.filename).parts[0] for i in z.infolist() if i.filename}
        if len(roots) != 1:
            raise ValueError("expected one archive root")
        for i in z.infolist():
            if i.is_dir():
                continue
            p = PurePosixPath(i.filename)
            if p.is_absolute() or ".." in p.parts or "\\" in i.filename or len(p.parts) < 2:
                raise ValueError("unsafe archive member")
            name = "/".join(p.parts[1:])
            if name in result or ".git" in p.parts:
                raise ValueError("duplicate or forbidden member")
            raw = i.external_attr >> 16
            mode = "120000" if stat.S_ISLNK(raw) else "100755" if raw & 0o111 else "100644"
            result[name] = (mode, z.read(i))
    for name in result:
        if any(str(p) in result for p in PurePosixPath(name).parents if str(p) != "."):
            raise ValueError("file/directory collision")
    for required in ("Cargo.toml", "Cargo.lock", "LICENSE", "python/pyproject.toml"):
        if required not in result or result[required][0] == "120000":
            raise ValueError(f"missing regular file {required}")
    return result

def inspect(archive):
    data = entries(archive)
    return {"files": len(data), "archive_sha256": hashlib.sha256(Path(archive).read_bytes()).hexdigest(),
            "tree_sha256": fingerprint([[n,m,hashlib.sha256(b).hexdigest()] for n,(m,b) in data.items()])}

def stage(archive, destination, pin, expected):
    if not re.fullmatch(r"[0-9a-f]{40}", pin) or not re.fullmatch(r"[0-9a-f]{64}", expected):
        raise ValueError("require exact commit label and independently approved tree hash")
    dest = Path(destination).resolve()
    active = (ROOT / "vendor/nautilus").resolve()
    if dest == active or dest.is_relative_to(active) or active.is_relative_to(dest) or dest.exists():
        raise ValueError("destination must be new and separate from active vendor")
    data = entries(archive)
    rows = [[n,m,hashlib.sha256(b).hexdigest()] for n,(m,b) in data.items()]
    if fingerprint(rows) != expected:
        raise ValueError("candidate fingerprint mismatch")
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        tree = Path(tmp)/"source"
        tree.mkdir()
        for name,(mode,blob) in data.items():
            if mode == "120000":
                continue
            p = tree/name
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(blob)
            p.chmod(0o755 if mode == "100755" else 0o644)
        for name,(mode,blob) in data.items():
            if mode != "120000":
                continue
            p = tree/name
            value = blob.decode()
            if not value or Path(value).is_absolute() or not (p.parent/value).resolve().is_relative_to(tree.resolve()):
                raise ValueError("unsafe symbolic link")
            p.parent.mkdir(parents=True, exist_ok=True)
            p.symlink_to(value)
        actual = []
        for p in tree.rglob("*"):
            if p.is_symlink():
                mode, blob = "120000", os.readlink(p).encode()
                if not p.resolve().is_relative_to(tree.resolve()):
                    raise ValueError("escaping symlink chain")
            elif p.is_file():
                mode, blob = ("100755" if p.stat().st_mode & 0o111 else "100644"), p.read_bytes()
            else:
                continue
            actual.append([p.relative_to(tree).as_posix(),mode,hashlib.sha256(blob).hexdigest()])
        if fingerprint(actual) != expected:
            raise ValueError("staged tree differs")
        tree.rename(dest)
    return {"commit_label":pin,"tree_sha256":expected,"files":len(rows),"staged":str(dest),"active_vendor_changed":False}

def main():
    p=argparse.ArgumentParser(description=__doc__)
    sub=p.add_subparsers(dest="command",required=True)
    i=sub.add_parser("inspect")
    i.add_argument("archive",type=Path)
    s=sub.add_parser("stage")
    s.add_argument("archive",type=Path)
    s.add_argument("destination",type=Path)
    s.add_argument("--commit",required=True)
    s.add_argument("--tree-sha256",required=True)
    a=p.parse_args()
    print(json.dumps(inspect(a.archive) if a.command=="inspect" else stage(a.archive,a.destination,a.commit,a.tree_sha256),indent=2))

if __name__=="__main__":
    main()
