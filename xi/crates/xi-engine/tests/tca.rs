//! Cost analysis on hand-calculated fixtures and random markets (M7 EC-001).

use std::fmt::Debug;

use indexmap::IndexMap;
use nautilus_backtest::{
    config::{BacktestEngineConfig, SimulatedVenueConfig},
    engine::BacktestEngine,
};
use nautilus_common::actor::DataActor;
use nautilus_core::{DurationNanos, UUID4};
use nautilus_execution::models::{
    fee::{FeeModelAny, MakerTakerFeeModel},
    latency::{LatencyModelAny, StaticLatencyModel},
};
use nautilus_trading::{ExecutionAlgorithmConfig, Strategy, StrategyConfig, StrategyCore, nautilus_strategy};
use rust_decimal::Decimal;
use ustr::Ustr;
use xi_engine::{
    parent::{ChildIntent, ParentState},
    parent_algorithm::XiParentAlgorithm,
    tca::{Costs, DecisionSource, ExecutionReport, MarketData, Options, analyse, analyse_all, summarise, summarise_intents},
};
use xi_model::{
    data::{Data, QuoteTick, TradeTick},
    enums::{AccountType, AggressorSide, BookType, OmsType, OrderSide},
    events::{OrderEventAny, OrderFillVoided},
    identifiers::{ClientOrderId, ExecAlgorithmId, InstrumentId, StrategyId, Symbol, TradeId, Venue},
    instruments::{CryptoPerpetual, InstrumentAny},
    orders::{Order, OrderAny},
    types::{Currency, Money, Price, Quantity},
};

const MS: u64 = 1_000_000;
const ID: &str = "ETHUSDT-PERP.BINANCE";

fn d(value: &str) -> Decimal {
    Decimal::from_str_exact(value).unwrap()
}

fn instrument() -> InstrumentAny {
    instrument_in("USDT")
}

fn instrument_in(quote: &str) -> InstrumentAny {
    InstrumentAny::CryptoPerpetual(
        CryptoPerpetual::builder()
            .instrument_id(InstrumentId::from(ID))
            .raw_symbol(Symbol::from("ETHUSDT"))
            .base_currency(Currency::from("ETH"))
            .quote_currency(Currency::from(quote))
            .settlement_currency(Currency::from(quote))
            .is_inverse(false)
            .price_precision(2)
            .size_precision(3)
            .price_increment(Price::from("0.01"))
            .size_increment(Quantity::from("0.001"))
            .margin_init(Decimal::ONE)
            .margin_maint(Decimal::new(35, 2))
            .ts_event(0.into())
            .ts_init(0.into())
            .build()
            .unwrap(),
    )
}

fn quote(ms: u64, bid: &str, ask: &str) -> QuoteTick {
    let (at, size) = ((ms * MS).into(), Quantity::from("50.000"));
    QuoteTick::new(InstrumentId::from(ID), Price::from(bid), Price::from(ask), size, size, at, at)
}

fn trade(ms: u64, price: &str, size: &str) -> TradeTick {
    let at = (ms * MS).into();
    TradeTick::new(InstrumentId::from(ID), Price::from(price), Quantity::from(size), AggressorSide::Buy,
        TradeId::new(format!("T{ms}")), at, at)
}

struct Submitter {
    core: StrategyCore,
    side: OrderSide,
    quantity: String,
    params: Vec<(String, String)>,
    cancel_at_ms: Option<u64>,
    primary: Option<ClientOrderId>,
}

nautilus_strategy!(Submitter);

impl Debug for Submitter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Submitter")
    }
}

impl DataActor for Submitter {
    fn on_start(&mut self) -> anyhow::Result<()> {
        self.subscribe_quotes(InstrumentId::from(ID), None, None);
        Ok(())
    }

    /// Submit on the first quote; cancel on the first quote at or after `cancel_at_ms`.
    fn on_quote(&mut self, quote: &QuoteTick) -> anyhow::Result<()> {
        if self.primary.is_none() {
            let params: IndexMap<Ustr, Ustr> =
                self.params.iter().map(|(k, v)| (Ustr::from(k), Ustr::from(v))).collect();
            let order = self.order().market(InstrumentId::from(ID), self.side, Quantity::from(self.quantity.as_str()),
                None, None, None, Some(ExecAlgorithmId::from("XI-PARENT")), Some(params), None, None);
            self.primary = Some(order.client_order_id());
            self.submit_order(order, None, None, None)?;
        }
        if self.cancel_at_ms.is_some_and(|at| quote.ts_event.as_u64() >= at * MS) {
            self.cancel_at_ms = None;
            self.cancel_order(self.primary.unwrap(), None, None)?;
        }
        Ok(())
    }
}

