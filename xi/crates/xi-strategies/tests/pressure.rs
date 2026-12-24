//! The signals inside a running strategy equal the same signals over recorded data (M8).

use std::{cell::RefCell, rc::Rc, time::Duration};

use nautilus_backtest::{config::{BacktestEngineConfig, SimulatedVenueConfig}, engine::BacktestEngine};
use nautilus_common::msgbus::{self, ShareableMessageHandler};
use nautilus_core::DurationNanos;
use nautilus_execution::models::{fee::{FeeModelAny, MakerTakerFeeModel}, latency::{LatencyModelAny, StaticLatencyModel}};
use nautilus_trading::ExecutionAlgorithmConfig;
use rust_decimal::Decimal;
use xi_engine::{
    microstructure::{Config, Microstructure, Snapshot, bps},
    parent_algorithm::XiParentAlgorithm,
};
use xi_model::{
    data::{Data, HasTsInit, QuoteTick, TradeTick},
    enums::{AccountType, AggressorSide, BookType, OmsType, OrderSide},
    identifiers::{ExecAlgorithmId, InstrumentId, StrategyId, TradeId},
    orders::{Order, OrderAny},
    types::{Currency, Money, Price, Quantity},
};
use xi_strategies::{backtest::us_equity, pressure::{PressureConfig, PressureStrategy, snapshot_topic}};

const SEC: u64 = 1_000_000_000;
const MS: u64 = 1_000_000;
const LATENCY_MS: u64 = 40;

fn config() -> PressureConfig {
    PressureConfig {
        strategy_id: StrategyId::from("XI-PRESSURE-001"),
        algorithm_id: ExecAlgorithmId::from("XI-PARENT"),
        instrument_id: InstrumentId::from("TQQQ.NASDAQ"),
        quantity: Quantity::from("100"),
        signals: Config { window_ns: 5 * SEC, bucket_ns: 2 * SEC, buckets: 10, impact_ns: SEC },
        check_every: Duration::from_secs(1),
        enter_bps: 2_000,
        exit_bps: -2_000,
        max_quote_age: Duration::from_secs(2),
        execution: [("xi_policy", "pressure"), ("xi_horizon_secs", "4"), ("xi_slices", "4"), ("xi_signal_secs", "2"),
            ("xi_urgency", "aggressive")].map(|(k, v)| (k.to_owned(), v.to_owned())).to_vec(),
    }
}

/// Seeded market at irregular times. Buyers dominate for 20 seconds, then sellers.
fn market(id: InstrumentId, seconds: u64) -> Vec<Data> {
    let mut state = 11u64;
    let mut next = |bound: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) % bound
    };
    let (mut at, mut bid, mut i) = (SEC, 5_000i64, 0);
    let mut data = Vec::new();
    while at < seconds * SEC {
        at += 20 * MS + next(400) * MS + next(1_000);
        i += 1;
        let buyers = (at / (20 * SEC)).is_multiple_of(2);
        let ask = bid + 1 + next(3) as i64;
        let cents = |v| Price::from_decimal_dp(Decimal::new(v, 2), 2).unwrap();
        if next(2) == 0 {
            bid += next(3) as i64 - i64::from(!buyers);
            let (heavy, light) = (Quantity::from(600 + next(900)), Quantity::from(100 + next(400)));
            let (bids, asks) = if buyers { (heavy, light) } else { (light, heavy) };
            data.push(Data::Quote(QuoteTick::new(id, cents(bid), cents(bid + 2), bids, asks, at.into(), at.into())));
        } else {
            let buy = next(10) < if buyers { 9 } else { 1 };
            let (price, side) = if buy { (ask, AggressorSide::Buy) } else { (bid, AggressorSide::Sell) };
            data.push(Data::Trade(TradeTick::new(id, cents(price), Quantity::from(1 + next(200)), side,
                TradeId::new(format!("T{i}")), at.into(), at.into())));
        }
    }
    data
}

