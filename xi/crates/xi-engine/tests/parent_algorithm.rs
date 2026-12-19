//! PROTOTYPE end-to-end checks: Xi parent ledger hosted in a native execution
//! algorithm, children executed by the native backtest venue.

use std::fmt::Debug;

use indexmap::IndexMap;
use nautilus_backtest::{
    config::{BacktestEngineConfig, SimulatedVenueConfig},
    engine::BacktestEngine,
};
use nautilus_common::actor::DataActor;
use nautilus_core::UnixNanos;
use nautilus_execution::models::fee::{FeeModelAny, MakerTakerFeeModel};
use nautilus_trading::{
    ExecutionAlgorithmConfig, Strategy, StrategyConfig, StrategyCore, nautilus_strategy,
};
use rust_decimal::Decimal;
use ustr::Ustr;
use xi_engine::{parent::ParentState, parent_algorithm::{ParentReports, XiParentAlgorithm}};
use xi_model::{
    data::{Data, QuoteTick},
    enums::{AccountType, BookType, OmsType, OrderSide, OrderStatus},
    events::OrderEventAny,
    identifiers::{ClientOrderId, ExecAlgorithmId, InstrumentId, StrategyId, Symbol, Venue},
    instruments::{CryptoPerpetual, Instrument, InstrumentAny},
    orders::{Order, OrderAny},
    types::{Currency, Money, Price, Quantity},
};

const ALGO: &str = "XI-PARENT";

#[derive(Clone, Copy)]
enum Envelope {
    Market,
    Limit(&'static str),
}

struct ParentStrategy {
    core: StrategyCore,
    instrument_id: InstrumentId,
    envelope: Envelope,
    quantity: &'static str,
    params: Vec<(&'static str, &'static str)>,
    cancel_on_quote: Option<usize>,
    quotes: usize,
    primary: Option<ClientOrderId>,
}

nautilus_strategy!(ParentStrategy);

impl Debug for ParentStrategy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ParentStrategy").finish()
    }
}

impl DataActor for ParentStrategy {
    fn on_start(&mut self) -> anyhow::Result<()> {
        self.subscribe_quotes(self.instrument_id, None, None);
        Ok(())
    }

    fn on_quote(&mut self, _quote: &QuoteTick) -> anyhow::Result<()> {
        self.quotes += 1;
        if self.quotes == 1 {
            let params: IndexMap<Ustr, Ustr> =
                self.params.iter().map(|(k, v)| (Ustr::from(k), Ustr::from(v))).collect();
            let (id, qty, algo) =
                (self.instrument_id, Quantity::from(self.quantity), Some(ExecAlgorithmId::from(ALGO)));
            let order: OrderAny = match self.envelope {
                Envelope::Market => self.order().market(
                    id, OrderSide::Buy, qty, None, None, None, algo, Some(params), None, None),
                Envelope::Limit(px) => self.order().limit(
                    id, OrderSide::Buy, qty, Price::from(px), None, None, None, None, None, None,
                    None, None, algo, Some(params), None, None),
            };
            self.primary = Some(order.client_order_id());
            self.submit_order(order, None, None, None)?;
        }
        if Some(self.quotes) == self.cancel_on_quote
            && let Some(primary) = self.primary
        {
            self.cancel_order(primary, None, None)?;
        }
        Ok(())
    }
}

fn instrument() -> InstrumentAny {
    InstrumentAny::CryptoPerpetual(
        CryptoPerpetual::builder()
            .instrument_id(InstrumentId::from("ETHUSDT-PERP.BINANCE"))
            .raw_symbol(Symbol::from("ETHUSDT"))
            .base_currency(Currency::from("ETH"))
            .quote_currency(Currency::from("USDT"))
            .settlement_currency(Currency::from("USDT"))
            .is_inverse(false)
            .price_precision(2)
            .size_precision(3)
            .price_increment(Price::from("0.01"))
            .size_increment(Quantity::from("0.001"))
            .max_quantity(Quantity::from("10000.0"))
            .min_quantity(Quantity::from("0.001"))
            .min_notional(Money::new(1.00, Currency::from("USDT")))
            .max_price(Price::from("15000.00"))
            .min_price(Price::from("1.0"))
            .margin_init(Decimal::ONE)
            .margin_maint(Decimal::new(35, 2))
            .ts_event(UnixNanos::default())
            .ts_init(UnixNanos::default())
            .build()
            .unwrap(),
    )
}

struct Run {
    engine: BacktestEngine,
    reports: ParentReports,
    instrument_id: InstrumentId,
}

