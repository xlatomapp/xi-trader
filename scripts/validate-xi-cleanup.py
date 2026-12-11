#!/usr/bin/env python3
"""Verify M0 cleanup without confusing project history with runtime migrations."""
import argparse
import json
import os
from pathlib import Path
import stat
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PROTECTED = ('crates/', 'python/', 'test_data/', 'examples/')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('previous_archive', type=Path, help='M0 Iteration 1 ZIP')
    args = parser.parse_args()
    removed = json.loads((ROOT / 'validation/m0-cleanup-removed.json').read_text())
    for name in removed:
        assert not (ROOT / name).exists() and not (ROOT / name).is_symlink(), name
    assert not (ROOT / '.github/workflows').exists(), 'inherited active workflow directory'
    count = 0
    with zipfile.ZipFile(args.previous_archive) as archive:
        for entry in archive.infolist():
            relative = entry.filename.removeprefix('xi-trading/')
            if entry.is_dir() or not relative.startswith(PROTECTED):
                continue
            path = ROOT / relative
            if stat.S_ISLNK(entry.external_attr >> 16):
                assert path.is_symlink() and os.readlink(path).encode() == archive.read(entry), relative
            else:
                assert path.is_file() and not path.is_symlink(), relative
                assert path.read_bytes() == archive.read(entry), relative
            count += 1
        assert count > 0, 'unexpected previous archive layout'
        for relative in ('LICENSE', 'Cargo.lock', 'Cargo.toml', 'upstream/PROVENANCE.json'):
            assert (ROOT / relative).read_bytes() == archive.read('xi-trading/' + relative), relative
    makefile = (ROOT / 'Makefile').read_text()
    for relative in removed:
        if relative.startswith('scripts/'):
            assert relative not in makefile, f'dangling Makefile script reference: {relative}'
    print(f'PASS {len(removed)} obsolete paths removed; {count} protected source/test/fixture/example files or symlinks unchanged; root license, provenance and Cargo manifests/lock unchanged')


if __name__ == '__main__':
    main()
