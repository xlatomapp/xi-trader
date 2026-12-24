# Reference strategy (M5.1)

`xi-strategies` holds an internal TQQQ/SQQQ rotation that exercises parents, policies and
look-ahead controls end to end. It is a platform test. **Its results are not evidence that
the strategy makes money.**

## What it does

1. Five minutes before each open it labels QQQ days up, flat or down: a day counts as a
   move when its log return exceeds a multiple of the volatility of the days before it.
2. It counts how each state was followed by the next, up to the previous close, and
   forecasts the coming session from the last state.
3. It holds TQQQ when "up" beats "down" by `min_edge`, SQQQ in the opposite case, and cash
   otherwise. A position already in the target is left as it is, without resizing.
4. It sells the ETF it is leaving completely before buying the other. Each leg is an Xi
   parent (by default an aggressive 10-minute TWAP) that starts at the open.
5. Anything unfinished five minutes before the close is cancelled. The next decision
   starts from the positions actually held.

A session is skipped, keeping positions, when any instrument's previous daily bar is
missing or contradictory, when there is too little history, or when a parent is still open.

## Look-ahead rules

| Rule | Enforced by |
|---|---|
| A daily bar is unusable before its session closes | `daily_bar` refuses the record; the strategy also refuses bars arriving during a session |
| A decision uses closes up to the previous session, and needs all three bars | `History::closes_through`, `RotationConfig::decide` |
| Volatility and probabilities use only those closes | `Model::forecast` is a pure function of them |
| No trade before the open, or on a quote from before it | `xi_start_at_ns` in the parent algorithm |
| Rewriting or removing later data changes no earlier decision or fill | Test `the_future_never_changes_the_past` |
| Parameters are chosen on an earlier period than the one reported | **You.** Code cannot check this |

The engine trusts timestamps. Always build bars with `daily_bar`, which needs the session
named explicitly: a native `Bar` stamped at midnight before its session looks like a valid
bar for the day before, and nothing downstream can tell.

## Running it

Build a `Calendar` of session opens and closes and one `DailyRecord` per instrument and
session, then:

```rust
let bars = records.iter().map(|r| daily_bar(r, &calendar, 2)).collect::<anyhow::Result<Vec<_>>>()?;
let quotes = /* simulate_quotes(r, &calendar, QuoteModel::default()) for both ETFs */;
let outcome = backtest::run(&BacktestInputs { config, bars, quotes, starting_cash, latency_ms: 0 })?;
```

`outcome` has every decision with its forecast, every parent report, and all orders.

## Data assumptions

- **Daily prices** should be adjusted for splits; both ETFs have split several times.
  Share counts and cent rounding then refer to adjusted prices, not the shares traded then.
- **Early closes** must be in the calendar. Using the normal close for a half day would
  simulate quotes after the market shut.
- **Intraday quotes** are drawn in straight lines through open, nearer extreme, other
  extreme and close, with a fixed spread and size. The path is invented: fills are prices
  within the day's range, not evidence of trading cost.
- **Daily bars never execute orders** (`bar_execution(false)`). The engine would otherwise
  fill at the close that produced the signal.

## Limitations

- There is no file loader: records are built in code until a real dataset is chosen.
- Purchases sized before the open use the previous close and 80% of free cash. A larger
  opening gap up than the remainder covers ends the purchase short.
- Zero commission, no settlement delay, no dividends or taxes.
- Set `xi_horizon_secs` well below the session length, or parents are cut off each day.
- After a restart, history must be supplied again; the strategy does not request it.
