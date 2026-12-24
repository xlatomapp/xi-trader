# MILESTONE-0018 — M5.1 reference strategy and look-ahead controls

Status: proposed — next after M5 (user decision 2026-12-23); M6 deferred

## Priority

Run one realistic strategy through Xi parents and the M5 policies before adding more execution features. The strategy tests the platform; it is not evidence of profitability.

## Scope

- A Rust strategy: label QQQ days up, flat or down from return and volatility, estimate state transition probabilities, and hold TQQQ, SQQQ or cash.
- Rotation through Xi parents: the sale of one ETF completes before the purchase of the other starts, including after partial fills.
- Look-ahead controls below, enforced in code where the engine does not.
- A small synthetic dataset for tests. Real split-adjusted daily history is supplied by the user.

## Look-ahead rules

1. A bar is available only at its close: loading rejects bars whose `ts_init` is before the end of the interval.
2. The decision for session T+1 runs shortly before its open (user decision 2026-12-23). Its data cutoff is the close of T: it requires the day-T bar of every symbol, makes no trade if one is missing, and uses no pre-market data.
3. Transition probabilities and state thresholds are estimated from data up to T only.
4. No child may trade before session T+1 opens, or on a quote from before that open, including pre-market quotes.
5. Changing or removing all data after T must not change any decision up to T.
6. Parameters are chosen on an earlier period than the one reported.

## Exit criteria

- [ ] EC-001: Rotation backtest through Xi parents with identical repeat runs, never long both ETFs, and ledger, native fills and positions in agreement.
- [ ] EC-002: Automated tests for rules 1 to 5; removing each control fails a test.
- [ ] EC-003: `XiParentAlgorithm` waits for the session open and a quote from after it, even when the parent was submitted earlier.
- [ ] EC-004: Documented data assumptions, including how intraday quotes are simulated from daily bars, and limitations.

## Non-goals

Profitability claims; live trading; Python submission of Xi parents; M9 research tooling.

## Engine behaviour observed (2026-12-23, temporary test against the pinned engine, not kept)

Bars closed at 101 (t=60 s), then 112 (t=120 s, open 110).

| Case | Result |
| --- | --- |
| Market order from `on_bar`, no latency | Filled at 101, the same close that produced the signal |
| Same, 1 s latency, bars only | Filled at 112, the next bar's close, not its open |
| Bar stamped at its open | Accepted silently; close seen and traded 60 s early |
| QQQ signal, TQQQ bar at the same timestamp but later in the input | Filled at the previous TQQQ price (50, not 52) |
| Xi parent (`slice`) sent after the close, next quote 55 | First child filled at the old quote, 50 |
| Same, 1 s latency | Still filled at the old quote, 50 |

The engine replays data in `ts_init` order and does not show later data early. It does not check timestamps, signal-to-fill delay or quote age.

## Next

M7 execution analytics. M6 when a second venue is needed.
