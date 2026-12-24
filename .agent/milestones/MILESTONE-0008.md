# MILESTONE-0008 — M7 execution analytics and TCA

Status: verifying — exit criterion passes locally; CI confirmation and squash merge pending

## Scope

Post-trade analysis of finished Xi parents: implementation shortfall split into delay, timing, spread, slippage, fees and opportunity; arrival and VWAP benchmarks; attribution to children and intents; markout; CSV rows and summaries by any key. The native engine has portfolio statistics but no execution cost analysis, so nothing inherited is replaced.

## Exit criteria

- [x] EC-001: Reproducible calculations on known fixtures and execution reports. (Local evidence below; CI run pending.)

## Non-goals

Pre-trade cost estimates; live updating metrics; storage; a Python interface; parents not managed by Xi; market microstructure features (M8).

## Evidence (2026-12-24, local, `bash scripts/validate-xi-baseline.bash`)

- Hand-calculated fixtures: a taker buy with a start time, a resting sell that ends short, latency, a parent that never started, and a fill voided later.
- 60 seeded random parents across all policies, both sides, three latencies and early cancels: the parts equal a total computed independently from native orders, children add up to parents, and repeat runs give equal reports.
- The rotation backtest (37 parents in two configurations): costs measured from the previous close equal the fills' cost against that close exactly.
- Missing quotes, open parents, unknown instruments and fees in another currency are errors.
- Mutations: 15 of 15 fail a test, one of them only after a test for open parents was added.

## Residual risk

- Simulated fills prove the arithmetic, not real trading cost.
- Not run on live or recorded market data.
- Bounded by the caller's data: quotes missing in the middle of an execution cannot be detected.

## Next

CI confirmation and squash merge. Then M8 per roadmap.
