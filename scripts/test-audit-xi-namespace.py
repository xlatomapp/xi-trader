#!/usr/bin/env python3
"""Focused regression tests for the namespace audit; no native dependencies."""
import importlib.util
from pathlib import Path
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location(
    "namespace_audit", Path(__file__).with_name("audit-xi-namespace.py")
)
audit = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(audit)


class NamespaceAuditTests(unittest.TestCase):
    def test_old_import_alias(self):
        _, errors = audit.scan("python/tests/test_x.py", "import os, nautilus_trader as old\n")
        self.assertEqual(len(errors), 1)

    def test_old_intermediate_package(self):
        _, errors = audit.scan("python/tests/test_x.py", "from xi_trading.model import Order\n")
        self.assertEqual(len(errors), 1)

    def test_relative_import_not_old_package(self):
        _, errors = audit.scan("python/xi_trader/test_x.py", "from .xi_trading import x\n")
        self.assertEqual(errors, [])

    def test_rust_strategy_crate_allowed(self):
        _, errors = audit.scan("crates/trading/src/lib.rs", "use xi_trading::strategy::Strategy;")
        self.assertEqual(errors, [])

    def test_obsolete_python_binding(self):
        _, errors = audit.scan("crates/model/src/python.rs", '#[pyclass(module = "xi_trading.model")]')
        self.assertEqual(len(errors), 1)

    def test_catalog_identity_rejected(self):
        _, errors = audit.scan("crates/persistence/src/lib.rs", 'const KEY: &str = "_nautilus_table_path";')
        self.assertEqual(len(errors), 1)

    def test_fixture_generator_retained(self):
        entries, errors = audit.scan(audit.FIXTURE_GENERATOR, "from nautilus_trader import __version__")
        self.assertEqual(errors, [])
        self.assertTrue(all(e["kind"] == "historical" for e in entries))

    def test_ax_domain_retained(self):
        entries, errors = audit.scan(
            "crates/adapters/architect_ax/src/trade.rs", audit.AX_DOMAIN
        )
        self.assertEqual(errors, [])
        self.assertEqual(entries[0]["kind"], "compatibility")

    def test_unresolved_brand_classified(self):
        entries, _ = audit.scan("docs/example.md", "Nautilus host settings")
        self.assertEqual(entries[0]["kind"], "review")

    def test_package_contract(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            python = root / "python"
            (python / "xi_trader").mkdir(parents=True)
            (python / "xi_trader/__init__.py").touch()
            (python / "pyproject.toml").write_text(
                '[project]\nname="xi-trader"\n[tool.maturin]\nmodule-name="xi_trader._libxi"\n'
            )
            (python / "uv.lock").write_text(
                '[[package]]\nname="xi-trader"\nsource={editable="."}\n'
            )
            self.assertEqual(audit.package_errors(root), [])
            (python / "xi_trading").mkdir()
            self.assertEqual(len(audit.package_errors(root)), 1)


if __name__ == "__main__":
    unittest.main()
