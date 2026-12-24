# MILESTONE-0009 — M8 Market microstructure analytics

Status: verifying — exit criterion passes locally; CI confirmation and squash merge pending, after M7

## Scope

One module, `xi_engine::microstructure`, shared by execution policies, strategies and research: spread, depth, imbalance, trade flow, order flow, trade impact and time buckets. Order books come from the native engine. Consumers: the `pressure` policy, the `xi_strategies::pressure` example strategy and a research example.

## Exit criteria

- [x] EC-001: Causal features, deterministic replay, known-value tests, execution/research example. (Local evidence below; CI run pending.)

## Non-goals

Alpha research, signal calibration, a recorded-data loader, volume profiles, a Python interface, latency claims.

## Evidence (2026-12-24, local, `bash scripts/validate-xi-baseline.bash`)

- Known values: a hand-calculated sequence covering every quote and trade feature and one bucket, and a hand-calculated book.
- Independent recalculation: 40 seeded random markets, compared exactly at every step with a brute-force version that shares no code. Asking more often never changes an answer.
- Causality: impact and buckets stay hidden until known, past snapshots are refused, time is arrival time, and removing later data changes no earlier sample.
- Live and replay: every signal seen by the running strategy equals the one computed from only the data that had arrived by then.
- Execution: `pressure` passes the same random-market, cancel, latency and start-time tests as the other policies, reads a real order book subscription, and records what it saw. Decision tags written before M8 still read back.
- Mutations: 23 of 23 fail a test. Two gaps were found and closed first: ignored late trades, and arrival against event time.

## Residual risk

- Synthetic data only. No signal has been shown to predict anything, and the default thresholds are not calibrated.
- Trades without an aggressor are signed by a guess against the mid.
- On a live feed a parent's own orders and fills are part of its signals.
- Signals are not recovered after a restart; `pressure` is `twap` for one window.
- Speed has not been measured.

## Next

CI confirmation and squash merge after M7.