fn run(config: &PressureConfig, data: &[Data]) -> (Vec<Snapshot>, Vec<OrderAny>) {
    let mut engine = BacktestEngine::new(BacktestEngineConfig { bypass_logging: true, ..Default::default() }).unwrap();
    let zero = DurationNanos::new(0);
    let latency = LatencyModelAny::Static(StaticLatencyModel::new(DurationNanos::new(LATENCY_MS * MS), zero, zero, zero));
    engine.add_venue(
        SimulatedVenueConfig::builder()
            .venue(config.instrument_id.venue)
            .oms_type(OmsType::Netting)
            .account_type(AccountType::Cash)
            .book_type(BookType::L1_MBP)
            .starting_balances(vec![Money::from_decimal(Decimal::from(1_000_000), Currency::USD()).unwrap()])
            .fee_model(FeeModelAny::MakerTaker(MakerTakerFeeModel::zero()).into())
            .latency_model(latency.into())
            .build().unwrap(),
    ).unwrap();
    engine.add_instrument(&us_equity(config.instrument_id)).unwrap();
    let seen: Rc<RefCell<Vec<Snapshot>>> = Rc::default();
    let sink = Rc::clone(&seen);
    msgbus::subscribe_any(snapshot_topic(config.strategy_id).as_str().into(),
        ShareableMessageHandler::from_typed(move |s: &Snapshot| sink.borrow_mut().push(s.clone())), None);
    engine.add_exec_algorithm(XiParentAlgorithm::new(ExecutionAlgorithmConfig {
        exec_algorithm_id: Some(config.algorithm_id), ..Default::default()
    })).unwrap();
    engine.add_strategy(PressureStrategy::new(config.clone()).unwrap()).unwrap();
    engine.add_data(data.to_vec(), None, true, true).unwrap();
    engine.run(None, None, None, false).unwrap();
    let orders = engine.kernel().cache.borrow().orders(None, None, None, None, None).iter().map(|o| (*o).clone()).collect();
    (seen.take(), orders)
}

#[test]
fn live_signals_equal_recorded_ones_and_drive_trades() {
    let config = config();
    let data = market(config.instrument_id, 85);
    let (seen, orders) = run(&config, &data);
    assert!(seen.len() > 75, "{}", seen.len());

    // Each check is reproduced from only the data that had arrived by then.
    for live in &seen {
        let mut replayed = Microstructure::new(config.instrument_id, config.signals).unwrap();
        for item in data.iter().take_while(|d| d.ts_init().as_u64() <= live.at_ns) {
            assert!(replayed.on_data(item));
        }
        assert_eq!(replayed.snapshot(live.at_ns).unwrap(), *live);
    }

    let mut envelopes: Vec<_> = orders.iter().filter(|o| o.is_primary()).collect();
    envelopes.sort_by_key(|o| o.ts_init());
    let sides: Vec<_> = envelopes.iter().map(|o| o.order_side()).collect();
    assert!(sides.len() >= 3, "too few trades to judge: {sides:?}");
    assert!(sides.iter().enumerate().all(|(i, s)| *s == [OrderSide::Buy, OrderSide::Sell][i % 2]), "{sides:?}");
    for envelope in &envelopes {
        let cause = seen.iter().find(|s| s.at_ns == envelope.ts_init().as_u64()).expect("sent at a check");
        let traded = bps(cause.traded.imbalance().unwrap());
        assert!(cause.warm);
        match envelope.order_side() {
            OrderSide::Buy => assert!(traded >= config.enter_bps && bps(cause.touch.unwrap().imbalance()) >= config.enter_bps),
            OrderSide::Sell => assert!(traded <= config.exit_bps),
        }
    }
    // No fill can use the prices the decision was made on.
    let fills: Vec<_> = orders.iter().filter(|o| !o.is_primary() && !o.filled_qty().is_zero()).collect();
    assert!(!fills.is_empty());
    assert!(fills.iter().all(|c| c.ts_last().as_u64() >= c.ts_init().as_u64() + LATENCY_MS * MS));

    let (again, repeated) = run(&config, &data);
    assert_eq!(again, seen);
    let summary = |orders: &[OrderAny]| {
        let mut rows: Vec<_> = orders.iter().map(|o| (o.ts_init(), o.is_primary(), o.quantity(), o.avg_px())).collect();
        rows.sort();
        rows
    };
    assert_eq!(summary(&repeated), summary(&orders));
}

#[test]
fn an_old_quote_or_a_short_history_is_not_traded_on() {
    let config = config();
    // Steady buying pressure, but the quotes stop after half a second.
    let data: Vec<Data> = market(config.instrument_id, 20).into_iter()
        .filter(|d| !matches!(d, Data::Quote(q) if q.ts_init.as_u64() > SEC * 5 / 2)).collect();
    let (seen, orders) = run(&config, &data);
    assert!(seen.iter().any(|s| s.warm && s.touch.is_some()));
    assert!(orders.is_empty());

    let slow = PressureConfig { signals: Config { window_ns: 60 * SEC, ..config.signals }, ..config };
    let (seen, orders) = run(&slow, &market(slow.instrument_id, 20));
    assert!(seen.iter().all(|s| !s.warm));
    assert!(orders.is_empty());
    assert!(PressureStrategy::new(PressureConfig { enter_bps: 0, exit_bps: 0, ..slow }).is_err());
}
