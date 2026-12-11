# Xi Trading Python package

This independent LGPL derivative uses the native `_libxi` PyO3 extension.

```bash
cd python
uv sync --frozen --group dev --group test --extra visualization --no-install-project
uv run --no-sync maturin develop --locked
uv run --no-sync python -c 'import xi_trading; print(xi_trading.__file__)'
uv run --no-sync pytest tests/
```

Use Python 3.13–3.15, Rust 1.100.1 and uv >=0.13,<0.14. See the root README and validation report. No published Xi wheel is claimed.