fn run(strategy_args: (Envelope, &'static str, Vec<(&'static str, &'static str)>, Option<usize>),
       bid: &str, ask: &str, quotes: u64) -> Run {
    let mut engine = BacktestEngine::new(BacktestEngineConfig {
        bypass_logging: true,
        ..Default::default()
    })
    .unwrap();
    engine
        .add_venue(
            SimulatedVenueConfig::builder()
                .venue(Venue::from("BINANCE"))
                .oms_type(OmsType::Netting)
                .account_type(AccountType::Margin)
                .book_type(BookType::L1_MBP)
                .starting_balances(vec![Money::from("1_000_000 USDT")])
                .fee_model(FeeModelAny::MakerTaker(MakerTakerFeeModel::zero()).into())
                .build()
                .unwrap(),
        )
        .unwrap();
    let instrument = instrument();
    let instrument_id = instrument.id();
    engine.add_instrument(&instrument).unwrap();

    let algorithm = XiParentAlgorithm::new(ExecutionAlgorithmConfig {
        exec_algorithm_id: Some(ExecAlgorithmId::from(ALGO)),
        ..Default::default()
    });
    let reports = algorithm.reports();
    engine.add_exec_algorithm(algorithm).unwrap();

    let (envelope, quantity, params, cancel_on_quote) = strategy_args;
    engine
        .add_strategy(ParentStrategy {
            core: StrategyCore::new(StrategyConfig {
                strategy_id: Some(StrategyId::from("XI-PARENT-STRAT-001")),
                order_id_tag: Some("001".to_string()),
                ..Default::default()
            }),
            instrument_id,
            envelope,
            quantity,
            params,
            cancel_on_quote,
            quotes: 0,
            primary: None,
        })
        .unwrap();

    let data: Vec<Data> = (1..=quotes)
        .map(|i| {
            Data::Quote(QuoteTick::new(
                instrument_id,
                Price::from(bid),
                Price::from(ask),
                Quantity::from("1.000"),
                Quantity::from("1.000"),
                (i * 1_000_000_000).into(),
                (i * 1_000_000_000).into(),
            ))
        })
        .collect();
    engine.add_data(data, None, true, true).unwrap();
    engine.run(None, None, None, false).unwrap();
    Run { engine, reports, instrument_id }
}

fn split(run: &Run) -> (OrderAny, Vec<OrderAny>) {
    let cache = run.engine.kernel().cache.borrow();
    let orders: Vec<OrderAny> = cache
        .orders(None, Some(&run.instrument_id), None, None, None)
        .iter()
        .map(|o| (*o).clone())
        .collect();
    let (mut primary, children): (Vec<_>, Vec<_>) = orders.into_iter().partition(|o| o.is_primary());
    assert_eq!(primary.len(), 1, "exactly one envelope");
    (primary.remove(0), children)
}

fn submitted(order: &OrderAny) -> bool {
    order.events().iter().any(|e| matches!(e, OrderEventAny::Submitted(_)))
}

#[test]
fn market_parent_completes_in_slices_with_target_preserved() {
    let run = run(
        (Envelope::Market, "0.100", vec![("xi_slice_qty", "0.030")], None),
        "1000.00", "1000.00", 6,
    );
    let (primary, children) = split(&run);

    let reports = run.reports.borrow();
    let report = &reports[&primary.client_order_id()];
    assert_eq!(report.state, ParentState::Completed);
    assert_eq!((report.target, report.filled, report.children), (100, 100, 4));

    // Envelope keeps the original target, is never sent to the venue, closes locally.
    assert_eq!(primary.quantity(), Quantity::from("0.100"));
    assert!(!submitted(&primary));
    assert_eq!(primary.status(), OrderStatus::Canceled);

    let mut sizes: Vec<String> = children.iter().map(|c| c.quantity().to_string()).collect();
    sizes.sort();
    assert_eq!(sizes, ["0.010", "0.030", "0.030", "0.030"]);
    assert!(children.iter().all(|c| c.status() == OrderStatus::Filled));
    assert!(children.iter().all(|c| c.exec_spawn_id() == Some(primary.client_order_id())));
    assert!(children.iter().all(|c| c.strategy_id() == primary.strategy_id()));

    // Native position accounting sees exactly the parent target, attributed to the strategy.
    let cache = run.engine.kernel().cache.borrow();
    let positions = cache.positions_open(None, Some(&run.instrument_id), None, None, None);
    assert_eq!(positions.len(), 1);
    assert_eq!(positions[0].quantity, Quantity::from("0.100"));
    assert_eq!(positions[0].strategy_id, primary.strategy_id());
}

#[test]
fn cancelling_limit_parent_cancels_resting_child_and_drains() {
    let run = run(
        (Envelope::Limit("990.00"), "0.100", vec![("xi_slice_qty", "0.040")], Some(3)),
        "999.00", "1000.00", 5,
    );
    let (primary, children) = split(&run);

    let reports = run.reports.borrow();
    let report = &reports[&primary.client_order_id()];
    assert_eq!(report.state, ParentState::Cancelled);
    assert_eq!((report.filled, report.children), (0, 1));

    assert_eq!(children.len(), 1, "one working child at a time, none after cancel");
    assert_eq!(children[0].status(), OrderStatus::Canceled);
    assert_eq!(children[0].price(), Some(Price::from("990.00")));
    assert_eq!(primary.status(), OrderStatus::Canceled);
    assert!(!submitted(&primary));

    let cache = run.engine.kernel().cache.borrow();
    assert!(cache.positions(None, Some(&run.instrument_id), None, None, None).is_empty());
    assert!(cache.orders_open(None, Some(&run.instrument_id), None, None, None).is_empty());
}

#[test]
fn inexact_slice_is_denied_without_children() {
    let run = run(
        (Envelope::Market, "0.100", vec![("xi_slice_qty", "0.0305")], None),
        "1000.00", "1000.00", 3,
    );
    let (primary, children) = split(&run);
    assert_eq!(primary.status(), OrderStatus::Denied);
    assert!(children.is_empty());
    assert!(run.reports.borrow().is_empty());
}
