# xi-cli


Command-line interface and tools for [XiTrading](https://nautilustrader.io).

The `xi-cli` crate provides a command-line interface for managing and
operating XiTrading installations. It includes tools for database management,
system configuration, and operational utilities:

- Database initialization and management commands.
- PostgreSQL schema setup and maintenance.
- Configuration validation and setup utilities.
- System administration and operational tools.

The `xi-blockchain` binary provides block sync, DEX pool discovery, and pool analysis.
Build it from the `xi-blockchain` crate with the `hypersync` feature.

## Feature flags

- `high-precision`: Builds catalog migration with 128-bit fixed-point values and up to 16 decimal
  places. The published `xi` binary enables this feature.

## XiTrading

[XiTrading](https://nautilustrader.io) is an open-source, production-grade, Rust-native
engine for multi-asset, multi-venue trading systems.

The system spans research, deterministic simulation, and live execution within a single
event-driven architecture, providing research-to-live semantic parity.

## Documentation

See [the docs](https://docs.rs/nautilus-cli) for more detailed usage.

## License

The source code for XiTrading is available on GitHub under the [GNU Lesser General Public License v3.0](https://www.gnu.org/licenses/lgpl-3.0.en.html).

---

Xi Trading is an independent derivative of NautilusTrader, originally developed by Nautech Systems.
For more information, visit <https://nautilustrader.io>.

Use of this software is subject to the [Disclaimer](https://nautilustrader.io/legal/disclaimer/).


© 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
