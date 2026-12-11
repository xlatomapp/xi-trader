# xi-infrastructure


Database and messaging infrastructure for [XiTrading](https://nautilustrader.io).

The `xi-infrastructure` crate provides backend database implementations and message bus adapters
that enable XiTrading to scale from development to production deployments. This includes
enterprise-grade data persistence and messaging capabilities:

- **Redis integration**: Cache database and message bus implementations using Redis.
- **PostgreSQL integration**: SQL-based cache database with full data models.
- **Connection management**: Connection handling with retry logic and health monitoring.
- **Serialization options**: Support for JSON and MessagePack encoding formats.
- **Python bindings**: PyO3 integration for Python interoperability.

The crate supports multiple database backends through feature flags, allowing users to choose
the appropriate infrastructure components for their specific deployment requirements and scale.

## XiTrading

[XiTrading](https://nautilustrader.io) is an open-source, production-grade, Rust-native
engine for multi-asset, multi-venue trading systems.

The system spans research, deterministic simulation, and live execution within a single
event-driven architecture, providing research-to-live semantic parity.

## Feature flags

This crate provides feature flags to control source code inclusion during compilation:

- `defi`: Enables token currency identity checks and recovery for Redis and Postgres.
- `extension-module`: Builds as a Python extension module.
- `postgres`: Enables the PostgreSQL SQLx models and cache database backend.
- `python`: Enables Python bindings from [PyO3](https://pyo3.rs).
- `redis` (default): Enables the Redis cache database and message bus backing implementations.

## Documentation

See [the docs](https://docs.rs/nautilus-infrastructure) for more detailed usage.

## License

The source code for XiTrading is available on GitHub under the [GNU Lesser General Public License v3.0](https://www.gnu.org/licenses/lgpl-3.0.en.html).

---

Xi Trading is an independent derivative of NautilusTrader, originally developed by Nautech Systems.
For more information, visit <https://nautilustrader.io>.

Use of this software is subject to the [Disclaimer](https://nautilustrader.io/legal/disclaimer/).


© 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
