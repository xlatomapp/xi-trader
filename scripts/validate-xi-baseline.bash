#!/usr/bin/env bash
# Run only on a clean development environment without live venue credentials.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 scripts/test-audit-xi-namespace.py
python3 scripts/audit-xi-namespace.py
python3 scripts/validate-xi-migration.py "$@"
cargo fmt --all --check
features=$(bash scripts/cargo-features.bash)
bash scripts/strip-adapter-env.bash cargo check --locked --workspace --all-targets --features "$features"
bash scripts/strip-adapter-env.bash cargo nextest run --locked --workspace --lib --tests --features "$features" --profile ci --no-fail-fast
bash scripts/strip-adapter-env.bash cargo test --locked --workspace --doc --features "$features"
cd python
uv sync --frozen --group dev --group test --extra visualization --no-install-project
uv run --no-sync maturin develop --locked
uv run --no-sync python -c 'import xi_trader; import xi_trader._libxi; print(xi_trader.__file__)'
bash ../scripts/strip-adapter-env.bash uv run --no-sync pytest tests/
