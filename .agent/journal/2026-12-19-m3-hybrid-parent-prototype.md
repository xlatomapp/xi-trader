---
template: journal-entry
template_version: 2.1.0
template_digest: "20e8b70b95080dbe3110fe7ad70c6bd0480c2a911af959019213e78b3a1b7814"
project_owned: true
record_contract: journal-entry
record_schema_version: 1
status: draft
date: "2026-12-19"
task_id: null
---

# Journal Entry: 2026-12-19 — Hybrid parent order prototype on a native execution algorithm

## Context

Branch m3/parent-execution at 4e55edb4. Review found that the vendored engine's parent model
(primary order reduced by each spawn, primary sent as the final slice, modify always denied,
children bound to the primary's instrument, algorithm state in memory only) fits single-venue
scheduled slicing but not liquidity seeking. Prototype evaluates the alternative: Xi owns the
parent, native orders are the children.

## Work completed

- `XiParentAlgorithm`: native Rust execution algorithm hosting the Xi `Parent` ledger.
  Primary order is an envelope only: never submitted, never reduced (`reduce_primary = false`),
  closed locally with `OrderCanceled` when the ledger is terminal.
- Children spawned as native market or limit orders, one working child at a time, fixed slice
  (`xi_slice_qty`, exact decimal) and interval (`xi_interval_secs`). Reservation precedes dispatch.
- Strategy cancel of the envelope stops new children and cancels working children; the parent
  drains to Cancelled after terminal child reports.
- Three end-to-end backtest tests on the native simulated venue.

## Decisions made

- Prototype only; not an accepted M3 design. Parent outcome is read from Xi reports, because the
  envelope always ends `CANCELED` in native order status.

## Files or components changed

- xi/crates/xi-engine/src/parent_algorithm.rs (new)
- xi/crates/xi-engine/tests/parent_algorithm.rs (new)
- xi/crates/xi-engine/src/lib.rs, src/native_parent.rs (`decimal_atoms` crate-visible)
- xi/Cargo.toml, xi/crates/xi-engine/Cargo.toml, xi/Cargo.lock (anyhow, log, rust_decimal, ustr;
  dev: indexmap, nautilus-execution; all already in the locked graph)

## Validation performed

- `cargo test --manifest-path xi/Cargo.toml --workspace --locked --offline`: 15 existing unit tests
  and 3 new end-to-end tests passed, plus the existing xi-trader facade test.
- Mutation check: switching market children to `reduce_primary = true` fails the
  target-preserved test (envelope quantity 0.000 instead of 0.100).
- `cargo clippy -p xi-engine --all-targets`: one existing warning in native_parent.rs
  (items after test module); none in new code.

## Problems encountered

- `SimulatedVenueConfig` requires an explicit fee model; tests use a zero maker/taker model.

## Remaining work

- Parent recovery after restart (rebuild ledger from cached children plus persisted parent record).
- Parent amendment (native modify is denied for algorithm envelopes; needs an Xi command path).
- Children on other instruments or venues (native spawn and position-ID propagation assume the
  primary's instrument; needs a spike).
- `OrderFillVoided` and `OrderUpdated` reconciliation into the ledger.
- Pluggable child policy for scheduled versus liquidity-seeking logic.
- M3 CI workflow still compiles only parent.rs; it does not run these tests.
