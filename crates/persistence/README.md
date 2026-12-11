# xi-persistence


Data persistence and storage for [XiTrading](https://nautilustrader.io).

The `xi-persistence` crate provides data persistence capabilities including reading and writing
trading data to various storage backends. This includes Apache Parquet file support, streaming data
pipelines, and cloud storage integration for historical data management.

## XiTrading

[XiTrading](https://nautilustrader.io) is an open-source, production-grade, Rust-native
engine for multi-asset, multi-venue trading systems.

The system spans research, deterministic simulation, and live execution within a single
event-driven architecture, providing research-to-live semantic parity.

## Feature flags

This crate provides feature flags to control source code inclusion during compilation:

- `cloud`: Enables cloud storage backends (S3, Azure, GCP, HTTP) via `object_store`.
- `defi`: Enables DeFi (Decentralized Finance) support.
- `extension-module`: Builds as a Python extension module.
- `high-precision`: Enables
  [high-precision mode](https://nautilustrader.io/docs/nightly/getting_started/installation/#precision-mode)
  to use 128-bit value types.
- `python`: Enables Python bindings from [PyO3](https://pyo3.rs) and auto-enables `cloud`.

## Documentation

See [Parquet streaming](../../docs/how_to/stream_parquet_catalog.md) for staging, promotion, and query visibility.

See [the docs](https://docs.rs/nautilus-persistence) for more detailed usage.

## License

The source code for XiTrading is available on GitHub under the [GNU Lesser General Public License v3.0](https://www.gnu.org/licenses/lgpl-3.0.en.html).

---

Xi Trading is an independent derivative of NautilusTrader, originally developed by Nautech Systems.
For more information, visit <https://nautilustrader.io>.

Use of this software is subject to the [Disclaimer](https://nautilustrader.io/legal/disclaimer/).


© 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
