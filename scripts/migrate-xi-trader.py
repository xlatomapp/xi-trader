#!/usr/bin/env python3
"""One-time, conservative Python/product identity migration for M0.

Rust xi_trading:: and the xi-trading strategy crate remain distinct from
the Python package. Preserve historical evidence, captured data, licenses,
upstream URLs, and explicitly identified compatibility bytes.
"""
from pathlib import Path
import ast
import json
import re
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
SKIP_ROOTS = {"upstream", "validation", "test_data", ".git", "ci-evidence"}
SKIP_NAMES = {"LICENSE", "COPYING", "TRADEMARK.md"}
DIST_PATHS = {
    "python/pyproject.toml", "python/uv.lock",
    "python/xi_trading/__init__.py",
    "scripts/test-python-isolation.bash",
    "scripts/benchmark-backtest-versions.py",
    "scripts/ci/test-wheel-isolation.bash",
    "scripts/ci/test-wheel.bash",
    "scripts/ci/test-python-isolation-setup.bash",
    ".docker/jupyterlab.dockerfile",
}
# These are project-owned identifiers, not venue fields or persisted schema keys.
IDENTIFIERS = {
    "nautilus_strategy": "xi_strategy",
    "nautilus_actor": "xi_actor",
    "nautilus_execution_algorithm": "xi_execution_algorithm",
    "create_standard_nautilus_headers": "create_standard_xi_headers",
    "block_on_nautilus_with": "block_on_xi_with",
    "block_on_nautilus": "block_on_xi",
    "block_in_place_on_nautilus": "block_in_place_on_xi",
    "is_on_nautilus_runtime": "is_on_xi_runtime",
    "on_nautilus_runtime": "on_xi_runtime",
    "_shutdown_nautilus_runtime": "_shutdown_xi_runtime",
    "CARGO_BIN_EXE_nautilus": "CARGO_BIN_EXE_xi",
    "CARGO_BIN_EXE_nautilus-blockchain": "CARGO_BIN_EXE_xi-blockchain",
    "nautilus-import-ok": "xi-import-ok",
}
IDENTIFIER_PATTERN = re.compile(
    r"(?<![A-Za-z0-9_])(?:"
    + "|".join(re.escape(k) for k in sorted(IDENTIFIERS, key=len, reverse=True))
    + r")(?![A-Za-z0-9_])"
)
# Preserve upstream URLs verbatim rather than misrepresenting ownership.
URL = re.compile(r"https?://[^\s\"'<>)]+")


def transform(path, source):
    def replace(chunk):
        chunk = chunk.replace("Xi Trading", "Xi Trader").replace("XiTrading", "XiTrader")
        # Rust strategy crate paths are intentionally kept, including in docs.
        chunk = re.sub(r"\bxi_trading(?!\s*::)(?=[./\s\"'(),\x60\[\]:]|$)", "xi_trader", chunk)
        chunk = IDENTIFIER_PATTERN.sub(lambda m: IDENTIFIERS[m.group()], chunk)
        if path in DIST_PATHS:
            chunk = chunk.replace("xi-trading", "xi-trader")
        if path == "Makefile":
            chunk = chunk.replace("PROJECT?=xi-trading", "PROJECT?=xi-trader")
        if path == "scripts/validate-xi-migration.py":
            chunk = chunk.replace("=='xi-trading'", "=='xi-trader'")
        if path == "README.md":
            chunk = chunk.replace("Python distribution: \x60xi-trading\x60", "Python distribution: \x60xi-trader\x60")
        return chunk

    out, start = [], 0
    for m in URL.finditer(source):
        out.extend((replace(source[start:m.start()]), m.group()))
        start = m.end()
    out.append(replace(source[start:]))
    return "".join(out)


def main():
    paths = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT).decode().split("\0")
    package = ROOT / "python/xi_trading"
    target = ROOT / "python/xi_trader"
    if not package.is_dir() or target.exists():
        raise SystemExit("Expected one unmigrated Python package directory")
    changed = []
    for name in paths:
        if not name:
            continue
        p = ROOT / name
        if (p.is_symlink() or not p.is_file() or p.name in SKIP_NAMES
            or p.relative_to(ROOT).parts[0] in SKIP_ROOTS
            or "test_data" in p.parts
            or name.startswith(".github/workflows/")
            or name in {"scripts/migrate-xi-trader.py", "scripts/validate-xi-cleanup.py"}):
            continue
        data = p.read_bytes()
        if b"\0" in data:
            continue
        try:
            source = data.decode("utf-8")
        except UnicodeDecodeError:
            continue
        result = transform(name, source)
        if result != source:
            if p.suffix in {".py", ".pyi"}:
                ast.parse(result, filename=name)
            if p.suffix == ".toml" or p.name == "uv.lock":
                tomllib.loads(result)
            p.write_bytes(result.encode("utf-8"))
            changed.append(name)
    package.rename(target)
    docker = ROOT / ".docker/xi_trading.dockerfile"
    if docker.exists():
        docker.rename(docker.with_name("xi_trader.dockerfile"))
    # Historical upstream provenance is append-only; record the current mapping separately.
    manifest = {
        "product": "Xi Trader",
        "python_distribution": "xi-trader",
        "python_import": "xi_trader",
        "native_module": "xi_trader._libxi",
        "rust_facade": "xi-trader",
        "rust_strategy_crate": "xi-trading",
        "changed_text_files": changed,
        "preserved": ["upstream attribution", "captured data", "Rust strategy crate", "compatibility namespaces"],
    }
    (ROOT / "validation/xi-trader-identity.json").write_text(json.dumps(manifest, indent=2) + "\n")
    py = tomllib.loads((ROOT / "python/pyproject.toml").read_text())
    lock = tomllib.loads((ROOT / "python/uv.lock").read_text())
    assert py["project"]["name"] == "xi-trader"
    assert py["tool"]["maturin"]["module-name"] == "xi_trader._libxi"
    assert any(p["name"] == "xi-trader" and p.get("source", {}).get("editable") == "." for p in lock["package"])
    assert not package.exists() and target.is_dir()
    for p in target.rglob("*.py"):
        ast.parse(p.read_text(), filename=str(p))
    for p in target.rglob("*.pyi"):
        ast.parse(p.read_text(), filename=str(p))
    print(f"PASS: {len(changed)} changed text files; Python namespace and lock identity verified")
    print("Native compilation, executable tests and remaining compatibility audit are separate gates")


if __name__ == "__main__":
    main()
