#!/usr/bin/env python3
import hashlib
import importlib.util
from pathlib import Path
import stat
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location("stage_upstream", Path(__file__).with_name("stage-upstream.py"))
stage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stage)

class StageTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.archive = self.root / "source.zip"
        self.pin = "a" * 40

    def make_zip(self, extra=()):
        with zipfile.ZipFile(self.archive, "w") as z:
            for name in ("Cargo.toml","Cargo.lock","LICENSE","python/pyproject.toml"):
                z.writestr("source/"+name, "test")
            for name, mode, body in extra:
                item = zipfile.ZipInfo("source/"+name)
                item.create_system = 3
                item.external_attr = mode << 16
                z.writestr(item, body)

    def test_preserve_modes_and_links(self):
        self.make_zip([("script",stat.S_IFREG|0o755,"echo test"),("link",stat.S_IFLNK|0o777,"script")])
        h = stage.inspect(self.archive)["tree_sha256"]
        d = self.root/"candidate"
        result = stage.stage(self.archive,d,self.pin,h)
        self.assertEqual(result["files"],6)
        self.assertTrue((d/"script").stat().st_mode & 0o111)
        self.assertTrue((d/"link").is_symlink())
        self.assertFalse(result["active_vendor_changed"])

    def test_reject_wrong_hash(self):
        self.make_zip()
        d = self.root/"candidate"
        with self.assertRaises(ValueError):
            stage.stage(self.archive,d,self.pin,"0"*64)
        self.assertFalse(d.exists())

    def test_reject_existing_destination(self):
        self.make_zip()
        d = self.root/"candidate"
        d.mkdir()
        with self.assertRaises(ValueError):
            stage.stage(self.archive,d,self.pin,stage.inspect(self.archive)["tree_sha256"])

    def test_reject_active_vendor(self):
        self.make_zip()
        with self.assertRaises(ValueError):
            stage.stage(self.archive,stage.ROOT/"vendor/nautilus",self.pin,stage.inspect(self.archive)["tree_sha256"])

    def test_reject_traversal(self):
        self.make_zip([("../escape",stat.S_IFREG|0o644,"x")])
        with self.assertRaises(ValueError):
            stage.inspect(self.archive)

    def test_reject_symlink_escape(self):
        self.make_zip([("link",stat.S_IFLNK|0o777,"../../escape")])
        with self.assertRaises(ValueError):
            stage.stage(self.archive,self.root/"candidate",self.pin,stage.inspect(self.archive)["tree_sha256"])
        self.assertFalse((self.root/"candidate").exists())

    def test_reject_collision(self):
        self.make_zip([("x",stat.S_IFREG|0o644,"x"),("x/y",stat.S_IFREG|0o644,"y")])
        with self.assertRaises(ValueError):
            stage.inspect(self.archive)

    def test_missing_license(self):
        with zipfile.ZipFile(self.archive,"w") as z:
            z.writestr("source/Cargo.toml","x")
        with self.assertRaises(ValueError):
            stage.inspect(self.archive)

if __name__ == "__main__":
    unittest.main()
