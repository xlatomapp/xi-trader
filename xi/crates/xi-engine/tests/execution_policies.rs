//! End-to-end checks of the child policies on the native backtest venue (M5 EC-001):
//! deterministic comparison, schedule and participation limits, and cancellation.

use std::{cell::RefCell, collections::BTreeMap, fmt::Debug, rc::Rc};

use indexmap::IndexMap;
use nautilus_backtest::{
    config::{BacktestEngineConfig, SimulatedVenueConfig},
    engine::BacktestEngine,
};
use nautilus_common::{
    actor::DataActor,
    msgbus::{self, MessagingSwitchboard, ShareableMessageHandler},
};
use nautilus_core::{DurationNanos, UUID4, UnixNanos};
use nautilus_execution::models::{
    fee::{FeeModelAny, MakerTakerFeeModel},
    latency::{LatencyModelAny, StaticLatencyModel},
};
use nautilus_trading::{
    ExecutionAlgorithmConfig, Strategy, StrategyConfig, StrategyCore, nautilus_strategy,
};
use rust_decimal::{Decimal, prelude::ToPrimitive};
use ustr::Ustr;
use xi_engine::{
    parent::{ChildIntent, ParentState},
    parent_algorithm::{ParentReport, XiParentAlgorithm, replay_parent, report_topic},
    policy::{ChildPolicy, Decision, Placement, PolicyParams, PolicyView},
};
use xi_model::{
    data::{BookOrder, Data, OrderBookDelta, QuoteTick, TradeTick},
    enums::{AccountType, AggressorSide, BookAction, BookType, LiquiditySide, OmsType, OrderSide, OrderStatus, OrderType},
    events::{OrderCancelRejected, OrderEventAny},
    identifiers::{ExecAlgorithmId, InstrumentId, StrategyId, Symbol, TradeId, Venue},
    instruments::{CryptoPerpetual, Instrument, InstrumentAny},
    orders::{Order, OrderAny},
    types::{Currency, Money, Price, Quantity},
};

const ALGO: &str = "XI-PARENT";
const STRATEGY: &str = "XI-POLICY-STRAT-001";
const SEC: u64 = 1_000_000_000;
type Params = &'static [(&'static str, &'static str)];

const TWAP: Params = &[("xi_policy", "twap"), ("xi_horizon_secs", "20"), ("xi_slices", "10")];
const VWAP: Params =
    &[("xi_policy", "vwap"), ("xi_horizon_secs", "20"), ("xi_volume_curve", "4,3,2,1,1,1,1,2,3,4")];
const POV: Params =
    &[("xi_policy", "pov"), ("xi_participation_bps", "1000"), ("xi_max_behind_qty", "0.050")];
const ADAPTIVE: Params = &[("xi_policy", "adaptive"), ("xi_horizon_secs", "20"), ("xi_slices", "10"),
    ("xi_opportunity_qty", "3.000"), ("xi_max_ahead_bps", "2000")];
/// Every trade in these markets is a buy, so any excess size on the bid sets off a buyer.
const PRESSURE: Params = &[("xi_policy", "pressure"), ("xi_horizon_secs", "20"), ("xi_slices", "10"),
    ("xi_signal_secs", "3"), ("xi_signal_bps", "1"), ("xi_max_ahead_bps", "2000")];
const POLICIES: [(&str, Params); 5] =
    [("twap", TWAP), ("vwap", VWAP), ("pov", POV), ("adaptive", ADAPTIVE), ("pressure", PRESSURE)];

#[derive(Clone)]
struct ParentSpec {
    side: OrderSide,
    limit: Option<&'static str>,
    quantity: &'static str,
    params: Vec<(&'static str, &'static str)>,
}

fn buy(params: Params) -> ParentSpec {
    ParentSpec { side: OrderSide::Buy, limit: None, quantity: "1.000", params: params.to_vec() }
}

impl ParentSpec {
    fn with(mut self, key: &'static str, value: &'static str) -> Self {
        self.params.retain(|(k, _)| *k != key);
        self.params.push((key, value));
        self
    }
}

