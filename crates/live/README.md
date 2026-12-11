# xi-live


Live system node for [XiTrading](https://nautilustrader.io).

The `xi-live` crate provides high-level abstractions and infrastructure for running live trading
systems, including data streaming, execution management, and system lifecycle handling.
It builds on top of the system kernel to provide simplified interfaces for live deployment:

- `LiveNode` High-level abstraction for live system nodes.
- `LiveNodeConfig` Configuration for live node deployment.
- `AsyncRunner` for managing system real-time data flow.

## XiTrading

[XiTrading](https://nautilustrader.io) is an open-source, production-grade, Rust-native
engine for multi-asset, multi-venue trading systems.

The system spans research, deterministic simulation, and live execution within a single
event-driven architecture, providing research-to-live semantic parity.

## Feature flags

This crate provides feature flags to control source code inclusion during compilation:

- `defi`: Enables DeFi (Decentralized Finance) support.
- `examples`: Enables example strategies and testkit support for live nodes.
- `extension-module`: Builds as a Python extension module.
- `fuzz`: Provides shared libFuzzer integration for adapter fuzz binaries.
- `node` (default): Enables the full live node, builder, config, and execution manager.
- `plugin` (default): Keeps compatibility stubs for plug-in config validation.
- `python`: Enables Python bindings from [PyO3](https://pyo3.rs) and auto-enables `node` and
  `streaming`.
- `simulation`: Enables deterministic simulation testing with
  [MadSim](https://crates.io/crates/madsim).
- `streaming`: Enables the `xi-persistence` dependency for streaming configuration and
  requires `node`.
- `test-support`: Enables shared execution harnesses for adapter integration tests.

## Documentation

See [the docs](https://docs.rs/nautilus-live) for more detailed usage.

## License

The source code for XiTrading is available on GitHub under the [GNU Lesser General Public License v3.0](https://www.gnu.org/licenses/lgpl-3.0.en.html).

---

Xi Trading is an independent derivative of NautilusTrader, originally developed by Nautech Systems.
For more information, visit <https://nautilustrader.io>.

Use of this software is subject to the [Disclaimer](https://nautilustrader.io/legal/disclaimer/).


© 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
