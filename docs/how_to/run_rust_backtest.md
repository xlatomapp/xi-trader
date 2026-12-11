# Run a Backtest (Rust)

Nautilus provides two Rust APIs for backtesting: `BacktestEngine`
(low-level) and `BacktestNode` (high-level with catalog streaming). This
guide covers both.

For background on backtesting concepts, fill models, and matching engine
behavior, see the [Backtesting](../concepts/backtesting/) concept guide.
For project setup and feature flags, see the
[Rust](../concepts/rust.md#project-setup) concept guide.

## Dependencies

Add the following to your `Cargo.toml`. The `streaming` and
`xi-persistence` entries are only needed for the high-level
`BacktestNode` API.

```toml
[dependencies]
xi-backtest = { version = "0.67", features = ["streaming"] }
xi-execution = "0.67"
xi-model = { version = "0.67", features = ["test-support"] }
xi-persistence = "0.67"
xi-trading = { version = "0.67", features = ["examples"] }

ahash = "0.8"
anyhow = "1"
tempfile = "3"
ustr = "1"
```

If you only need the low-level `BacktestEngine`, drop `streaming`,
`xi-persistence`, `tempfile`, and `ustr`.

## BacktestEngine (low-level API)

The low-level API gives direct control: you build the engine, add venues and
instruments, load data in memory, register strategies, and run.

### 1. Create the engine

```rust
use xi_backtest::{config::BacktestEngineConfig, engine::BacktestEngine};

let mut engine = BacktestEngine::new(BacktestEngineConfig::default())?;
```

### 2. Add a venue

`SimulatedVenueConfig` uses a `bon::Builder`: only required fields must be set,
every other setting falls back to a documented default. `build()` validates the
configuration and returns a `ConfigResult`, so propagate or unwrap it.

```rust
use xi_backtest::config::SimulatedVenueConfig;
use xi_execution::models::fee::{FeeModelAny, MakerTakerFeeModel};
use xi_model::{
    enums::{AccountType, BookType, OmsType},
    identifiers::Venue,
    types::Money,
};

engine.add_venue(
    SimulatedVenueConfig::builder()
        .venue(Venue::from("SIM"))
        .oms_type(OmsType::Hedging)
        .account_type(AccountType::Margin)
        .book_type(BookType::L1_MBP)
        .starting_balances(vec![Money::from("1_000_000 USD")])
        .fee_model(FeeModelAny::MakerTaker(MakerTakerFeeModel::zero()).into())
        .build()?,
)?;
```

Override any default by chaining setters, e.g. `.reject_stop_orders(false)` or
`.allow_cash_borrowing(true)`.

### 3. Add instruments and data

```rust
use xi_model::instruments::{
    Instrument, InstrumentAny, stubs::audusd_sim,
};

let instrument = InstrumentAny::CurrencyPair(audusd_sim());
let instrument_id = instrument.id();
engine.add_instrument(&instrument)?;

let quotes = generate_quotes(instrument_id); // Your data loading function
engine.add_data(quotes, None, true, true)?;
```

### 4. Register a strategy and run

```rust
use xi_model::types::Quantity;
use xi_trading::examples::strategies::EmaCross;

let strategy = EmaCross::new(
    instrument_id,
    Quantity::from("100000"),
    10, // fast EMA period
    20, // slow EMA period
);

engine.add_strategy(strategy)?;
engine.run(None, None, None, false)?;
```

### Run the full example

```bash
cargo run -p xi-backtest --features examples --example engine-ema-cross
```

Source:
[`crates/backtest/examples/engine_ema_cross.rs`](https://github.com/nautechsystems/nautilus_trader/tree/develop/crates/backtest/examples/engine_ema_cross.rs)

## BacktestNode (high-level API)

The high-level API loads data from a `ParquetDataCatalog` and streams in
configurable chunk sizes. Requires the `streaming` feature on
`xi-backtest`.

### 1. Write data to a catalog

```rust
use xi_model::instruments::{
    Instrument, InstrumentAny, stubs::audusd_sim,
};
use xi_persistence::backend::parquet::catalog::ParquetDataCatalog;
use tempfile::TempDir;

let instrument = InstrumentAny::CurrencyPair(audusd_sim());
let instrument_id = instrument.id();
let quotes = generate_quotes(instrument_id);

let temp_dir = TempDir::new()?;
let catalog_path = temp_dir.path().to_str()
    .context("temp dir path is not valid UTF-8")?
    .to_string();
let catalog = ParquetDataCatalog::builder().uri(temp_dir.path()).build()?;

catalog.write_instruments(vec![instrument])?;
catalog.write_to_parquet(&quotes, None, None, None)?;
```

### 2. Configure the run

```rust
use xi_backtest::config::{
    BacktestDataConfig, BacktestRunConfig, BacktestVenueConfig, XiDataType,
};
use xi_model::enums::{AccountType, BookType, OmsType};
use xi_persistence::config::DataCatalogConfig;

let venue_config = BacktestVenueConfig::builder()
    .name("SIM")
    .oms_type(OmsType::Hedging)
    .account_type(AccountType::Margin)
    .book_type(BookType::L1_MBP)
    .starting_balances(vec!["1_000_000 USD".to_string()])
    .build()?;

let data_config = BacktestDataConfig::builder()
    .data_type(XiDataType::QuoteTick)
    .catalog(DataCatalogConfig::new(catalog_path, None, None))
    .instrument_id(instrument_id)
    .build()?;

let run_config = BacktestRunConfig::builder()
    .id("ema-cross-run".to_string())
    .venues(vec![venue_config])
    .data(vec![data_config])
    .chunk_size(100)
    .build()?;
```

### 3. Build, add strategies, and run

```rust
use xi_backtest::node::BacktestNode;
use xi_model::types::Quantity;
use xi_trading::examples::strategies::EmaCross;

let mut node = BacktestNode::new(vec![run_config])?;
node.build()?;

let engine = node.get_engine_mut("ema-cross-run")
    .context("engine not found for run config ID")?;
let strategy = EmaCross::new(
    instrument_id,
    Quantity::from("100000"),
    10,
    20,
);
engine.add_strategy(strategy)?;

node.run()?;
```

### Run the full example

```bash
cargo run -p xi-backtest --features examples,streaming --example node-ema-cross
```

Source:
[`crates/backtest/examples/node_ema_cross.rs`](https://github.com/nautechsystems/nautilus_trader/tree/develop/crates/backtest/examples/node_ema_cross.rs)
