# Xi Trader

**Unvalidated M0 migration baseline — not ready for live trading.**

Xi Trader is an independently maintained LGPL-3.0 derivative of NautilusTrader, intended to become a full-stack quantitative trading and institutional execution platform. It is not affiliated with or endorsed by Nautech Systems. The supplied upstream source snapshot is preserved by provenance in `upstream/PROVENANCE.json`; this repository is not a GitHub fork.

## Baseline

- Source: uploaded `nautilus_trader-develop.zip`, archive commit comment `163e3df71ddc28b79b516b57b68e852bf09eb025` (develop-labelled, not verified against master).
- Inherited Rust workspace version: 0.70.0; Python version: 2.0.0rc11. These versions identify the inherited baseline, not a Xi release.
- Python distribution: `xi-trader`; import: `xi_trader`; extension: `xi_trader._libxi`.
- Rust crates: `xi-*` (the facade is `xi-trader`, the algorithm crate is `xi-trading`). CLI: `xi`.
- License: LGPL-3.0-only. Original copyright and license notices remain. The upstream source is attributed in `upstream/PROVENANCE.json`. Historical upstream governance and publishing documents are available in the original snapshot, not the active Xi repository.

## Development and validation

Install Rust 1.100.1, Python 3.13–3.15, uv >=0.13,<0.14, the project's pinned maturin 1.16.0 and platform build dependencies. A populated Cargo registry or network access is required. The inherited dependency versions and checksums are not changed by the migration.

```bash
# From this repository root; never run with live trading credentials.
python3 scripts/validate-xi-migration.py
bash scripts/validate-xi-baseline.bash
```

The second command includes workspace type checking, Rust unit/integration tests and doctests, native extension build/import and Python tests. It exits nonzero on the first failure. See [M0 migration report](docs/XI_BASELINE_MIGRATION.md) for observed results and limitations. The original test suites remain in the repository. No live venue calls or release publication are part of M0. Inherited deployment, benchmark and documentation tools require review before use. Xi publishing is not configured.

Development uses feature branches and squash merges. Full CI runs after pushes to `main` (or manual dispatch), not on development commits or pull requests. Merge only at milestone boundaries, never at development iteration boundaries. Failed CI blocks verified milestone acceptance and release. Manual dispatch is available for milestone-level validation.

## Roadmap

The GetDone state under `.agent/` governs ongoing work. Complete the M0 build and executable validation gates before changing trading behavior. Preserve the existing Xi Execution M3 Iteration 12 archive as a reference for parent-order lifecycle, quantity conservation, allocation, corrections, idempotency and recovery; migrate its business contracts only after this baseline is accepted.

Future strategy portability and migration tooling is tracked in [the strategy portability roadmap](docs/XI_STRATEGY_PORTABILITY_ROADMAP.md). This work follows M0 acceptance.

## Attribution

Based on [NautilusTrader](https://github.com/nautechsystems/nautilus_trader), originally developed by Nautech Systems Pty Ltd. Copyright (C) 2015–2026 Nautech Systems Pty Ltd. See [LICENSE](LICENSE), [TRADEMARK.md](TRADEMARK.md) (upstream policy), and [upstream/PROVENANCE.json](upstream/PROVENANCE.json). Modified for Xi Trader on 2026-12-11. Links to upstream documentation identify upstream reference material, not a Xi service or publication.
