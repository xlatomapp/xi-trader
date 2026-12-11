# xi-backtest


Backtest engine for [XiTrading](https://nautilustrader.io).

The `xi-backtest` crate provides an event-driven backtesting framework that allows
quantitative traders to test and validate trading strategies on historical data with high
fidelity market simulation. The system replicates real market conditions including:

- Event-driven backtesting engine with simulated exchanges.
- Market data replay with configurable latency and fill models.
- Order matching engines with realistic execution simulation.
- Multi-venue and multi-asset backtesting capabilities.
- Configuration and state management.

## XiTrading

[XiTrading](https://nautilustrader.io) is an open-source, production-grade, Rust-native
engine for multi-asset, multi-venue trading systems.

The system spans research, deterministic simulation, and live execution within a single
event-driven architecture, providing research-to-live semantic parity.

## Feature flags

This crate provides feature flags to control source code inclusion during compilation:

- `defi`: Enables DeFi replay APIs and data-engine routing.
- `examples`: Enables example strategies and the EMA crossover backtest example.
- `extension-module`: Builds as a Python extension module.
- `high-precision`: Enables
  [high-precision mode](https://nautilustrader.io/docs/nightly/getting_started/installation/#precision-mode)
  to use 128-bit value types.
- `mimalloc`: Uses [mimalloc](https://crates.io/crates/mimalloc) as the global allocator for
  bundled Rust examples.
- `plugin`: Provides a compatibility flag without enabling additional code.
- `python`: Enables Python bindings from [PyO3](https://pyo3.rs).
- `streaming`: Enables the `xi-persistence` dependency for streaming configuration.

## Documentation

See [the docs](https://docs.rs/nautilus-backtest) for more detailed usage.

## License

The source code for XiTrading is available on GitHub under the [GNU Lesser General Public License v3.0](https://www.gnu.org/licenses/lgpl-3.0.en.html).

---

Xi Trading is an independent derivative of NautilusTrader, originally developed by Nautech Systems.
For more information, visit <https://nautilustrader.io>.

Use of this software is subject to the [Disclaimer](https://nautilustrader.io/legal/disclaimer/).


© 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
