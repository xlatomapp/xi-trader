# MILESTONE-0006 — M5 advanced execution algorithms

Status: verifying — exit criterion passes locally; CI confirmation and squash merge pending

## Scope

Pluggable child policy over the M3 parent, repricing, a decision record per child, and TWAP, VWAP, POV and adaptive scheduling with configurable urgency and limits (ADR-0003).

## Exit criteria

- [x] EC-001: Deterministic simulation comparing algorithms, participation/scheduling and cancellation contracts. (Local evidence below; CI run pending.)

## Non-goals

Smart order routing and cross-venue children (M6); volume-curve estimation; per-quote decisions; live execution.

## Evidence (2026-12-22, local, `bash scripts/validate-xi-baseline.bash`)

- Comparison: 4 schedules x 3 urgencies on one simulated market, each run twice with identical outcomes.
- Scheduling and participation: exact child times and sizes for TWAP, VWAP and 10% POV; no child ever commits more than is due (plus the adaptive allowance).
- Cancellation: every policy and urgency, with and without 300 ms latency, submits nothing after the cancel and drains with no open orders. A refused cancel is retried until the parent drains.
- Stress: 200 runs on 25 seeded random markets with 400 ms latency, both sides, some limited, checking replay equality, ledger = native fills = position, one child at a time and limit prices. These runs reached partial fills, reprices and incomplete parents.
- Totals: 26 unit, 10 policy end-to-end, 6 parent end-to-end (M3, unmodified), 1 facade and 11 standalone ledger tests passed; clippy has no code warnings.
- Mutations: 7 of 8 failed a test. The survivor removed the host capacity check, which the ledger's own check duplicates.

## Fixed from M3

A venue-refused cancel left the ledger child pending cancel forever, so the parent never drained. `Parent::reject_cancel` returns it to working and the timer asks again.

## Residual risk

- Slippage figures from the comparison describe one random path; they do not rank the policies.
- The simulated venue has no queue model here, so resting fills are not realistic fill-rate evidence.
- Restart recovery of these policies is covered by replay and unit tests, not a live restart.
- Policies do not check quote age: a parent submitted between sessions can trade on the previous session's last quote (found 2026-12-23, fix planned in MILESTONE-0018).
- Python strategies cannot yet submit Xi parents.

## Next

CI confirmation, squash merge, then MILESTONE-0018 (reference strategy and look-ahead controls); M6 is deferred.