struct Submitter {
    core: StrategyCore,
    instrument_id: InstrumentId,
    order: ParentSpec,
    cancel_on_quote: Option<usize>,
    /// Report the pending cancel of the working child as rejected on this quote.
    reject_cancel_on_quote: Option<usize>,
    quotes: usize,
    primary: Option<xi_model::identifiers::ClientOrderId>,
}

nautilus_strategy!(Submitter);

impl Debug for Submitter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Submitter").finish()
    }
}

impl DataActor for Submitter {
    fn on_start(&mut self) -> anyhow::Result<()> {
        self.subscribe_quotes(self.instrument_id, None, None);
        Ok(())
    }

    fn on_quote(&mut self, _quote: &QuoteTick) -> anyhow::Result<()> {
        self.quotes += 1;
        if self.quotes == 1 {
            let o = self.order.clone();
            let params: IndexMap<Ustr, Ustr> =
                o.params.iter().map(|(k, v)| (Ustr::from(k), Ustr::from(v))).collect();
            let (id, qty, algo) = (self.instrument_id, Quantity::from(o.quantity), Some(ExecAlgorithmId::from(ALGO)));
            let order = match o.limit {
                None => self.order().market(id, o.side, qty, None, None, None, algo, Some(params), None, None),
                Some(px) => self.order().limit(id, o.side, qty, Price::from(px), None, None, None, None, None,
                    None, None, None, algo, Some(params), None, None),
            };
            self.primary = Some(order.client_order_id());
            self.submit_order(order, None, None, None)?;
        }
        if Some(self.quotes) == self.cancel_on_quote
            && let Some(primary) = self.primary
        {
            self.cancel_order(primary, None, None)?;
        }
        if Some(self.quotes) == self.reject_cancel_on_quote {
            let child = self.cache().orders(None, Some(&self.instrument_id), None, None, None).iter()
                .find(|o| o.is_pending_cancel()).map(|o| (*o).clone()).expect("a cancel is in flight");
            let now = child.ts_last();
            msgbus::send_order_event(MessagingSwitchboard::exec_engine_process(),
                OrderEventAny::CancelRejected(OrderCancelRejected::new(
                    child.trader_id(), child.strategy_id(), child.instrument_id(), child.client_order_id(),
                    Ustr::from("BUSY"), UUID4::new(), now, now, false, child.venue_order_id(), child.account_id())));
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

/// One second of market: quote on the second, trade half a second later. A zero bid
/// means no data that second.
#[derive(Clone, Copy)]
struct Tick {
    bid: i64,
    ask: i64,
    bid_size: u64,
    ask_size: u64,
    traded: u64,
}

/// Seeded random walk in cents with varying spread, size and volume.
fn random_market(seed: u64, seconds: usize) -> Vec<Tick> {
    let mut state = seed;
    let mut next = |bound: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) % bound
    };
    let mut bid = 100_000i64;
    (0..seconds).map(|_| {
        bid += next(7) as i64 - 3;
        Tick {
            bid,
            ask: bid + 1 + next(4) as i64,
            bid_size: 20 + next(4000),
            ask_size: 20 + next(4000),
            traded: 100 + next(900),
        }
    }).collect()
}

fn flat_market(seconds: usize) -> Vec<Tick> {
    vec![Tick { bid: 100_000, ask: 100_002, bid_size: 1000, ask_size: 1000, traded: 400 }; seconds]
}

struct Run {
    engine: BacktestEngine,
    published: Rc<RefCell<Vec<ParentReport>>>,
}

fn cents(value: i64) -> Price {
    Price::from_decimal_dp(Decimal::new(value, 2), 2).unwrap()
}

fn size(value: u64) -> Quantity {
    Quantity::from_decimal_dp(Decimal::new(value as i64, 3), 3).unwrap()
}

fn atoms(q: Quantity) -> u64 {
    (q.as_decimal() * Decimal::from(1000)).to_u64().unwrap()
}

fn run(order: ParentSpec, market: &[Tick], cancel_on_quote: Option<usize>, latency_ms: u64) -> Run {
    run_rejecting(order, market, cancel_on_quote, latency_ms, None)
}

fn run_rejecting(order: ParentSpec, market: &[Tick], cancel_on_quote: Option<usize>, latency_ms: u64,
                 reject_cancel_on_quote: Option<usize>) -> Run {
    run_with_book(order, market, cancel_on_quote, latency_ms, reject_cancel_on_quote, None)
}

/// With `book`, the venue also trades on it and it is published as order book updates.
fn run_with_book(order: ParentSpec, market: &[Tick], cancel_on_quote: Option<usize>, latency_ms: u64,
                 reject_cancel_on_quote: Option<usize>, book: Option<Vec<Data>>) -> Run {
    let mut engine =
        BacktestEngine::new(BacktestEngineConfig { bypass_logging: true, ..Default::default() }).unwrap();
    let ns = latency_ms * 1_000_000;
    let latency = (latency_ms > 0)
        .then(|| LatencyModelAny::Static(StaticLatencyModel::new(DurationNanos::new(ns), DurationNanos::new(0), DurationNanos::new(0), DurationNanos::new(0))));
    engine
        .add_venue(
            SimulatedVenueConfig::builder()
                .venue(Venue::from("BINANCE"))
                .oms_type(OmsType::Netting)
                .account_type(AccountType::Margin)
                .book_type(if book.is_some() { BookType::L2_MBP } else { BookType::L1_MBP })
                .starting_balances(vec![Money::from("1_000_000 USDT")])
                .fee_model(FeeModelAny::MakerTaker(MakerTakerFeeModel::zero()).into())
                .maybe_latency_model(latency.map(Into::into))
                .build()
                .unwrap(),
        )
        .unwrap();
    let instrument = instrument();
    let id = instrument.id();
    engine.add_instrument(&instrument).unwrap();

    let published: Rc<RefCell<Vec<ParentReport>>> = Rc::default();
    let sink = Rc::clone(&published);
    msgbus::subscribe_any(
        report_topic(StrategyId::from(STRATEGY)).as_str().into(),
        ShareableMessageHandler::from_typed(move |r: &ParentReport| sink.borrow_mut().push(r.clone())),
        None,
    );
    let mut algorithm = XiParentAlgorithm::new(ExecutionAlgorithmConfig {
        exec_algorithm_id: Some(ExecAlgorithmId::from(ALGO)),
        ..Default::default()
    });
    algorithm.register_policy("greedy", |_| Ok(Box::new(Greedy))).unwrap();
    engine.add_exec_algorithm(algorithm).unwrap();
    engine
        .add_strategy(Submitter {
            core: StrategyCore::new(StrategyConfig {
                strategy_id: Some(StrategyId::from(STRATEGY)),
                order_id_tag: Some("001".to_string()),
                ..Default::default()
            }),
            instrument_id: id,
            order,
            cancel_on_quote,
            reject_cancel_on_quote,
            quotes: 0,
            primary: None,
        })
        .unwrap();

    let mut data = book.unwrap_or_default();
    for (i, t) in market.iter().enumerate() {
        if t.bid == 0 { continue; }
        let at = (i as u64 + 1) * SEC;
        data.push(Data::Quote(QuoteTick::new(id, cents(t.bid), cents(t.ask), size(t.bid_size),
            size(t.ask_size), at.into(), at.into())));
        let at = at + SEC / 2;
        // Trades print at the ask: they add volume without filling resting bids.
        data.push(Data::Trade(TradeTick::new(id, cents(t.ask), size(t.traded), AggressorSide::Buy,
            TradeId::new(format!("T{i}")), at.into(), at.into())));
    }
    engine.add_data(data, None, true, true).unwrap();
    engine.run(None, None, None, false).unwrap();
    Run { engine, published }
}

/// A deliberately broken custom policy: it asks for more than the parent has.
#[derive(Debug)]
struct Greedy;

impl ChildPolicy for Greedy {
    fn version(&self) -> u32 { 1 }
    fn due(&self, view: &PolicyView) -> u64 { view.target }
    fn decide(&self, view: &PolicyView) -> Decision {
        let quantity = if view.children == 0 { view.available / 2 } else { view.available + 1 };
        if view.working.is_some() { return Decision::Wait; }
        Decision::Submit { quantity, placement: Placement::Cross, finish: false }
    }
}

/// Comparable outcome of one parent, free of generated identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Outcome {
    state: ParentState,
    filled: u64,
    /// Fill cost against the arrival mid, in half cents x atoms.
    slippage: i64,
    maker: u64,
    taker: u64,
    finished_at: u64,
    /// (submitted at, size, limit price, intent, filled).
    children: Vec<(u64, u64, Option<String>, String, u64)>,
}