struct Case<'a> {
    side: OrderSide,
    quantity: &'a str,
    params: &'a [(&'a str, &'a str)],
    cancel_at_ms: Option<u64>,
    latency_ms: u64,
    quotes: Vec<QuoteTick>,
    trades: Vec<TradeTick>,
}

/// Fees: 0.01% maker, 0.05% taker.
fn run(case: &Case) -> Vec<OrderAny> {
    let mut engine = BacktestEngine::new(BacktestEngineConfig { bypass_logging: true, ..Default::default() }).unwrap();
    let ns = DurationNanos::new;
    let latency = (case.latency_ms > 0).then(|| LatencyModelAny::Static(
        StaticLatencyModel::new(ns(case.latency_ms * MS), ns(0), ns(0), ns(0))));
    engine.add_venue(
        SimulatedVenueConfig::builder()
            .venue(Venue::from("BINANCE"))
            .oms_type(OmsType::Netting)
            .account_type(AccountType::Margin)
            .book_type(BookType::L1_MBP)
            .starting_balances(vec![Money::from("1_000_000 USDT")])
            .fee_model(FeeModelAny::MakerTaker(MakerTakerFeeModel::new(d("0.0001"), d("0.0005"))).into())
            .maybe_latency_model(latency.map(Into::into))
            .build()
            .unwrap(),
    ).unwrap();
    engine.add_instrument(&instrument()).unwrap();
    engine.add_exec_algorithm(XiParentAlgorithm::new(ExecutionAlgorithmConfig {
        exec_algorithm_id: Some(ExecAlgorithmId::from("XI-PARENT")),
        ..Default::default()
    })).unwrap();
    engine.add_strategy(Submitter {
        core: StrategyCore::new(StrategyConfig {
            strategy_id: Some(StrategyId::from("XI-TCA-001")),
            order_id_tag: Some("001".to_string()),
            ..Default::default()
        }),
        side: case.side,
        quantity: case.quantity.to_owned(),
        params: case.params.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
        cancel_at_ms: case.cancel_at_ms,
        primary: None,
    }).unwrap();
    let data = case.quotes.iter().map(|q| Data::Quote(*q)).chain(case.trades.iter().map(|t| Data::Trade(*t))).collect();
    engine.add_data(data, None, true, true).unwrap();
    engine.run(None, None, None, false).unwrap();
    let cache = engine.kernel().cache.borrow();
    cache.orders(None, None, None, None, None).iter().map(|o| (*o).clone()).collect()
}

fn market(case: &Case) -> MarketData {
    MarketData::new(case.quotes.iter().copied(), case.trades.iter().copied())
}

fn report(case: &Case, orders: &[OrderAny], options: &Options) -> ExecutionReport {
    let mut reports = analyse_all(orders, &[instrument()], &market(case), options).unwrap();
    assert_eq!(reports.len(), 1);
    reports.remove(0)
}

const TWO_SECONDS: Options = Options { decision_prices: std::collections::BTreeMap::new(), markout_ns: 2_000 * MS };

/// Buy 0.200 in two market slices. Submitted at 1 s for a start at 10 s.
///
/// | time | bid / ask | event |
/// |---|---|---|
/// | 1 s | 99.99 / 100.01 | submitted, mid 100.00 |
/// | 10.5 s | 101.00 / 101.04 | first quote after the start, mid 101.02 |
/// | 11 s | | child 1 buys 0.100 at 101.04 |
/// | 11.5 s | 101.10 / 101.16 | mid 101.13 |
/// | 12 s | | child 2 buys 0.100 at 101.16 |
/// | 14 s | 101.50 / 101.52 | mid 101.51 |
fn gated_buy<'a>() -> Case<'a> {
    Case {
        side: OrderSide::Buy,
        quantity: "0.200",
        params: &[("xi_slice_qty", "0.100"), ("xi_start_at_ns", "10000000000")],
        cancel_at_ms: None,
        latency_ms: 0,
        quotes: vec![quote(1000, "99.99", "100.01"), quote(10_500, "101.00", "101.04"),
            quote(11_500, "101.10", "101.16"), quote(14_000, "101.50", "101.52")],
        // Only the middle two are within the execution, 10 s to 12 s. The simulated venue
        // moves its book to a printed trade, so each comes just before a quote.
        trades: vec![trade(9000, "90.00", "5.000"), trade(10_400, "101.00", "3.000"),
            trade(11_400, "101.20", "1.000"), trade(13_000, "110.00", "5.000")],
    }
}

