# Getting started

## 1. Install

Build the local Xi Trading source with Python 3.13–3.15. Follow the [installation guide](installation.md), then verify the import. No Xi package has been published. M0 executable validation is pending.

```bash
uv run --project python --no-sync python -c "import xi_trading; print(xi_trading.__version__)"
```

## 2. Run the quickstart

The [Quickstart](quickstart) runs your first backtest in five minutes using synthetic
data. No downloads, no catalog setup.

The getting-started tutorials all use a simple EMA crossover strategy. This is
deliberate. The trading logic is not the focus. These tutorials teach how the
engine operates: data loading, venue simulation, order lifecycle, and reporting.
The [tutorials](../tutorials/) introduce different strategies (mean reversion,
order book imbalance, grid market making) once the engine mechanics are clear.

## 3. Choose your path

- **Backtesting** - learn the two API levels below, then work through the
  [tutorials](../tutorials/) for strategy pattern walkthroughs.
- **Live trading** - see the
  [Configure a live trading node](../how_to/configure_live_trading.md) how-to
  and [Integrations](../integrations/) for supported venues.
- **Data workflows** - see the [how-to guides](../how_to/) for loading
  external data and setting up the Parquet data catalog.
- **Building adapters** - see the [Developer guide](../developer_guide/).

## Backtesting API levels

XiTrading provides two API levels for backtesting:

| API level                             | Entry point      | Best for                                                              |
| :------------------------------------ | :--------------- | :-------------------------------------------------------------------- |
| [Low-level API](backtest_low_level)   | `BacktestEngine` | Direct component access, library development                          |
| [High-level API](backtest_high_level) | `BacktestNode`   | Production workflows, easier transition to live trading (recommended) |

The high-level API requires a Parquet-based data catalog. The low-level API works with
in-memory data but has no live-trading path.

:::warning[One node per process]
Running multiple `BacktestNode` or `LiveNode` instances concurrently in the same
process is not supported due to global singleton state. Sequential execution with
proper disposal between runs is supported. The `LiveNode` construction guard
applies across all threads. Before building a replacement, drop the previous
node or release all Python references to it on its owning thread.

See [Processes and threads](../concepts/architecture.md#processes-and-threads) for
details.
:::

See the [Backtesting](../concepts/backtesting/) concept guide for help choosing an
API level.

## Examples in the repository

See the local source tree:

| Directory                                                                                               | Contains                                              |
| :------------------------------------------------------------------------------------------------------ | :---------------------------------------------------- |
| [examples/](../../examples/)                    | Runnable Python examples organized by environment     |
| [docs/tutorials/](../tutorials/)                                                                        | Tutorials demonstrating common workflows              |
| [docs/concepts/](../concepts/)                                                                          | Concept guides with illustrative code snippets        |
| [python/tests/unit/](../../python/tests/unit/) | Unit tests covering core functionality and edge cases |