fn parent(run: &Run) -> (OrderAny, Vec<OrderAny>) {
    let cache = run.engine.kernel().cache.borrow();
    let orders: Vec<OrderAny> = cache.orders(None, None, None, None, None).iter().map(|o| (*o).clone()).collect();
    let (mut envelope, mut children): (Vec<_>, Vec<_>) = orders.into_iter().partition(|o| o.is_primary());
    assert_eq!(envelope.len(), 1);
    // Generated IDs end in the spawn sequence number.
    children.sort_by_key(|c| c.client_order_id().as_str().rsplit_once("-E").unwrap().1.parse::<u64>().unwrap());
    (envelope.remove(0), children)
}

/// Assert everything that must hold for any policy on any market, and summarise the run.
fn check(run: &Run, market: &[Tick], max_ahead: u64) -> Outcome {
    let (envelope, children) = parent(run);
    let report = run.published.borrow().last().expect("reports published").clone();
    assert_eq!(replay_parent(&envelope, &children).unwrap(), report, "replay diverged from live");
    assert_eq!(envelope.quantity(), Quantity::from("1.000"));

    let filled: u64 = children.iter().map(|c| atoms(c.filled_qty())).sum();
    assert_eq!(report.filled, u128::from(filled));
    assert!(filled <= report.target, "overfilled");
    let cache = run.engine.kernel().cache.borrow();
    let position: Decimal = cache.positions(None, None, None, None, None).iter()
        .map(|p| p.quantity.as_decimal()).sum();
    assert_eq!(position, Decimal::new(filled as i64, 3));
    if report.closed && report.state != ParentState::Draining {
        assert!(cache.orders_open(None, None, None, None, None).is_empty());
    }

    let mut previous_end = 0;
    for child in &children {
        let id = child.client_order_id();
        let decision = &report.decisions[&id];
        let quantity = atoms(child.quantity());
        let sent = child.ts_init().as_u64();
        assert_eq!(decision.at_ns, sent);
        assert!(sent >= previous_end, "one working child at a time");
        previous_end = child.ts_last().as_u64();
        // Never commit beyond the schedule, whatever the market does.
        assert!(decision.filled + quantity <= (decision.due + max_ahead).min(report.target),
            "{id} committed {quantity} at {decision:?}");
        if let (Some(price), Some(limit)) = (child.price(), envelope.price()) {
            match envelope.order_side() {
                OrderSide::Buy => assert!(price <= limit),
                OrderSide::Sell => assert!(price >= limit),
            }
        }
        if let ChildIntent::Reprice { replaces } = &report.intents[&id] {
            let old = children.iter().find(|c| c.client_order_id().as_str() == replaces).unwrap();
            assert_eq!(old.status(), OrderStatus::Canceled);
            assert_ne!(old.price(), child.price());
        }
    }

    let mid2 = market[0].bid + market[0].ask;
    let sign = if envelope.order_side() == OrderSide::Buy { 1 } else { -1 };
    let (mut slippage, mut maker, mut taker, mut finished_at) = (0, 0, 0, 0);
    for fill in children.iter().flat_map(|c| c.events()).filter_map(|e| match e {
        OrderEventAny::Filled(f) => Some(f),
        _ => None,
    }) {
        let quantity = atoms(fill.last_qty);
        let price = (fill.last_px.as_decimal() * Decimal::from(100)).to_i64().unwrap();
        slippage += sign * (2 * price - mid2) * quantity as i64;
        if fill.liquidity_side == LiquiditySide::Maker { maker += quantity } else { taker += quantity }
        finished_at = finished_at.max(fill.ts_event.as_u64());
    }
    Outcome {
        state: report.state,
        filled,
        slippage,
        maker,
        taker,
        finished_at,
        children: children.iter().map(|c| (
            c.ts_init().as_u64(), atoms(c.quantity()), c.price().map(|p| p.to_string()),
            report.intents[&c.client_order_id()].code().to_owned(), atoms(c.filled_qty()),
        )).collect(),
    }
}