#[test]
fn a_taker_parent_matches_hand_calculation() {
    let case = gated_buy();
    let orders = run(&case);
    let r = report(&case, &orders, &TWO_SECONDS);
    assert_eq!((r.submitted_ns, r.start_ns, r.end_ns), (1000 * MS, 10_000 * MS, 12_000 * MS));
    assert_eq!((r.decision_price, r.decision_source, r.arrival_price), (d("100"), DecisionSource::Quote, Some(d("101.02"))));
    assert_eq!((r.state, r.policy.as_str(), r.filled), (ParentState::Completed, "slice", d("0.2")));
    assert_eq!(r.average_price, Some(d("101.10")));
    assert_eq!(r.costs, Costs {
        delay: d("0.204"),      // 0.2 x (101.02 - 100.00)
        timing: d("0.011"),     // 0.1 x (101.13 - 101.02)
        spread: d("0.005"),     // 0.1 x 0.02 + 0.1 x 0.03
        slippage: d("0"),
        fees: d("0.01011"),     // 0.05% of 20.22
        opportunity: d("0"),
    });
    assert_eq!(r.costs.total(), d("0.23011"));
    assert_eq!(r.shortfall_bps(), Some(d("115.055")));       // of 0.2 x 100
    // Market: (3 x 101.00 + 1 x 101.20) / 4 = 101.05, so 0.05 worse.
    assert_eq!((r.market_volume, r.market_vwap), (d("4"), Some(d("101.05"))));
    assert_eq!(r.vwap_slippage_bps().unwrap().round_dp(4), d("4.9480"));
    assert_eq!(r.participation(), Some(d("0.05")));
    assert_eq!(r.children.iter().map(|c| c.value).collect::<Vec<_>>(), [d("10.104"), d("10.116")]);
    // Two seconds after each fill the mid is 101.13 and 101.51: the buys gained.
    assert_eq!(r.children[0].markout, Some(d("-0.009")));
    assert_eq!(r.children[1].markout, Some(d("-0.035")));
    // No data one minute later, so no default markout.
    assert!(report(&case, &orders, &Options::default()).children.iter().all(|c| c.markout.is_none()));

    let supplied = Options { decision_prices: [(r.parent_id, d("99"))].into(), ..TWO_SECONDS };
    let other = report(&case, &orders, &supplied);
    assert_eq!((other.decision_source, other.costs.delay), (DecisionSource::Supplied, d("0.404")));

    let header = ExecutionReport::csv_header().split(',').count();
    let row = r.csv_row();
    assert_eq!(row.split(',').count(), header);
    assert!(row.contains(",0.204,0.011,0.005,0,0.01011,0,0.23011,115.055,"), "{row}");
}

/// Sell 0.200 passively and cancel half way: one child rests and fills, the rest is missed.
///
/// Rests 0.100 at the ask 100.02 (mid 100.01); the bid reaches 100.02 at 2.5 s. The parent
/// is cancelled at 4 s when the mid is 99.50.
#[test]
fn a_resting_sell_that_ends_short_matches_hand_calculation() {
    let case = Case {
        side: OrderSide::Sell,
        quantity: "0.200",
        params: &[("xi_policy", "twap"), ("xi_horizon_secs", "20"), ("xi_slices", "2"), ("xi_urgency", "passive")],
        cancel_at_ms: Some(4000),
        latency_ms: 0,
        quotes: vec![quote(1000, "100.00", "100.02"), quote(2500, "100.02", "100.04"),
            quote(4000, "99.49", "99.51"), quote(8000, "99.49", "99.51")],
        trades: vec![],
    };
    let r = report(&case, &run(&case), &TWO_SECONDS);
    assert_eq!((r.state, r.filled, r.average_price), (ParentState::Cancelled, d("0.1"), Some(d("100.02"))));
    assert_eq!(r.children[0].intent, ChildIntent::Make);
    assert_eq!(r.costs, Costs {
        delay: d("0"),
        timing: d("0"),
        spread: d("-0.001"),        // earned: 0.1 x (100.01 - 100.02)
        slippage: d("0"),
        fees: d("0.0010002"),       // 0.01% of 10.002
        opportunity: d("0.051"),    // 0.1 missed x (100.01 - 99.50)
    });
    // Two seconds after the fill the mid is 99.50: selling at 100.02 gained 0.052.
    assert_eq!(r.children[0].markout, Some(d("-0.052")));
    assert_eq!((r.market_vwap, r.vwap_slippage_bps(), r.participation()), (None, None, None));

    let intents = summarise_intents(&[r]).unwrap();
    let make = &intents["make"];
    assert_eq!((make.children, make.sent, make.filled), (1, d("10.001"), d("10.001")));
}

