# Strategy workflow and extension guide

## Run the offline example

Follow [Getting Started](GETTING_STARTED.md) to build and install the two local wheels. From the repository root:

```bash
.venv-xi/bin/python examples/python/round_trip.py
.venv-xi/bin/python -m unittest discover -s xi/python/tests -v
```

The example subscribes to five synthetic EUR/USD quotes, buys 1,000 units and sells 1,000 units using the inherited native matching engine. Both orders fill. With the deliberately zero-fee model the verified fill prices are 1.10002 and 1.10100 and the realized PnL is 0.98 USD. The final position is flat. This is not a strategy performance claim.

## Python composition

Use `xi_trader.backtest.BacktestEngine`, `xi_trader.trading.Strategy` and the native types from `xi_trader.model`. The engine owns event dispatch, clock, matching, risk, cache and accounting. A strategy overrides callbacks such as `on_start`, `on_quote` and `on_order_filled`; submit orders via its inherited order factory. Configure an explicit native risk limit (bypass disabled), simulated venue and explicit fee model, register instruments and strategies, add native data, run and dispose. See the complete executable example rather than duplicating engine logic.

## Custom historical source

```python
from xi_trader.research import Quote, load_quotes
from xi_trader.model import InstrumentId

class MemorySource:
    def quotes(self):
        yield Quote(1704067200000000000, "1.10000", "1.10002", "100000", "100000")

ticks = load_quotes(MemorySource(), InstrumentId.from_str("EURUSD.SIM"))
```

Implement the structural QuoteSource protocol to read a local file, database or generated historical fixture. Sources must provide strictly increasing nanosecond timestamps and positive finite decimal prices and sizes. This initial adapter is single-instrument and eagerly materialized, with event time equal to availability time; it does not yet represent exchange/receive time differences or same-time ordering. Do not use it for data requiring those semantics. The native engine retains its own richer data ingestion facilities.

## Results and determinism

The Xi snapshot captures normalized economic order fields, strategy-observed fill events and native position PnL. It intentionally excludes random run identifiers and wall-clock timings. The current repeatability test compares CSV and in-memory data sources on the same fixture. This is not a full event journal, a reconciliation ledger, or a universal deterministic replay guarantee. Orders and positions are sorted by their economic fields; fills retain observed order.

## Rust public interface

The `xi-trader` crate exposes `xi_trader::model`, `xi_trader::backtest`, `xi_trader::trading`, `xi_trader::common` and `xi_trader::core`. These are re-exports of the pinned native implementations, not translated copies. Local Rust applications can depend on `xi/crates/xi-trader` by path and use the inherited engine and model APIs. Run `cargo test --manifest-path xi/Cargo.toml --workspace --locked` to verify the facade. No separate Rust strategy adapter or Xi-owned native simulator is provided in M2.

## Ownership and substitution

| Component | Owner | Extension boundary |
| --- | --- | --- |
| Clock, message bus, matching, risk, cache, positions | Inherited engine | Existing native configuration and extension APIs |
| Strategy callbacks and order factory | Inherited engine | Python or Rust strategy |
| Historical quote retrieval | Xi | QuoteSource protocol |
| Research result snapshot | Xi | Explicit normalized output schema |
| Institutional parent order lifecycle | Future Xi M3 | Integrate with inherited child orders; do not duplicate child accounting |

Introduce additional boundaries only for concrete requirements. See [progressive replacement](XI_PROGRESSIVE_REPLACEMENT.md).

## Verified scope

Linux CPython 3.13, pinned local native wheel, eight passing facade and research tests in final run 49066291898, including explicit notional-limit denial with no fills or positions. No live trading, broad risk policy certification, production data ingestion, multi-venue behavior or performance claim.
