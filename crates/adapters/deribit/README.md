# xi-deribit


[XiTrading](https://nautilustrader.io) adapter for the [Deribit](https://www.deribit.com) derivatives exchange.

The `xi-deribit` crate provides live market data, historical requests, and order execution for
options, futures, perpetuals, spot, and combo instruments. It includes typed HTTP and WebSocket
clients, instrument loading, and live-node factories for the **Deribit API v2**.

Deribit uses JSON-RPC 2.0 over both HTTP and WebSocket transports (not REST).
WebSocket is preferred for subscriptions and real-time data.

The official Deribit API reference can be found at <https://docs.deribit.com/>.

## XiTrading

[XiTrading](https://nautilustrader.io) is an open-source, production-grade, Rust-native trading engine
with a deterministic, event-driven architecture for multi-asset, multi-venue systems.

The system spans research, simulation, and live execution, providing research-to-live semantic parity.

## Configuration

See the [integration guide](../../../docs/integrations/deribit.md) for client settings,
credentials, and connection setup.

## Feature flags

Feature flags control code inclusion for Rust builds and Python bindings:

- `arrow`: Enables Apache Arrow data support.
- `examples`: Enables the crate's example binaries.
- `extension-module`: Builds as a Python extension module.
- `high-precision` (default): Enables
  [high-precision mode](https://nautilustrader.io/docs/nightly/getting_started/installation/#precision-mode)
  to use 128-bit value types.
- `python`: Enables Python bindings from [PyO3](https://pyo3.rs).

## Documentation

- [Rust API reference](https://docs.rs/nautilus-deribit)
- [Integration guide](../../../docs/integrations/deribit.md)
- [Rust examples](examples/)
- [Python examples](../../../examples/live/deribit/)

## License

The source code for XiTrading is available on GitHub under the [GNU Lesser General Public License v3.0](https://www.gnu.org/licenses/lgpl-3.0.en.html).

---

Xi Trading is an independent derivative of NautilusTrader, originally developed by Nautech Systems.
For more information, visit <https://nautilustrader.io>.

Use of this software is subject to the [Disclaimer](https://nautilustrader.io/legal/disclaimer/).


© 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