fn ahead(name: &str) -> u64 {
    if matches!(name, "adaptive" | "pressure") { 200 } else { 0 }
}

#[test]
fn policies_compare_deterministically_on_one_market() {
    let market = random_market(7, 60);
    let mut outcomes = BTreeMap::new();
    for (name, params) in POLICIES {
        for urgency in ["passive", "neutral", "aggressive"] {
            let order = || buy(params).with("xi_urgency", urgency);
            let outcome = check(&run(order(), &market, None, 0), &market, ahead(name));
            assert_eq!(outcome, check(&run(order(), &market, None, 0), &market, ahead(name)), "{name} not repeatable");
            println!("{name:>8} {urgency:>10}: filled {:>4} maker {:>4} taker {:>4} slippage {:>6.2} c/unit, {:>2} children, done at {:>4.1}s",
                outcome.filled, outcome.maker, outcome.taker,
                outcome.slippage as f64 / 2.0 / outcome.filled.max(1) as f64,
                outcome.children.len(), outcome.finished_at as f64 / SEC as f64);
            outcomes.insert((name, urgency), outcome);
        }
    }
    for name in ["twap", "vwap", "adaptive", "pressure"] {
        for urgency in ["passive", "neutral", "aggressive"] {
            let o = &outcomes[&(name, urgency)];
            assert_eq!((o.state, o.filled), (ParentState::Completed, 1000), "{name} {urgency}");
        }
        if name == "pressure" {
            // It ran ahead at every urgency here, so urgency need not change when it ends.
            continue;
        }
        // Urgency trades certainty for spread: it finishes sooner and rests less.
        let (passive, aggressive) = (&outcomes[&(name, "passive")], &outcomes[&(name, "aggressive")]);
        assert!(aggressive.maker < passive.maker, "{name}");
        assert!(aggressive.finished_at < passive.finished_at, "{name}");
    }
    assert_eq!(outcomes[&("twap", "aggressive")].maker, 0);
    // Different schedules produce genuinely different executions.
    let sizes = |n| outcomes[&(n, "aggressive")].children.iter().map(|c| c.1).collect::<Vec<_>>();
    assert_eq!(sizes("twap"), vec![100; 10]);
    assert_ne!(sizes("twap"), sizes("vwap"));
    assert_ne!(sizes("twap"), sizes("adaptive"));
    assert_ne!(sizes("twap"), sizes("pressure"));
}

