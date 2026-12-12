#!/usr/bin/env python3
"""Stage exact reference source and independent Xi Rust facade, without modifying old source."""
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import stat
import sys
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
    for p in root.rglob("*"):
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

def install(archive):
    if TARGET.exists() or TARGET.is_symlink() or XI.exists():
        raise ValueError("refusing to overwrite existing foundation")
    with zipfile.ZipFile(archive) as z:
        roots = {PurePosixPath(x.filename).parts[0] for x in z.infolist()}
        if len(roots) != 1:
            raise ValueError("unexpected archive root")
        entries = {}
        for item in z.infolist():
            if item.is_dir():
                continue
            path = PurePosixPath(item.filename)
            if path.is_absolute() or ".." in path.parts or "\\" in item.filename or len(path.parts) < 2:
                raise ValueError(f"unsafe archive member: {item.filename}")
            name = "/".join(path.parts[1:])
            if name in entries:
                raise ValueError(f"duplicate: {name}")
            raw = item.external_attr >> 16
            mode = "120000" if stat.S_ISLNK(raw) else "100755" if raw & 0o111 else "100644"
            entries[name] = (mode, z.read(item))
    actual = digest([[n, m, hashlib.sha256(b).hexdigest()] for n, (m, b) in entries.items()])
    if actual != EXPECTED or len(entries) != 5895:
        raise ValueError(f"archive differs from supplied snapshot: {actual}, {len(entries)} files")
    TARGET.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TARGET.parent) as tmp:
        staged = Path(tmp) / "source"
        staged.mkdir()
        links = []
        for name, (mode, data) in entries.items():
            p = staged / name
            p.parent.mkdir(parents=True, exist_ok=True)
            if mode == "120000":
                links.append((p, data.decode()))
            else:
                p.write_bytes(data)
                p.chmod(0o755 if mode == "100755" else 0o644)
        for p, value in links:
            if Path(value).is_absolute() or not (p.parent / value).resolve().is_relative_to(staged.resolve()):
                raise ValueError(f"unsafe symlink {p}")
            p.symlink_to(value)
        verify(staged)
        staged.rename(TARGET)

def write(relative, text):
    path = XI / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")

def scaffold():
    write("Cargo.toml", """[workspace]
resolver = "2"
members = ["crates/xi-model", "crates/xi-engine", "crates/xi-trader"]

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.100.1"
license = "LGPL-3.0-only"
publish = false

[workspace.dependencies]
xi-model = { path = "crates/xi-model" }
xi-engine = { path = "crates/xi-engine" }
nautilus-model = { path = "../vendor/nautilus/crates/model", version = "=0.70.0" }
nautilus-core = { path = "../vendor/nautilus/crates/core", version = "=0.70.0" }
nautilus-common = { path = "../vendor/nautilus/crates/common", version = "=0.70.0" }
nautilus-backtest = { path = "../vendor/nautilus/crates/backtest", version = "=0.70.0" }
nautilus-trading = { path = "../vendor/nautilus/crates/trading", version = "=0.70.0" }

[patch.crates-io]
pyo3-stub-gen = { path = "../vendor/nautilus/crates/pyo3-stubgen/src/metadata" }
""")
    for name, deps, src in [
        ("xi-model", "nautilus-model.workspace = true\n\n[features]\ndefault = [\"high-precision\"]\nhigh-precision = [\"nautilus-model/high-precision\"]\n", "pub use nautilus_model::*;\n"),
        ("xi-engine", "nautilus-core.workspace = true\nnautilus-common.workspace = true\nnautilus-backtest.workspace = true\nnautilus-trading.workspace = true\nxi-model.workspace = true\n", "pub use nautilus_backtest as backtest;\npub use nautilus_common as common;\npub use nautilus_core as core;\npub use nautilus_trading as trading;\npub use xi_model as model;\n"),
        ("xi-trader", "xi-model.workspace = true\nxi-engine.workspace = true\n", "pub use xi_engine as engine;\npub use xi_engine::{backtest, common, core, trading};\npub use xi_model as model;\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn model_type_identity() {\n        let _: Option<xi_model::identifiers::InstrumentId> = None::<xi_engine::model::identifiers::InstrumentId>;\n    }\n}\n"),
    ]:
        write(f"crates/{name}/Cargo.toml", f'[package]\nname = "{name}"\nversion.workspace = true\nedition.workspace = true\nrust-version.workspace = true\nlicense.workspace = true\npublish.workspace = true\n\n[dependencies]\n{deps}')
        write(f"crates/{name}/src/lib.rs", src)
    write("python/pyproject.toml", """[build-system]
requires = ["setuptools>=68"]
build-backend = "setuptools.build_meta"

[project]
name = "xi-trader"
version = "0.1.0"
requires-python = ">=3.13,<3.16"
dependencies = ["nautilus-trader==2.0.0rc11"]

[tool.setuptools.packages.find]
include = ["xi_trader*"]
""")
    write("python/xi_trader/__init__.py", '"""Xi public facade; inherited native objects are re-exported unchanged."""\n__version__ = "0.1.0"\n')
    for name in ("model", "backtest", "trading", "config", "common", "core", "data", "execution", "risk", "portfolio", "live", "indicators", "persistence"):
        write(f"python/xi_trader/{name}.py", f'"""Xi facade for the inherited {name} API."""\nfrom nautilus_trader.{name} import *  # noqa: F403\n')
    write("python/tests/test_facade.py", """import unittest

class FacadeTests(unittest.TestCase):
    def test_native_identity(self):
        from xi_trader.model import InstrumentId
        from nautilus_trader.model import InstrumentId as Original
        self.assertIs(InstrumentId, Original)

    def test_engine_identity(self):
        from xi_trader.backtest import BacktestEngine
        from nautilus_trader.backtest import BacktestEngine as Original
        self.assertIs(BacktestEngine, Original)

if __name__ == "__main__":
    unittest.main()
""")
    write("README.md", "# Xi Trader staged integration workspace\n\nLocal path dependencies use the pinned source under ../vendor/nautilus. The old root migration remains temporarily for comparison; do not build or publish it as the new architecture. The Python prototype requires a wheel built locally from the vendor snapshot. No PyPI fallback is acceptable for the eventual release installer. Lockfile, compilation and package integration remain pending.\n")

if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1] == "--verify":
        verify(TARGET)
    elif len(sys.argv) == 2:
        install(Path(sys.argv[1]))
        scaffold()
    else:
        raise SystemExit("usage: bootstrap-vendor.py ARCHIVE | --verify")
