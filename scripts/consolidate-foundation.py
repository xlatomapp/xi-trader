#!/usr/bin/env python3
"""One-time clean-tree promotion. Run only on the dedicated M0 branch."""
from pathlib import Path
import hashlib
import json
import shutil
import subprocess
import tomllib

root=Path(__file__).resolve().parents[1]
def git(*args):
    return subprocess.check_output(["git",*args],cwd=root)
def vendor_tree():
    return git("ls-tree","HEAD","vendor/nautilus").decode().split()[2]

before=vendor_tree()
assert (root/"xi/Cargo.lock").is_file()
assert (root/"xi/crates/xi-trader/src/lib.rs").is_file()
assert (root/"vendor/nautilus/LICENSE").is_file()
# Explicit top-level allowlist. All removed material remains in historical Git commits.
keep={".agent","vendor","xi","LICENSE","AGENTS.md"}
tracked={p.split("/")[0] for p in git("ls-files","-z").decode().split("\0") if p}
for name in sorted(tracked-keep):
    p=root/name
    if p.is_symlink() or p.is_file(): p.unlink()
    elif p.is_dir(): shutil.rmtree(p)
for name in ("Cargo.toml","Cargo.lock","crates","python"):
    shutil.move(root/"xi"/name,root/name)
shutil.rmtree(root/"xi")
p=root/"Cargo.toml"
p.write_text(p.read_text().replace("../vendor/nautilus/","vendor/nautilus/"))
(root/"rust-toolchain.toml").write_text('[toolchain]\nchannel = "1.100.1"\n')
(root/".gitignore").write_text("target/\n.venv/\n__pycache__/\n*.pyc\n*.egg-info/\nbuild/\ndist/\nci-evidence/\n*.whl\n.env\n*.key\nvendor-candidates/\n")
(root/".gitattributes").write_text("* text=auto eol=lf\nvendor/** -text -filter -ident\n")
(root/"README.md").write_text("""# Xi Trader

Independent trading and execution platform built on a locally vendored NautilusTrader foundation. Not affiliated with or endorsed by Nautech Systems Pty Ltd.

M0 is a development baseline, not a live-trading release. The original reference source is retained unchanged in vendor/nautilus; Xi-owned Rust crates and Python facades are separate. See upstream/PIN.json and docs/ARCHITECTURE.md.

## Development

Rust 1.100.1; Python 3.13–3.15. Third-party dependencies and build tools require a cache or registry access. The reference engine itself is built locally.

    cargo test --workspace --locked
    bash scripts/build-local-wheels.bash /absolute/path/to/wheelhouse

Install the two locally built wheels into a clean environment with pip --no-index --find-links /absolute/path/to/wheelhouse xi-trader==0.1.0. Do not publish the locally built reference wheel as an official upstream release.

Full CI runs on main or explicit milestone acceptance. Ordinary development commits do not trigger full CI. Preserve milestone-only squash merges.

## License

LGPL-3.0-only baseline; original copyright and licensing notices in vendor/nautilus are preserved. Public binary distribution and complete relinking/rebuild compliance are deferred to packaging/release acceptance.
""")
print(json.dumps({"old_vendor_git_tree":before,"removed_top_level":sorted(tracked-keep),"promoted":["Cargo.toml","Cargo.lock","crates","python"]}))