#[test]
fn schedules_and_participation_are_followed() {
    let market = flat_market(60);
    let sizes = |params: Params| {
        let r = run(buy(params).with("xi_urgency", "aggressive"), &market, None, 0);
        check(&r, &market, ahead("twap")).children.iter().map(|c| ((c.0 / SEC) - 1, c.1)).collect::<Vec<_>>()
    };
    // Ten two-second buckets, the first at arrival.
    assert_eq!(sizes(TWAP), (0..10).map(|i| (i * 2, 100)).collect::<Vec<_>>());
    // Differences of floor(1000 * cumulative weight / 22): 181, 318, 409, 454, 500, 545, ...
    assert_eq!(sizes(VWAP), [181, 137, 91, 45, 46, 45, 45, 91, 137, 182].iter().enumerate()
        .map(|(i, q)| (i as u64 * 2, *q)).collect::<Vec<_>>());
    // 10% of 0.400 traded per second, starting once volume has printed.
    assert_eq!(sizes(POV), (1..=25).map(|i| (i, 40)).collect::<Vec<_>>());
}

#[test]
fn resting_child_is_repriced_when_the_market_moves_away() {
    let mut market = flat_market(30);
    for (i, tick) in market.iter_mut().enumerate().skip(3) {
        let shift = if i < 6 { 5 } else { 9 };
        tick.bid += shift;
        tick.ask += shift;
    }
    let r = run(buy(TWAP).with("xi_urgency", "passive"), &market, None, 0);
    let children = check(&r, &market, 0).children;
    let head: Vec<_> = children.iter().take(3).map(|c| (c.2.as_deref().unwrap(), c.3.as_str())).collect();
    assert_eq!(head, [("1000.00", "make"), ("1000.05", "reprice"), ("1000.09", "reprice")]);
    assert_eq!((children.last().unwrap().3.as_str(), children.last().unwrap().4), ("finishup", 1000));
}

