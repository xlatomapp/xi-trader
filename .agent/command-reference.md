---
template: command-reference
template_version: 2.0.0
template_digest: "e4d8cbb2ae8f31215b2bee559925c4cf61753151e2dab8712969a460b7a78ef1"
project_owned: true
record_contract: command-reference
record_schema_version: 1
status: current
---

# Project Commands

## Environment prerequisites

- Rust 1.100.1, Python 3.13–3.15, uv >=0.13,<0.14, pinned maturin 1.16.0, platform build tools and registry/cache.

## Install

```bash
cd python
uv sync --frozen --group dev --group test --extra visualization --no-install-project
```

## Development build

```bash
cd python
uv run --no-sync maturin develop --locked
```

## Format

```bash
cargo fmt --all --check
```

## Lint

```bash
cargo clippy --locked --workspace --all-targets
```

## Static analysis and type checking

```bash
python3 scripts/validate-xi-migration.py
cargo check --workspace --locked
```

## Unit tests

```bash
bash scripts/strip-adapter-env.bash cargo test --locked --workspace
```

## Integration and end-to-end tests

```bash
cd python
bash ../scripts/strip-adapter-env.bash uv run --no-sync pytest tests/
```

## Canonical full health gate

```bash
bash scripts/validate-xi-baseline.bash
```

## Package and release

```bash
cd python
uv run --no-sync maturin build --release --locked
```

## Security and performance checks

```bash
# Not configured
```

## Unavailable checks

- Native and Python compilation and executable tests blocked in this environment. No release or live trading is authorized.
