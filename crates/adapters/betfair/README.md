# xi-betfair


[XiTrading](https://nautilustrader.io) adapter for the [Betfair](https://www.betfair.com) betting exchange.

The `xi-betfair` crate connects Betfair market data and order execution to XiTrading.
It includes REST and streaming clients, instrument discovery, and historical file loading for
backtesting, with shared protocol models and live-node factories.

The official Betfair API reference can be found at <https://docs.developer.betfair.com/>.

## XiTrading

[XiTrading](https://nautilustrader.io) is an open-source, production-grade, Rust-native trading engine
with a deterministic, event-driven architecture for multi-asset, multi-venue systems.

The system spans research, simulation, and live execution, providing research-to-live semantic parity.

## Configuration

See the [integration guide](../../../docs/integrations/betfair.md) for client settings,
credentials, and connection setup.

## Feature flags

Feature flags control code inclusion for Rust builds and Python bindings:

- `arrow`: Enables Apache Arrow data support.
- `examples`: Enables the crate's example binaries.
- `extension-module`: Builds as a Python extension module.
- `high-precision`: Enables
  [high-precision mode](https://nautilustrader.io/docs/nightly/getting_started/installation/#precision-mode)
  to use 128-bit value types.
- `python`: Enables Python bindings from [PyO3](https://pyo3.rs).

## Documentation

- [Rust API reference](https://docs.rs/nautilus-betfair)
- [Integration guide](../../../docs/integrations/betfair.md)
- [Rust examples](examples/)
- [Python examples](../../../examples/live/betfair/)

## License

The source code for XiTrading is available on GitHub under the [GNU Lesser General Public License v3.0](https://www.gnu.org/licenses/lgpl-3.0.en.html).

---

Xi Trading is an independent derivative of NautilusTrader, originally developed by Nautech Systems.
For more information, visit <https://nautilustrader.io>.

Use of this software is subject to the [Disclaimer](https://nautilustrader.io/legal/disclaimer/).


© 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