#[test]
fn cancelling_any_policy_stops_new_children_and_drains() {
    for (name, params) in POLICIES {
        for urgency in ["passive", "neutral", "aggressive"] {
            for latency in [0, 300] {
                let market = flat_market(30);
                let r = run(buy(params).with("xi_urgency", urgency), &market, Some(6), latency);
                let o = check(&r, &market, ahead(name));
                assert_eq!(o.state, ParentState::Cancelled, "{name} {urgency} {latency}");
                assert!(!o.children.is_empty() && o.filled < 1000);
                assert!(o.children.iter().all(|c| c.0 <= 6 * SEC), "child after cancel");
                assert!(r.published.borrow().last().unwrap().closed);
            }
        }
    }
}

#[test]
fn a_rejected_cancel_is_retried_until_the_parent_drains() {
    // Orders take 2.5 s: the child works from 3.5 s, its cancel is sent at 5 s and refused at 6 s.
    let market = flat_market(20);
    let r = run_rejecting(buy(TWAP).with("xi_urgency", "passive"), &market, Some(5), 2500, Some(6));
    let o = check(&r, &market, 0);
    assert_eq!((o.state, o.filled, o.children.len()), (ParentState::Cancelled, 0, 1));
    let (_, children) = parent(&r);
    let requests = children[0].events().iter().filter(|e| matches!(e, OrderEventAny::PendingCancel(_))).count();
    assert_eq!(requests, 2, "asked again after the refusal");
}

#[test]
fn limited_parent_stops_with_its_shortfall_rather_than_breach_the_limit() {
    let mut market = flat_market(30);
    for tick in &mut market[5..] {
        tick.bid += 50;
        tick.ask += 50;
    }
    for (side, limit) in [(OrderSide::Buy, "1000.03"), (OrderSide::Sell, "1000.00")] {
        let mut market = market.clone();
        if side == OrderSide::Sell {
            for tick in &mut market[5..] {
                tick.bid -= 100;
                tick.ask -= 100;
            }
        }
        let order = ParentSpec { side, limit: Some(limit), ..buy(TWAP).with("xi_urgency", "aggressive") };
        let r = run(order, &market, None, 0);
        let o = check(&r, &market, 0);
        assert_eq!((o.state, o.filled), (ParentState::Cancelled, 300), "{side:?}");
        let (_, children) = parent(&r);
        assert!(children.iter().all(|c| c.order_type() == OrderType::Limit));
    }
}

#[test]
fn invariants_hold_on_random_markets_with_latency() {
    let mut partial = 0;
    let mut repriced = 0;
    let mut incomplete = 0;
    for seed in 0..25 {
        let market = random_market(seed, 60);
        for (name, params) in POLICIES {
            for urgency in ["passive", "neutral"] {
                let mut order = buy(params).with("xi_urgency", urgency);
                if seed % 2 == 1 {
                    order.side = OrderSide::Sell;
                }
                if seed % 3 == 0 {
                    order.limit = Some("1000.00");
                }
                let limited = order.limit.is_some();
                let r = run(order, &market, None, 400);
                let o = check(&r, &market, ahead(name));
                partial += o.children.iter().filter(|c| c.4 > 0 && c.4 < c.1).count();
                repriced += o.children.iter().filter(|c| c.3 == "reprice").count();
                if !limited && name != "pov" {
                    assert_eq!((o.state, o.filled), (ParentState::Completed, 1000), "{name} {urgency} seed {seed}");
                }
                incomplete += usize::from(o.filled < 1000);
            }
        }
    }
    println!("partial fills {partial}, reprices {repriced}, incomplete parents {incomplete}");
    // The stress run is only meaningful if it reached these paths.
    assert!(partial > 0 && repriced > 0 && incomplete > 0);
}

