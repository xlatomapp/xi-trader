# MILESTONE-0004 — M3 institutional parent-child execution

Status: completed — CI run 50583021790 passed; squash-merged at d777e191

## Priority

M2 is complete (squash-merged at 61d3fdda). M3 delivers Xi-owned institutional parents executed through inherited native child orders.

## Scope

Authoritative parent state, quantity conservation, cancel/replace, fill corrections and busts, idempotency and recovery, integrated with inherited child execution (ADR-0002).

## Exit criteria

- [x] EC-001: Parent-child workflow through simulated gateway; invariant tests and replay; no double counting of inherited child state. (Local evidence below; confirmed by CI run 50583021790.)

## Non-goals

Speculative rewrite of inherited functionality; unrelated infrastructure; live execution; parent amendment through native modify; cross-venue children; pluggable child policy.

## Evidence (2026-12-20, local, `bash scripts/validate-xi-baseline.bash`)

- Vendor verification passed; clippy on the Xi workspace with no code warnings.
- Simulated gateway: `ParentExecution` with a simulated `ChildGateway` (unit tests) and `XiParentAlgorithm` driving native children through the native backtest venue (6 end-to-end tests): market completion in slices with the target preserved, limit cancel draining a resting child, invalid slice denial, rejected child cancelling the parent without retry, two concurrent parents accounted independently, and replay with a fill bust.
- Invariants: 10 dependency-free ledger tests (standalone `rustc 1.100.1`), including 300 seeded randomized sequences checking conservation, idempotent duplicates, no mutation on failure and state consistency. Mutations (removing the capacity check; double counting a duplicate fill) fail the test.
- Replay: `replay_parent` rebuilds each parent from the native cache through the live event function and equals the live report in every end-to-end scenario; a bust is applied once; a child without an intent tag is refused.
- No double counting: parent fill equals the sum of native child fills, the native `exec_spawn_total_filled_qty`, and the netting position (0.100; 0.150 for two parents).
- Mutations in the algorithm (no cancel on rejection; replay ignoring the envelope cancel; reducing the primary; dropping the intent tag) each fail at least one end-to-end test.
- Workspace totals: 17 xi-engine unit, 6 end-to-end, 1 facade test passed.

## CI confirmation

Run 50583021790 (commit 0899320c, 2026-12-20): `ledger` job passed (standalone ledger tests); `engine` job passed `scripts/validate-xi-baseline.bash` (vendor verification, clippy, Xi workspace tests including 6 native backtest parent tests). Evidence artifact: `xi-m3-parent-execution-evidence`.

## Residual risk

- Restart recovery is exercised through replay of cached history, not a live restart against a persisted cache.
- Python strategies cannot yet submit Xi parents.
- Repricing and a decision snapshot per child are not implemented.

## Next

Squash merge into main. M4 is deferred by user decision (2026-12-20); M5 advanced execution algorithms is next.
