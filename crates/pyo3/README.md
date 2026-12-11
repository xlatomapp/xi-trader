# xi-pyo3


Python bindings for [XiTrading](https://nautilustrader.io).

The `xi-pyo3` crate provides all [PyO3](https://pyo3.rs) Python bindings for the
main `xi_trading` Python package, built via [maturin](https://github.com/PyO3/maturin).

## XiTrading

[XiTrading](https://nautilustrader.io) is an open-source, production-grade, Rust-native
engine for multi-asset, multi-venue trading systems.

The system spans research, deterministic simulation, and live execution within a single
event-driven architecture, providing research-to-live semantic parity.

## Feature flags

This crate provides feature flags to control source code inclusion during compilation:

- `adapters` (default): Enables all adapter Python bindings except blockchain.
- `arrow`: Enables Apache Arrow support in dependent crates.
- `defi`: Enables DeFi (Decentralized Finance) support, including blockchain adapters.
- `extension-module`: Builds as a Python extension module and is automatically enabled by `maturin`.
- `high-precision`: Uses 128-bit value types throughout the workspace.
- `hypersync`: Enables HyperSync support for the blockchain adapter.
- `interactive-brokers-gateway`: Enables the Interactive Brokers gateway bindings for the stub generator.
- `mimalloc`: Sets [mimalloc](https://crates.io/crates/mimalloc) as Rust's global allocator.
- `postgres`: Enables PostgreSQL (sqlx) back-ends in dependent crates.
- `redis`: Enables Redis based infrastructure in dependent crates.
- `tracing-bridge`: Enables the `tracing` subscriber bridge for log integration.

## Embedding Python

Use git or path dependencies for `xi-pyo3`, which is not published to crates.io.
All XiTrading dependencies must use the same source and revision to share types.
Enable `xi-live`'s `python` feature and leave `extension-module` disabled when embedding.
For core bindings without the standard adapters, set `default-features = false` on `xi-pyo3`.

In the host workspace's root `Cargo.toml`, add a `[patch.crates-io]` entry for `pyo3-stub-gen`.
Use this checkout's [in-tree metadata crate](../pyo3-stubgen/src/metadata) as its `path`.
Cargo does not inherit patches from dependency workspaces.

Add the directory containing the matching `xi_trading` Python package to Python's import path
(the `python/` directory in the same checkout). Make your component and configuration modules importable too.

1. Call `register_embedded_module()` from `xi-pyo3` before `pyo3::Python::initialize()`.
1. After initialization, import `_libxi` with `py.import("_libxi")` inside
   `pyo3::Python::attach`, before importing `xi_trading` or any component module. This registers
   the `xi_trading._libxi` alias so imports use the embedded bindings.
1. Before starting the node, register the components from their importable configurations:
   - Actors: `xi_system::trader::Trader::add_actor_from_importable_config` with
     `xi_common::actor::data_actor::ImportableActorConfig`, through
     `node.kernel().trader().borrow_mut()`.
   - Execution algorithms: `xi_live::node::LiveNode::add_python_exec_algorithm_from_config` with
     `xi_trading::ImportableExecutionAlgorithmConfig`.
   - Strategies: `xi_live::node::LiveNode::add_python_strategy_from_config` with
     `xi_trading::ImportableStrategyConfig`.

Use `module.path:ClassName` for `actor_path`, `exec_algorithm_path`, `strategy_path`, and `config_path`.
To construct a component without a configuration argument, leave both `config_path` and the `config`
dictionary empty.

## License

The source code for XiTrading is available on GitHub under the [GNU Lesser General Public License v3.0](https://www.gnu.org/licenses/lgpl-3.0.en.html).

The `hypersync` feature includes MPL-2.0 code. See the [blockchain adapter notices](../adapters/blockchain/licenses/THIRD_PARTY_LICENSES.md).

---

Xi Trading is an independent derivative of NautilusTrader, originally developed by Nautech Systems.
For more information, visit <https://nautilustrader.io>.

Use of this software is subject to the [Disclaimer](https://nautilustrader.io/legal/disclaimer/).


© 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