#[test]
fn a_policy_cannot_exceed_the_parent() {
    let market = flat_market(10);
    let r = run(buy(&[("xi_policy", "greedy")]), &market, None, 0);
    let o = check(&r, &market, 0);
    assert_eq!((o.state, o.filled, o.children.len()), (ParentState::Cancelled, 500, 1));
}

#[test]
fn invalid_envelopes_are_denied() {
    for (order, reason) in [
        (buy(&[("xi_policy", "nope")]), "XI_UNKNOWN_POLICY"),
        (buy(TWAP).with("xi_slice_qty", "0.1"), "XI_UNKNOWN_PARAMETER"),
        (buy(TWAP).with("xi_interval_secs", "0"), "XI_INVALID_INTERVAL"),
        (buy(TWAP).with("xi_start_at_ns", "09:30"), "XI_INVALID_START"),
        (ParentSpec { quantity: "1.0", ..buy(TWAP) }, "XI_INVALID_PRECISION"),
    ] {
        let r = run(order, &flat_market(3), None, 0);
        let (envelope, children) = parent(&r);
        assert!(children.is_empty());
        assert!(envelope.events().iter().any(|e| matches!(e, OrderEventAny::Denied(d) if d.reason.as_str() == reason)), "{reason}");
    }
}

#[test]
fn policy_names_are_validated() {
    let mut algorithm = XiParentAlgorithm::new(ExecutionAlgorithmConfig {
        exec_algorithm_id: Some(ExecAlgorithmId::from(ALGO)),
        ..Default::default()
    });
    let factory: fn(&PolicyParams) -> Result<Box<dyn ChildPolicy>, &'static str> = |_| Ok(Box::new(Greedy));
    assert!(algorithm.register_policy("twap", factory).is_err());
    assert!(algorithm.register_policy("a;b", factory).is_err());
    algorithm.register_policy("mine", factory).unwrap();
    assert!(algorithm.register_policy("mine", factory).is_err());
}

/// A parent submitted between sessions (t=1) for an open at t=10. The first quote after
/// the open is late (t=13) and far from the old price.
#[test]
fn a_start_time_blocks_trading_until_a_quote_from_after_it() {
    let quiet = Tick { bid: 0, ask: 0, bid_size: 0, ask_size: 0, traded: 0 };
    let old = Tick { bid: 100_000, ask: 100_002, bid_size: 5000, ask_size: 5000, traded: 400 };
    let premarket = Tick { bid: 101_000, ask: 101_002, ..old };
    let open = Tick { bid: 105_000, ask: 105_002, ..old };
    let mut market = vec![quiet; 40];
    market[0] = old;
    market[8] = premarket;
    for tick in &mut market[12..] { *tick = open; }

    const SLICE: Params = &[("xi_slice_qty", "0.500")];
    for (name, params) in POLICIES.into_iter().chain([("slice", SLICE)]) {
        for latency in [0, 300] {
            let gated = buy(params).with("xi_urgency", "aggressive").with("xi_start_at_ns", "10000000000");
            let gated = if name == "slice" {
                buy(params).with("xi_start_at_ns", "10000000000")
            } else { gated };
            let run = run(gated, &market, None, latency);
            let (envelope, children) = parent(&run);
            let report = run.published.borrow().last().unwrap().clone();
            assert_eq!(replay_parent(&envelope, &children).unwrap(), report);
            assert!(report.filled > 0, "{name} never traded");
            for child in &children {
                assert!(child.ts_init().as_u64() >= 13 * SEC, "{name} traded before a fresh quote");
                assert!(child.avg_px().is_none_or(|px| px >= Decimal::from(1050)), "{name} filled at an old price");
            }
            assert!(report.decisions.values().all(|d| d.bid == Some(105_000)), "{name} saw an old quote");
        }
    }
    // Schedules are measured from the start time, not from submission.
    let twap = run(buy(TWAP).with("xi_start_at_ns", "13000000000").with("xi_urgency", "aggressive"), &market, None, 0);
    let (_, children) = parent(&twap);
    assert_eq!(children.len(), 10);
    assert!(children.iter().all(|c| atoms(c.quantity()) == 100));
}

