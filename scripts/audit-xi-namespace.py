#!/usr/bin/env python3
"""Audit tracked Xi Trader source and classify residual upstream identities."""
import argparse
import ast
from collections import Counter
import json
from pathlib import Path
import re
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
OLD = re.compile(r"nautilus", re.I)
HISTORY = {"scripts/migrate-xi-trader.py", "scripts/validate-xi-cleanup.py"}
FIXTURE_GENERATOR = "test_data/nautilus/catalog_1_231_0/generate.py"
OLD_MODULES = {"nautilus_trader", "xi_trading"}
IDENTITY = re.compile(
    r"\b(?:CARGO_BIN_EXE_nautilus\w*|nautilus_trader|_libnautilus|"
    r"nautilus_plugin_init|nautilus_plugin_version|__nautilus_plugin_impl|"
    r"nautilus_strategy|nautilus_actor|nautilus_execution_algorithm|"
    r"_shutdown_nautilus_runtime|block_on_nautilus(?:_with)?|"
    r"block_in_place_on_nautilus|nautilus_data_type_from_py)\b"
)
BINDING = re.compile(r"""["'](?:nautilus_trader|xi_trading)\.[\w.]+["']""")
CATALOG = re.compile(
    r"_nautilus_(?:table_path|data_type|start_ts|end_ts|status|row_count|"
    r"data_version|source|created_ts|schema_version|metadata_id|metadata_json|"
    r"format_version|cluster_key|run_manifest|promotions|feather_refusal)\b|"
    r"\bnautilus-(?:backtest-result|feather|consolidation)(?:[:/])"
)
ATTRIBUTION = re.compile(
    r"copyright|originally developed|independent derivative|based on|"
    r"upstream (?:source|snapshot|reference|documentation|project)|"
    r"https://nautechsystems\.io\b", re.I
)
URL = re.compile(r"https?://[^\s<>\"')]+")
AX_DOMAIN = 'b"nautilus-architect-ax/trade-id/v1"'


def historical(path):
    return (
        path in HISTORY
        or path == FIXTURE_GENERATOR
        or path.split("/")[0] in {"upstream", "validation", "test_data"}
        or path in {"LICENSE", "TRADEMARK.md", "docs/XI_STRATEGY_PORTABILITY_ROADMAP.md"}
    )


def python_imports(source, path):
    for node in ast.walk(ast.parse(source, filename=path)):
        if isinstance(node, ast.Import):
            for alias in node.names:
                if alias.name.split(".")[0] in OLD_MODULES:
                    yield node.lineno, alias.name
        elif isinstance(node, ast.ImportFrom) and node.level == 0:
            if node.module and node.module.split(".")[0] in OLD_MODULES:
                yield node.lineno, node.module


def scan(path, source):
    """Return inventory entries and blocking errors; history remains visible."""
    entries, errors = [], []
    archive = historical(path)
    own_audit = path in {
        "scripts/audit-xi-namespace.py",
        "scripts/test-audit-xi-namespace.py",
        "scripts/validate-xi-migration.py",
    }
    active = not archive and not own_audit
    suffix = Path(path).suffix
    if OLD.search(path):
        entries.append({"path": path, "line": 0, "kind": "historical" if archive else "path", "text": path})
    for number, line in enumerate(source.splitlines(), 1):
        if OLD.search(line):
            if archive:
                kind = "historical"
            elif own_audit:
                kind = "audit-rule"
            elif AX_DOMAIN in line and path.startswith("crates/adapters/architect_ax/"):
                kind = "compatibility"
            elif ATTRIBUTION.search(line):
                kind = "attribution"
            elif URL.search(line):
                kind = "external-reference"
            else:
                kind = "review"
            entries.append({"path": path, "line": number, "kind": kind, "text": line.strip()[:400]})
        if not active:
            continue
        if suffix == ".rs" and (
            IDENTITY.search(line) or BINDING.search(line)
            or CATALOG.search(line)
        ):
            errors.append(f"{path}:{number}: {line.strip()}")
        if suffix in {".py", ".pyi", ".sh", ".bash", ".toml", ".yml", ".yaml"}:
            if CATALOG.search(line):
                errors.append(f"{path}:{number}: stale storage identity: {line.strip()}")
    if active and suffix in {".py", ".pyi"}:
        for line, module in python_imports(source, path):
            errors.append(f"{path}:{line}: obsolete Python import {module}")
    return entries, errors


def package_errors(root):
    project = tomllib.loads((root / "python/pyproject.toml").read_text())
    lock = tomllib.loads((root / "python/uv.lock").read_text())
    errors = []
    if project["project"]["name"] != "xi-trader":
        errors.append("Python distribution must be xi-trader")
    if project["tool"]["maturin"]["module-name"] != "xi_trader._libxi":
        errors.append("Native extension must be xi_trader._libxi")
    if not any(p["name"] == "xi-trader" and p.get("source", {}).get("editable") == "." for p in lock["package"]):
        errors.append("Editable uv lock package must be xi-trader")
    if not (root / "python/xi_trader/__init__.py").is_file():
        errors.append("Missing Xi Trader Python package")
    for module in OLD_MODULES:
        if (root / "python" / module).exists():
            errors.append(f"Obsolete Python package directory: {module}")
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--strict", action="store_true", help="Also reject unclassified active references")
    args = parser.parse_args()
    paths = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT).decode().split("\0")
    entries, errors = [], []
    for name in sorted(filter(None, paths)):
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
        try:
            found, failed = scan(name, source)
        except SyntaxError as exc:
            errors.append(f"{name}:{exc.lineno}: Python syntax error: {exc.msg}")
            continue
        entries.extend(found)
        errors.extend(failed)
    errors.extend(package_errors(ROOT))
    unresolved = [item for item in entries if item["kind"] in {"review", "path", "external-reference"}]
    if args.strict:
        errors.extend(f'{item["path"]}:{item["line"]}: unresolved {item["kind"]}: {item["text"]}' for item in unresolved)
    summary = {
        "commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "strict": args.strict,
        "counts": dict(sorted(Counter(item["kind"] for item in entries).items())),
        "unresolved_count": len(unresolved),
        "blocking_count": len(errors),
        "passed": not errors,
    }
    out = ROOT / "ci-evidence"
    out.mkdir(exist_ok=True)
    (out / "namespace-inventory.txt").write_text(
        "\n".join(f'{i["path"]}:{i["line"]}: [{i["kind"]}] {i["text"]}' for i in entries) + "\n",
        encoding="utf-8",
    )
    (out / "namespace-inventory.json").write_text(json.dumps(entries, indent=2) + "\n")
    (out / "namespace-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary, sort_keys=True))
    if errors:
        raise SystemExit("Namespace audit failed:\n" + "\n".join(errors))
    print("PASS: namespace audit (strict classification required for final M0 acceptance)")


if __name__ == "__main__":
    main()
