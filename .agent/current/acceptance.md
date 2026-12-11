---
template: acceptance-report
template_version: 2.0.0
template_digest: "cf2288fa6e58729b6f3b34306207c7168c34b100111c216cda2530187e055f83"
project_owned: true
record_contract: acceptance-report
record_schema_version: 1
status: incomplete
task_id: TASK-0001
---

# Current Acceptance Report

## Task

TASK-0001 — M0 namespace migration and baseline validation.

## Gate results

| Gate ID | Gate | Status | Evidence |
|---|---|---|---|
| G-001 | Static migration | pass | validation/static-migration.log |
| G-002 | Rust compilation | fail | validation/cargo-check.log; missing ahash |
| G-003 | Rust tests | fail | validation/cargo-test.log; dependency resolution blocked |
| G-004 | Python build | fail | validation/python-build.log; uv version |
| G-005 | Python tests | fail | validation/python-test-collection.log; missing extension |
| G-006 | Deterministic simulation | not-run | build required |
| G-007 | Upstream-only cleanup | not-run | docs/XI_M0_CLEANUP.md |
| G-008 | Stable Rust formatting | pass | validation/m0-iteration2-format.log |

## Commands run

```bash
cargo metadata --no-deps --locked --offline --format-version 1 # pass
python scripts/validate-xi-migration.py /mnt/data/nautilus_trader-develop.zip # pass
cargo check --workspace --locked --offline # exit 101
cargo test --workspace --locked --offline # exit 101
cargo build --workspace --locked --offline # exit 101
# Python uv sync/build exit 2; pytest collection exit 4 (see logs)
```

## Checks not run

- Full feature and platform matrix, deterministic backtest and live workflows (native build unavailable).

## Waivers

- None.

## Residual risk

- No compile or engine test success is established.
