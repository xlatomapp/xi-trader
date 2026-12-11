# xi-blockchain


[XiTrading](https://nautilustrader.io) blockchain adapter for DeFi data ingestion.

The `xi-blockchain` crate loads DEX pools and token definitions and ingests real-time and
historical on-chain data for analytics and trading strategies. It connects RPC and optional
HyperSync sources to XiTrading for block, swap, and liquidity-event processing.

Official API references: [Ethereum JSON-RPC](https://ethereum.org/en/developers/docs/apis/json-rpc/)
and [Envio HyperSync](https://docs.envio.dev/docs/HyperSync/overview).

## XiTrading

[XiTrading](https://nautilustrader.io) is an open-source, production-grade, Rust-native trading engine
with a deterministic, event-driven architecture for multi-asset, multi-venue systems.

The system spans research, simulation, and live execution, providing research-to-live semantic parity.

## Configuration

See the [integration guide](../../../docs/integrations/blockchain.md) for client settings,
credentials, and connection setup.

## Feature flags

Feature flags control code inclusion for Rust builds and Python bindings:

- `extension-module`: Builds as a Python extension module.
- `hypersync`: Enables the HyperSync JSON integration and the `xi-blockchain` binary.
- `python`: Enables Python bindings from [PyO3](https://pyo3.rs).
- `turmoil`: Enables deterministic network simulation testing with [turmoil](https://crates.io/crates/turmoil).

## Examples

Run the commands below from the repository root.

### Watch live blocks and pool events

The [data tester](examples/node_data_tester.rs) subscribes to blocks, swaps, and liquidity updates
for a Uniswap V3 pool on Arbitrum. Edit `CHAIN`, `DEX_TYPE`, and `POOL_INSTRUMENT_ID` in the example
to select another chain and pool.

Set the required environment variables, or add them to a Git-ignored `.env` file in the repository root:

```dotenv
ENVIO_API_TOKEN=YOUR_ENVIO_API_TOKEN
RPC_HTTP_URL=https://your-arbitrum-rpc.example
RPC_WSS_URL=wss://your-arbitrum-rpc.example
```

The example reads all three variables at startup. It uses HyperSync for live data by default.
To use WSS RPC live streams, set `use_hypersync_for_live_data(false)` in the example. Both RPC
endpoints must match the selected chain.

Prepare the Postgres cache and target pool for the selected chain and DEX using the
[pool sync runbook](../../../docs/integrations/blockchain.md#runbook-validate-a-live-pool-sync).
The example uses the default local Postgres connection; edit `postgres_cache_database_config`
if your database settings differ.

```bash
cargo run -p xi-blockchain --example blockchain-data-tester --features hypersync
```

### Discover Uniswap V3 pools and tokens on Ethereum

`xi-blockchain sync-dex` reads pool-creation events from HyperSync, fetches ERC-20 metadata
through HTTP RPC, and stores pools and tokens in Postgres. Set `ENVIO_API_TOKEN` and an Ethereum `RPC_HTTP_URL`,
and initialize the database as described in the
[integration guide](../../../docs/integrations/blockchain.md#local-services).

```bash
cargo run -p xi-blockchain --features hypersync --bin xi-blockchain -- \
    sync-dex --chain ethereum --dex UniswapV3
```

## Testing

The crate includes both standard integration tests and deterministic network simulation tests using turmoil.

To run standard tests:

```bash
cargo nextest run -p xi-blockchain
```

To run turmoil network simulation tests:

```bash
cargo nextest run -p xi-blockchain --features turmoil
```

The turmoil tests simulate various network conditions (reconnections, partitions, etc.) in a deterministic way, allowing reliable testing of network failure scenarios without flakiness.

## Documentation

- [Rust API reference](https://docs.rs/nautilus-blockchain)
- [Integration guide](../../../docs/integrations/blockchain.md)
- [Rust examples](examples/)
- [Python examples](../../../examples/live/blockchain/)

## License

The source code for XiTrading is available on GitHub under the [GNU Lesser General Public License v3.0](https://www.gnu.org/licenses/lgpl-3.0.en.html).

The `hypersync` feature includes MPL-2.0 code. See the [third-party notices](licenses/THIRD_PARTY_LICENSES.md).

---

Xi Trading is an independent derivative of NautilusTrader, originally developed by Nautech Systems.
For more information, visit <https://nautilustrader.io>.

Use of this software is subject to the [Disclaimer](https://nautilustrader.io/legal/disclaimer/).


© 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
