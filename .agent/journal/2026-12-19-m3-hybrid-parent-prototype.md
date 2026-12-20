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

## Addendum 2026-12-20: child intent

Decision (with the user): each child has exactly one intent, describing why the execution
algorithm created it. Liquidity side is a fill fact (`liquidity_side`); open/close is the
parent's position effect; unwinding is a strategy/risk decision expressed as a new parent or a
parent cancel, not a child intent. `Probe` is deferred until dark or multi-venue routing exists.

- `parent::ChildIntent` (`#[non_exhaustive]`): `Make`, `Take`, `Reprice { replaces }`, `FinishUp`.
  `Parent::reserve` now requires an intent; a reprice must name an existing child of the same
  parent, and the replaced child keeps its reservation until terminal.
- `ChildRequest` carries the intent into the ledger.
- `XiParentAlgorithm` assigns `Take` (market slice), `Make` (limit slice) or `FinishUp` (final
  residual smaller than a slice), records it in the ledger, exposes it in `ParentReport::intents`,
  and mirrors it on the native child as tag `xi:intent=<code>` (plus `xi:replaces=<id>`),
  appended to envelope tags.
- Not yet recorded: decision snapshot (policy/version, decision time, reference price, remaining
  quantity, schedule deviation). `Reprice` is defined but not produced by the prototype policy.

Validation (2026-12-20):
- `cargo test --manifest-path xi/Cargo.toml --workspace --locked --offline`: 16 unit, 3 end-to-end,
  1 facade test passed.
- Mutation (disable `FinishUp` assignment): market end-to-end test failed as expected; restored.
- `rustc 1.100.1 --edition=2024 --test xi/crates/xi-engine/src/parent.rs`: 9 passed (the CI command).
- `cargo clippy -p xi-engine --all-targets`: only the pre-existing items-after-test-module warning.

## Addendum 2026-12-20: M3 completion work

The prototype was promoted to the M3 implementation (ADR-0002):
- Parent outcomes published as `ParentReport` on `xi.parent.<strategy_id>` (replaces the in-process `Rc` side channel); reports carry `parent_id`, `strategy_id` and `closed`.
- One `apply_child_event` function applies native child events for live handling and for `replay_parent`; live reservation also goes through the child's `OrderInitialized` event.
- `OrderFillVoided` applied as a ledger correction (`Parent::fill_effective` added).
- A denied or rejected child cancels the parent (no retry storm); expired children do not.
- Completion seals the ledger (`cancel()`), so a closed parent never trades again.
- `on_start` replays and resumes open envelopes owned by the algorithm; unexplained history is logged and left untouched.
- Tests: randomized ledger invariants (300 seeds), rejection, concurrent parents, replay equivalence, bust replay, native fill cross-checks. Mutation checks recorded in MILESTONE-0004.
- Added `scripts/validate-xi-baseline.bash` (the authoritative command named in AGENTS.md), an engine job in the M3 CI workflow, `docs/PARENT_EXECUTION.md`, MILESTONE-0004 and ADR-0002. Moved the `native_parent` test module to the end of the file (clippy).
- Refreshed stale `.agent/current` task and next-step records; closed M0 environment blockers.

Not done: live restart against a persisted cache, Python submission of parents, repricing policy, decision snapshot, CI run (needs push).
