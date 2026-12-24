# Execution analytics (M7)

`xi_engine::tca` explains what a finished parent cost and why. It works from native orders
and market data after the event, so a backtest, a replay and a live session are analysed
in the same way.

## Cost parts

Costs are in quote currency and **positive when they hurt**. For a buy, per unit:

| Part | From | To |
|---|---|---|
| `delay` | Decision price | Arrival price: the mid when the parent could start |
| `timing` | Arrival price | Mid when the child was decided |
| `spread` | That mid | The side the fill belongs to: ask for a taker, bid for a maker |
| `slippage` | That side | Fill price (latency, size, price moves in flight) |
| `fees` | | Commission |
| `opportunity` | Decision price | Mid at the end, on the quantity never filled |

They add up exactly to the implementation shortfall: fill value minus filled quantity at
the decision price, plus fees, plus opportunity.

- **Decision price** is the latest quote's mid when the parent was submitted. Supply your
  own in `Options::decision_prices` if the strategy decided on another price. Overnight,
  the latest quote is an old one and `delay` contains the gap to the open;
  `decision_source` says which was used.
- **Arrival price** with `xi_start_at_ns` is the first quote from that time or later.

Each report also has the average price, the market's volume-weighted average (VWAP) and
volume from start to end, and the parent's share of that volume. These need trade data and
are absent without it.

## Use

```rust
let market = MarketData::new(quotes, trades);
let reports = analyse_all(&orders, &instruments, &market, &Options::default())?;
for r in &reports { println!("{}", r.csv_row()); }          // see csv_header()
let by_policy = summarise(&reports, |r| r.policy.clone())?;  // or by any other key
let by_intent = summarise_intents(&reports)?;
```

`orders` holds envelopes and children, as the native cache does. For the reference
strategy, `xi_strategies::backtest::analyse` does this with the previous close as decision
price, so waiting for the sale before the purchase counts as `delay`.

## Reading it

- **`spread` alone does not show that resting is cheaper.** A resting child always earns
  it, but the parent pays for waiting in `timing` on later children. Compare whole parents.
- **`markout`** is the loss against the mid some time after each fill (default 60 s).
  Resting children with a positive markout were filled because the market was moving
  through them. It is not part of the shortfall.
- **Policies are only comparable over many parents in similar markets.** One parent's
  `timing` is mostly luck.
- **Simulated fills prove the arithmetic, not the cost.** The backtest venue has no queue,
  and the rotation's intraday prices are invented.

## Limits

- An error is returned, never a guess, when a parent is open, its history does not replay,
  or a needed quote is missing. Fees must be in the quote currency.
- Inverse instruments are refused. Summaries cover one currency at a time.
- Market volume may include the parent's own fills on a live feed.
- `analyse_all` covers Xi parents only. Everything is computed on request; nothing is
  stored or updated while a parent runs, and there is no Python interface.