#[test]
fn latency_shows_up_as_slippage() {
    let mut case = gated_buy();
    case.latency_ms = 700;
    let orders = run(&case);
    let r = report(&case, &orders, &TWO_SECONDS);
    let first = &r.children[0];
    // Decided on the ask 101.04 but filled after the market moved to 101.16.
    assert_eq!((first.decision_mid, first.value), (d("101.02"), d("10.116")));
    assert_eq!((first.costs.spread, first.costs.slippage), (d("0.002"), d("0.012")));
}

#[test]
fn a_parent_that_never_started_costs_only_the_missed_move() {
    let mut case = gated_buy();
    case.params = &[("xi_slice_qty", "0.100"), ("xi_start_at_ns", "13000000000")];
    case.cancel_at_ms = Some(11_500);
    let r = report(&case, &run(&case), &TWO_SECONDS);
    assert_eq!((r.filled, r.arrival_price, r.average_price, r.children.len()), (d("0"), None, None, 0));
    // The end is the cancel, but never before the start: mid 101.13 at 13 s.
    assert_eq!(r.costs, Costs { opportunity: d("0.226"), ..Default::default() });
}

/// A later bust removes the fill and its fee, and does not extend the execution.
#[test]
fn a_voided_fill_is_not_charged() {
    let case = gated_buy();
    let orders = run(&case);
    let before = report(&case, &orders, &TWO_SECONDS);
    let (envelope, mut children): (Vec<OrderAny>, Vec<OrderAny>) = orders.into_iter().partition(|o| o.is_primary());
    children.sort_by_key(|c| c.ts_init());
    let last = children.last_mut().unwrap();
    let fill = last.events().into_iter().find_map(|e| match e {
        OrderEventAny::Filled(f) => Some(f.clone()),
        _ => None,
    }).unwrap();
    let at = (60_000 * MS).into();
    let void = OrderFillVoided::new(
        fill.trader_id, fill.strategy_id, fill.instrument_id, fill.client_order_id,
        fill.venue_order_id, fill.account_id, Ustr::from("BUST-1"), fill.trade_id,
        fill.last_qty, fill.commission, fill.order_side, fill.order_type, fill.last_px,
        fill.currency, fill.liquidity_side, fill.position_id, None, None, UUID4::new(), at, at, false, false,
    );
    last.apply(OrderEventAny::FillVoided(void)).unwrap();

    let r = analyse(&envelope[0], &children, &instrument(), &market(&case), &TWO_SECONDS).unwrap();
    assert_eq!((r.filled, r.end_ns), (d("0.1"), before.end_ns));
    assert_eq!(r.costs.fees, d("0.005052"));
    assert_eq!(r.children[1].costs, Costs::default());
    assert_eq!(r.children[1].markout, None);
    // The 0.100 no longer held is missed quantity: 101.13 - 100.00.
    assert_eq!(r.costs.opportunity, d("0.113"));
}

#[test]
fn missing_data_is_an_error_not_a_guess() {
    let case = gated_buy();
    let orders = run(&case);
    let analyse = |market: &MarketData, instruments: &[InstrumentAny]|
        analyse_all(&orders, instruments, market, &TWO_SECONDS);
    let empty = MarketData::default();
    assert!(analyse(&empty, &[instrument()]).unwrap_err().to_string().contains("decision"));
    assert!(analyse(&market(&case), &[]).unwrap_err().to_string().contains("not supplied"));
    // Without its children the envelope no longer explains how it ended.
    let alone: Vec<OrderAny> = orders.iter().filter(|o| !o.is_primary()).cloned().collect();
    assert!(analyse_all(&alone, &[instrument()], &market(&case), &TWO_SECONDS).unwrap().is_empty());
    // Fees were charged in USDT, not in this instrument's quote currency.
    let error = analyse(&market(&case), &[instrument_in("BTC")]).unwrap_err().to_string();
    assert!(error.contains("commission in USDT"), "{error}");
}

#[test]
fn an_open_parent_is_refused() {
    let mut case = gated_buy();
    // The data ends long before the horizon.
    case.params = &[("xi_policy", "twap"), ("xi_horizon_secs", "600"), ("xi_slices", "2"), ("xi_urgency", "aggressive")];
    let error = analyse_all(&run(&case), &[instrument()], &market(&case), &TWO_SECONDS).unwrap_err().to_string();
    assert!(error.contains("still open"), "{error}");
}

