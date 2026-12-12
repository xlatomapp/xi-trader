# Getting started

Install Rust 1.100.1, Python 3.13 (the currently verified Python version), a compiler, clang, cmake, pkg-config, OpenSSL development headers, protobuf compiler and patchelf on Linux. Other platforms are not yet validated.

From the repository root, create a build environment and install the build tools:

```bash
python3.13 -m venv .venv-build
source .venv-build/bin/activate
python -m pip install maturin==1.16.0 setuptools==84.2.1 wheel==0.48.0
bash scripts/build-local-wheels.bash "$PWD/dist/wheels"
python scripts/install-local.py dist/wheels .venv-xi
.venv-xi/bin/python examples/python/native_identity.py
cargo test --manifest-path xi/Cargo.toml --workspace --locked
```

Build tools and third-party Cargo dependencies may require registry access; the reference engine source is local. Installation itself uses only the two local wheels. Use an empty wheelhouse and a new environment. A failed installation can leave a partial environment; remove it or select a fresh destination before retrying.

This is an internal developer workflow, not a public distribution or live trading installation. The native engine retains its original package name and identity. No live credentials are needed.

See [architecture](ARCHITECTURE.md) and [progressive replacement](XI_PROGRESSIVE_REPLACEMENT.md).
