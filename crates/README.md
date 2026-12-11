# xi-trading


Container crate for [XiTrading](https://nautilustrader.io).

This crate re-exports the core, model, and common component crates as a small
stable entry point. Use the individual `nautilus-*` crates for adapter,
backtest, live, and other crate-specific APIs.

The first re-exported modules are:

- `common`: Common machinery from `xi-common`.
- `core`: Core primitives, identifiers, time, and precision support from `xi-core`.
- `model`: Trading domain model and data types from `xi-model`.

Use the other component crates that match your use case:

- `xi-data`: Data engine and market data processing.
- `xi-backtest`: Backtesting machinery.
- `xi-live`: Live trading machinery.
- `xi-trading`: Strategy and actor APIs.
- `xi-execution`: Execution engine and order management.
- `xi-portfolio`: Portfolio accounting.
- `xi-risk`: Risk engine.

Venue adapters publish as separate crates.

## XiTrading

[XiTrading](https://nautilustrader.io) is an open-source, production-grade,
Rust-native engine for multi-asset, multi-venue trading systems.

The system spans research, deterministic simulation, and live execution within a
single event-driven architecture, providing research-to-live semantic parity.

## Feature flags

This crate provides feature flags to control source code inclusion during compilation:

- `test-support`: Enables model test fixtures, builders, specs, and defaults.

## Documentation

See [the XiTrading documentation](https://nautilustrader.io/docs) and the
component crate docs on [docs.rs](https://docs.rs/releases/search?query=nautilus).

## License

The source code for XiTrading is available on GitHub under the
[GNU Lesser General Public License v3.0](https://www.gnu.org/licenses/lgpl-3.0.en.html).

Use of this software is subject to the
[Disclaimer](https://nautilustrader.io/legal/disclaimer/).
