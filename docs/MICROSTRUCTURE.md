# Market microstructure signals (M8)

`xi_engine::microstructure` turns quotes, trades and order books into signals that
execution policies, strategies and research share. All three run the same code, so a signal
studied on recorded data has the same value inside a live strategy or parent.

## What it measures

Positive always means buying pressure. Averages and sums cover the last `window_ns`
(default 60 s).

| Signal | Where | Meaning |
|---|---|---|
| Spread | `touch.spread()`, `average_spread` | Now, and weighted by how long each was quoted |
| Microprice | `touch.microprice()` | Mid pulled towards the side showing less size |
| Touch imbalance | `touch.imbalance()` | Size at the best prices, -1 to 1 |
| Trade flow | `traded` | Buy, sell and unsigned volume, VWAP, and `imbalance()` from -1 to 1 |
| Order flow | `quote_flow` | Size added to the bid or taken from the ask, less the reverse (Cont, Kukanov and Stoikov) |
| Trade impact | `impact` | What takers paid over the mid, how far the mid then moved their way (`impact_ns` later, default 5 s), and what the resting side kept |
| Impact slope | `impact_slope` | Mid move per unit of net buying, over the kept buckets |
| Time buckets | `buckets()` | Mid open/high/low/close, spread, trades and order flow per `bucket_ns` (default 10 s) |
| Depth | `Depth` | Size and imbalance over several book levels, and the cost of taking a quantity now |

`Depth` reads the order book the native engine maintains; Xi keeps no second book. The
inherited `BookImbalanceRatio` is unsigned (smaller size over larger), so it cannot tell
buying from selling pressure and is not used.

## Look-ahead

Time is when data became available (`ts_init`), not when it happened at the venue.

- A snapshot of the past is refused once later input has arrived.
- A time bucket is hidden until it ends.
- Trade impact is reported only after its delay has passed.
- Input that happened before input already seen of the same kind is ignored, so a late
  print cannot rewrite the present. Its volume is lost from `traded`.
- `forward_moves` looks ahead on purpose. Use it to judge a signal, never as one.

The module knows nothing about when your order arrives. A backtest without order latency
still fills at the quote the signal was computed from, so configure latency.

## In a strategy

```rust
let mut features = Microstructure::new(instrument_id, Config::default())?;
// on_quote / on_trade
features.on_quote(&quote);
features.on_trade(&trade);
// on a timer
let now = features.snapshot(self.clock().timestamp_ns().as_u64())?;
let depth = self.cache().order_book(&instrument_id).map(|b| Depth::from_book(b, levels));
```

Check `warm` (a whole window has been followed) and `quote_age_ns()` before acting: a quiet
market and a broken feed look alike. `reset()` it at the start of each session, or the
overnight gap counts as order flow. `xi_strategies::pressure` is a complete example.

## In an execution policy

The built-in `pressure` policy is `twap` that takes liquidity early when resting size and
recent trades both press against the parent (see [PARENT_EXECUTION.md](PARENT_EXECUTION.md)).
Your own `ChildPolicy` returns its `SignalNeeds` from `signals()` and finds the result in
`PolicyView::signals`. Each child records the pressure its policy saw.

## In research

```rust
let samples = sample(instrument_id, config, &data, every_ns)?;  // data in ts_init order
let moves = forward_moves(&samples, steps);
```

```bash
cargo run --manifest-path xi/Cargo.toml -p xi-strategies --example microstructure_research
```

## Limits

- **No signal here has been shown to predict anything.** Tests and examples use synthetic
  markets, some of which move with order flow by construction. The default thresholds of
  `pressure` are not calibrated.
- Trades without a named aggressor are signed by comparing them with the mid. That is a
  guess, and depends on trades and quotes arriving in the right order.
- On a live feed your own orders and fills are part of the signals.
- A snapshot takes time proportional to the spread changes in its window. Speed has not
  been measured.
- There is no Python interface.