#[test]
fn a_parent_cancelled_before_its_start_never_trades() {
    let run = run(buy(TWAP).with("xi_start_at_ns", "10000000000"), &flat_market(30), Some(5), 0);
    let (envelope, children) = parent(&run);
    assert!(children.is_empty() && envelope.is_closed());
    assert_eq!(run.published.borrow().last().unwrap().state, ParentState::Cancelled);
}

/// The touch is balanced throughout; only the levels behind it, or recent trades, differ.
#[test]
fn pressure_reads_the_order_book_and_records_what_it_saw() {
    let market = flat_market(30);
    let levels = |behind: [u64; 2]| -> Vec<Data> {
        let sides = [(OrderSide::Buy, 100_000, 1000), (OrderSide::Buy, 99_990, behind[0]),
            (OrderSide::Sell, 100_002, 1000), (OrderSide::Sell, 100_012, behind[1])];
        // Once for the venue before the parent exists, and again as the snapshot a feed
        // sends to a new subscriber.
        [SEC / 2, SEC + SEC / 4].into_iter().flat_map(|at| {
            sides.into_iter().enumerate().map(move |(i, (side, price, shown))| {
                let order = BookOrder::new(side, cents(price), size(shown), i as u64 + 1);
                let flags = if i == 3 { 128 } else { 0 };
                Data::BookDelta(OrderBookDelta::new(instrument().id(), BookAction::Add, order, flags, i as u64,
                    at.into(), at.into()))
            })
        }).collect()
    };
    let order = |side| ParentSpec { side, ..buy(PRESSURE).with("xi_urgency", "aggressive").with("xi_signal_bps", "5000")
        .with("xi_depth_levels", "5") };
    let run = |side, book| {
        let run = run_with_book(order(side), &market, None, 0, None, book);
        check(&run, &market, 200);
        let (envelope, children) = parent(&run);
        let report = replay_parent(&envelope, &children).unwrap();
        children.iter().map(|c| (atoms(c.quantity()), report.decisions[&c.client_order_id()].clone())).collect::<Vec<_>>()
    };
    let plain = vec![100; 10];
    let sizes = |rows: &[(u64, xi_engine::parent_algorithm::DecisionRecord)]| rows.iter().map(|r| r.0).collect::<Vec<_>>();

    // 9.000 against 1.000 in total is 8000 basis points, and every trade is a buy.
    let pressed = run(OrderSide::Buy, Some(levels([8000, 1])));
    let first = pressed.iter().find(|r| r.0 > 100).expect("ran ahead");
    let seen = first.1.pressure.unwrap();
    assert!(seen.warm && seen.trades == Some(10_000) && seen.book.unwrap() > 7_900, "{seen:?}");
    assert_ne!(sizes(&pressed), plain);
    // The same market offers a seller no reason to hurry, nor a buyer facing a heavy ask.
    assert_eq!(sizes(&run(OrderSide::Sell, Some(levels([8000, 1])))), plain);
    assert_eq!(sizes(&run(OrderSide::Buy, Some(levels([1, 8000])))), plain);
    // Without a book the signal is missing, not guessed from the touch.
    let blind = run(OrderSide::Buy, None);
    assert_eq!(sizes(&blind), plain);
    assert!(blind.iter().all(|r| r.1.pressure.unwrap().book.is_none()));
}