/// Seeded markets, both sides, every policy and urgency, with and without latency and a
/// cancel: the parts equal a total computed independently from the native orders.
#[test]
fn parts_always_add_up_to_the_independent_total() {
    let policies: [&[(&str, &str)]; 5] = [
        &[("xi_slice_qty", "0.150")],
        &[("xi_policy", "twap"), ("xi_horizon_secs", "20"), ("xi_slices", "7")],
        &[("xi_policy", "vwap"), ("xi_horizon_secs", "20"), ("xi_volume_curve", "4,1,1,3")],
        &[("xi_policy", "pov"), ("xi_participation_bps", "1000"), ("xi_max_behind_qty", "0.050")],
        &[("xi_policy", "adaptive"), ("xi_horizon_secs", "20"), ("xi_slices", "10"), ("xi_opportunity_qty", "1.000")],
    ];
    let mut reports = Vec::new();
    let mut state = 7u64;
    let mut next = |bound: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) % bound
    };
    for round in 0..60 {
        let policy = policies[round % 5];
        let mut params = policy.to_vec();
        if round % 5 != 0 {
            params.push(("xi_urgency", ["passive", "neutral", "aggressive"][next(3) as usize]));
        }
        let mut bid = 100_000i64;
        let (mut quotes, mut trades) = (Vec::new(), Vec::new());
        for second in 1..=40u64 {
            bid += next(9) as i64 - 4;
            let cents = |v: i64| Decimal::new(v, 2).to_string();
            let ask = bid + 1 + next(4) as i64;
            quotes.push(quote(second * 1000, &cents(bid), &cents(ask)));
            trades.push(trade(second * 1000 + 500, &cents(ask), "0.900"));
        }
        let case = Case {
            side: if next(2) == 0 { OrderSide::Buy } else { OrderSide::Sell },
            quantity: "1.000",
            params: &params,
            cancel_at_ms: (next(3) == 0).then_some(9000),
            latency_ms: [0, 300, 700][next(3) as usize],
            quotes,
            trades,
        };
        let orders = run(&case);
        let r = report(&case, &orders, &TWO_SECONDS);

        let (mut paid, mut filled, mut fees) = (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO);
        for order in orders.iter().filter(|o| !o.is_primary()) {
            filled += order.filled_qty().as_decimal();
            paid += order.avg_px().map_or(Decimal::ZERO, |px| px * order.filled_qty().as_decimal());
            fees += order.commissions().values().map(|m| m.as_decimal()).sum::<Decimal>();
        }
        let sign = if case.side == OrderSide::Buy { Decimal::ONE } else { -Decimal::ONE };
        let first = (case.quotes[0].bid_price.as_decimal() + case.quotes[0].ask_price.as_decimal()) / Decimal::TWO;
        let end = case.quotes.iter().rfind(|q| q.ts_event.as_u64() <= r.end_ns).unwrap();
        let end = (end.bid_price.as_decimal() + end.ask_price.as_decimal()) / Decimal::TWO;
        let expected = sign * (paid - filled * first) + fees + sign * (Decimal::ONE - filled) * (end - first);
        assert_eq!(r.filled, filled);
        assert_eq!(r.costs.fees, fees);
        assert!((r.costs.total() - expected).abs() < d("0.000000000001"), "round {round}: {} {expected}", r.costs.total());

        let mut sum = Costs { opportunity: r.costs.opportunity, ..Default::default() };
        r.children.iter().for_each(|c| sum += c.costs);
        assert_eq!(sum, r.costs, "children do not add up to the parent");
        assert_eq!(r, report(&case, &run(&case), &TWO_SECONDS), "not reproducible");
        reports.push(r);
    }

    let by_policy = summarise(&reports, |r| r.policy.clone()).unwrap();
    assert_eq!(by_policy.len(), 5);
    let total: Decimal = reports.iter().map(|r| r.costs.total()).sum();
    assert_eq!(by_policy.values().map(|s| s.costs.total()).sum::<Decimal>(), total);
    assert_eq!(by_policy.values().map(|s| s.parents).sum::<usize>(), 60);
    let intents = summarise_intents(&reports).unwrap();
    println!("{:?}", intents.iter().map(|(k, v)| (*k, v.children)).collect::<Vec<_>>());
    println!("incomplete {}", by_policy.values().map(|s| s.incomplete).sum::<usize>());
    assert!(["make", "take", "reprice", "finishup"].iter().all(|i| intents[i].children > 0));
    assert!(by_policy.values().map(|s| s.incomplete).sum::<usize>() > 0);
    assert!(reports.iter().any(|r| !r.costs.slippage.is_zero()));
}
