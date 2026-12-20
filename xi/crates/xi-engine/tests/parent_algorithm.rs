//! End-to-end checks: Xi parent ledger hosted in a native execution algorithm,
//! children executed by the native backtest venue (M3 EC-001).

use std::{cell::RefCell, collections::BTreeMap, fmt::Debug, rc::Rc};

use indexmap::IndexMap;
use nautilus_backtest::{
    config::{BacktestEngineConfig, SimulatedVenueConfig},
    engine::BacktestEngine,
};
use nautilus_common::{
    actor::DataActor,
    msgbus::{self, ShareableMessageHandler},
};
use nautilus_core::{UUID4, UnixNanos};
use nautilus_execution::models::fee::{FeeModelAny, MakerTakerFeeModel};
use nautilus_trading::{
    ExecutionAlgorithmConfig, Strategy, StrategyConfig, StrategyCore, nautilus_strategy,
};
use rust_decimal::Decimal;
use ustr::Ustr;
use xi_engine::{
    parent::{ChildIntent, ParentState},
    parent_algorithm::{ParentReport, XiParentAlgorithm, intent_from_tags, replay_parent},
};
use xi_model::{
    data::{Data, QuoteTick},
    enums::{AccountType, BookType, OmsType, OrderSide, OrderStatus},
    events::{OrderEventAny, OrderFillVoided},
    identifiers::{ClientOrderId, ExecAlgorithmId, InstrumentId, StrategyId, Symbol, Venue},
    instruments::{CryptoPerpetual, Instrument, InstrumentAny},
    orders::{Order, OrderAny},
    types::{Currency, Money, Price, Quantity},
};

const ALGO: &str = "XI-PARENT";
const STRATEGY: &str = "XI-PARENT-STRAT-001";

#[derive(Clone, Copy)]
enum Envelope {
    Market,
    Limit(&'static str),
    PostOnlyLimit(&'static str),
}

#[derive(Clone)]
struct Spec {
    envelope: Envelope,
    quantity: &'static str,
    params: Vec<(&'static str, &'static str)>,
}

fn spec(envelope: Envelope, quantity: &'static str, slice: &'static str) -> Spec {
    Spec { envelope, quantity, params: vec![("xi_slice_qty", slice)] }
}

struct ParentStrategy {
    core: StrategyCore,
    instrument_id: InstrumentId,
    specs: Vec<Spec>,
    cancel_on_quote: Option<usize>,
    quotes: usize,
    primaries: Vec<ClientOrderId>,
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
            for spec in self.specs.clone() {
                let params: IndexMap<Ustr, Ustr> =
                    spec.params.iter().map(|(k, v)| (Ustr::from(k), Ustr::from(v))).collect();
                let (id, qty, algo) =
                    (self.instrument_id, Quantity::from(spec.quantity), Some(ExecAlgorithmId::from(ALGO)));
                let limit = |s: &mut Self, px: &str, post_only| s.order().limit(
                    id, OrderSide::Buy, qty, Price::from(px), None, None, Some(post_only), None, None,
                    None, None, None, algo, Some(params.clone()), None, None);
                let order: OrderAny = match spec.envelope {
                    Envelope::Market => self.order().market(
                        id, OrderSide::Buy, qty, None, None, None, algo, Some(params.clone()), None, None),
                    Envelope::Limit(px) => limit(self, px, false),
                    Envelope::PostOnlyLimit(px) => limit(self, px, true),
                };
                self.primaries.push(order.client_order_id());
                self.submit_order(order, None, None, None)?;
            }
        }
        if Some(self.quotes) == self.cancel_on_quote {
            for primary in self.primaries.clone() {
                self.cancel_order(primary, None, None)?;
            }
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
    /// Every report published on the parent report topic, in publication order.
    published: Rc<RefCell<Vec<ParentReport>>>,
    instrument_id: InstrumentId,
}

impl Run {
    /// Latest published report per parent.
    fn reports(&self) -> BTreeMap<ClientOrderId, ParentReport> {
        self.published.borrow().iter().map(|r| (r.parent_id, r.clone())).collect()
    }

    fn orders(&self) -> Vec<OrderAny> {
        let cache = self.engine.kernel().cache.borrow();
        cache.orders(None, Some(&self.instrument_id), None, None, None)
            .iter()
            .map(|o| (*o).clone())
            .collect()
    }

    /// Envelopes in submission order, each with its children.
    fn parents(&self) -> Vec<(OrderAny, Vec<OrderAny>)> {
        let orders = self.orders();
        let mut envelopes: Vec<OrderAny> = orders.iter().filter(|o| o.is_primary()).cloned().collect();
        envelopes.sort_by_key(|o| o.ts_init());
        envelopes.into_iter().map(|e| {
            let children = orders.iter()
                .filter(|o| !o.is_primary() && o.exec_spawn_id() == Some(e.client_order_id()))
                .cloned()
                .collect();
            (e, children)
        }).collect()
    }
}

fn run(specs: Vec<Spec>, cancel_on_quote: Option<usize>, bid: &str, ask: &str, quotes: u64) -> Run {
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

    let published: Rc<RefCell<Vec<ParentReport>>> = Rc::default();
    let sink = Rc::clone(&published);
    let topic = xi_engine::parent_algorithm::report_topic(StrategyId::from(STRATEGY));
    msgbus::subscribe_any(
        topic.as_str().into(),
        ShareableMessageHandler::from_typed(move |r: &ParentReport| sink.borrow_mut().push(r.clone())),
        None,
    );

    engine.add_exec_algorithm(XiParentAlgorithm::new(ExecutionAlgorithmConfig {
        exec_algorithm_id: Some(ExecAlgorithmId::from(ALGO)),
        ..Default::default()
    }))
    .unwrap();
    engine
        .add_strategy(ParentStrategy {
            core: StrategyCore::new(StrategyConfig {
                strategy_id: Some(StrategyId::from(STRATEGY)),
                order_id_tag: Some("001".to_string()),
                ..Default::default()
            }),
            instrument_id,
            specs,
            cancel_on_quote,
            quotes: 0,
            primaries: vec![],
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
    Run { engine, published, instrument_id }
}

fn single(run: &Run) -> (OrderAny, Vec<OrderAny>) {
    let mut parents = run.parents();
    assert_eq!(parents.len(), 1, "exactly one envelope");
    parents.remove(0)
}

fn submitted(order: &OrderAny) -> bool {
    order.events().iter().any(|e| matches!(e, OrderEventAny::Submitted(_)))
}

fn atoms(q: Quantity) -> u128 {
    // Instrument size precision is 3.
    let scaled = q.as_decimal() * Decimal::from(1000);
    assert!(scaled.fract().is_zero(), "inexact quantity {q}");
    rust_decimal::prelude::ToPrimitive::to_u128(&scaled).unwrap()
}

/// Exactly one intent tag per native child, equal to the ledger's intent.
fn assert_native_tags_mirror_ledger(children: &[OrderAny], report: &ParentReport) {
    assert_eq!(report.intents.len(), children.len());
    for child in children {
        let tags = child.tags().unwrap_or_default();
        let intent_tags = tags.iter().filter(|t| t.as_str().starts_with("xi:intent=")).count();
        assert_eq!(intent_tags, 1, "child {}", child.client_order_id());
        assert_eq!(intent_from_tags(tags).as_ref(), Some(&report.intents[&child.client_order_id()]));
    }
}

/// Parent fill equals the native children's fills and the native spawn total: the
/// ledger never double counts inherited child state. Replaying the native history
/// reproduces the live report exactly.
fn assert_consistent_with_native(run: &Run, envelope: &OrderAny, children: &[OrderAny], report: &ParentReport) {
    let child_filled: u128 = children.iter().map(|c| atoms(c.filled_qty())).sum();
    assert_eq!(report.filled, child_filled);
    let cache = run.engine.kernel().cache.borrow();
    let spawn_total = cache.exec_spawn_total_filled_qty(&envelope.client_order_id(), false)
        .map_or(0, atoms);
    assert_eq!(report.filled, spawn_total);
    assert_eq!(replay_parent(envelope, children).unwrap(), *report, "replay diverged from live");
}

#[test]
fn market_parent_completes_in_slices_with_target_preserved() {
    let run = run(vec![spec(Envelope::Market, "0.100", "0.030")], None, "1000.00", "1000.00", 6);
    let (primary, children) = single(&run);

    let reports = run.reports();
    let report = &reports[&primary.client_order_id()];
    assert_eq!(report.state, ParentState::Completed);
    assert!(report.closed);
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

    // One intent per child: full market slices take, the smaller final residual finishes up.
    let mut by_size: Vec<(String, ChildIntent)> = children.iter()
        .map(|c| (c.quantity().to_string(), report.intents[&c.client_order_id()].clone()))
        .collect();
    by_size.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(by_size, [
        ("0.010".to_string(), ChildIntent::FinishUp),
        ("0.030".to_string(), ChildIntent::Take),
        ("0.030".to_string(), ChildIntent::Take),
        ("0.030".to_string(), ChildIntent::Take),
    ]);
    assert_native_tags_mirror_ledger(&children, report);
    assert_consistent_with_native(&run, &primary, &children, report);

    // Reports were published as the parent progressed; the last one is terminal.
    let published = run.published.borrow();
    assert!(published.len() > 4);
    assert!(published[..published.len() - 1].iter().all(|r| !r.closed));

    // Native position accounting sees exactly the parent target, attributed to the strategy.
    let cache = run.engine.kernel().cache.borrow();
    let positions = cache.positions_open(None, Some(&run.instrument_id), None, None, None);
    assert_eq!(positions.len(), 1);
    assert_eq!(positions[0].quantity, Quantity::from("0.100"));
    assert_eq!(positions[0].strategy_id, primary.strategy_id());
}

#[test]
fn cancelling_limit_parent_cancels_resting_child_and_drains() {
    let run = run(vec![spec(Envelope::Limit("990.00"), "0.100", "0.040")], Some(3), "999.00", "1000.00", 5);
    let (primary, children) = single(&run);

    let reports = run.reports();
    let report = &reports[&primary.client_order_id()];
    assert_eq!(report.state, ParentState::Cancelled);
    assert!(report.closed);
    assert_eq!((report.filled, report.children), (0, 1));

    assert_eq!(children.len(), 1, "one working child at a time, none after cancel");
    assert_eq!(children[0].status(), OrderStatus::Canceled);
    assert_eq!(children[0].price(), Some(Price::from("990.00")));
    assert_eq!(report.intents[&children[0].client_order_id()], ChildIntent::Make);
    assert_native_tags_mirror_ledger(&children, report);
    assert_eq!(primary.status(), OrderStatus::Canceled);
    assert!(!submitted(&primary));
    assert_consistent_with_native(&run, &primary, &children, report);

    let cache = run.engine.kernel().cache.borrow();
    assert!(cache.positions(None, Some(&run.instrument_id), None, None, None).is_empty());
    assert!(cache.orders_open(None, Some(&run.instrument_id), None, None, None).is_empty());
}

#[test]
fn inexact_slice_is_denied_without_children() {
    let run = run(vec![spec(Envelope::Market, "0.100", "0.0305")], None, "1000.00", "1000.00", 3);
    let (primary, children) = single(&run);
    assert_eq!(primary.status(), OrderStatus::Denied);
    assert!(children.is_empty());
    assert!(run.published.borrow().is_empty());
}

#[test]
fn rejected_child_cancels_parent_without_retrying() {
    // A post-only buy at the ask would take liquidity, so the venue rejects the child.
    let run = run(vec![spec(Envelope::PostOnlyLimit("1000.00"), "0.100", "0.040")], None, "999.00", "1000.00", 5);
    let (primary, children) = single(&run);

    assert_eq!(children.len(), 1, "no retry after a rejection");
    assert_eq!(children[0].status(), OrderStatus::Rejected);
    let reports = run.reports();
    let report = &reports[&primary.client_order_id()];
    assert_eq!((report.state, report.closed, report.filled), (ParentState::Cancelled, true, 0));
    assert_eq!(primary.status(), OrderStatus::Canceled);
    assert!(!submitted(&primary));
    assert_consistent_with_native(&run, &primary, &children, report);
}

#[test]
fn concurrent_parents_are_accounted_independently() {
    let run = run(
        vec![spec(Envelope::Market, "0.100", "0.030"), spec(Envelope::Market, "0.050", "0.020")],
        None, "1000.00", "1000.00", 6,
    );
    let parents = run.parents();
    assert_eq!(parents.len(), 2);
    let reports = run.reports();
    let expected = [(100, 4), (50, 3)];
    for ((envelope, children), (target, count)) in parents.iter().zip(expected) {
        let report = &reports[&envelope.client_order_id()];
        assert_eq!((report.state, report.closed), (ParentState::Completed, true));
        assert_eq!((report.target, report.filled, report.children), (target, u128::from(target), count));
        assert_eq!(envelope.quantity(), Quantity::from(if target == 100 { "0.100" } else { "0.050" }));
        assert_native_tags_mirror_ledger(children, report);
        assert_consistent_with_native(&run, envelope, children, report);
    }

    // Netting position is the sum of both parents, with no child counted twice.
    let cache = run.engine.kernel().cache.borrow();
    let positions = cache.positions_open(None, Some(&run.instrument_id), None, None, None);
    assert_eq!(positions.len(), 1);
    assert_eq!(positions[0].quantity, Quantity::from("0.150"));
}

#[test]
fn replay_applies_a_fill_bust_and_rejects_unexplained_history() {
    let run = run(vec![spec(Envelope::Market, "0.100", "0.030")], None, "1000.00", "1000.00", 6);
    let (primary, mut children) = single(&run);
    let live = run.reports()[&primary.client_order_id()].clone();

    // The venue later busts 0.020 of one child's fill.
    let child = children.iter_mut().find(|c| c.quantity() == Quantity::from("0.030")).unwrap();
    let fill = child.events().into_iter().find_map(|e| match e {
        OrderEventAny::Filled(f) => Some(f.clone()),
        _ => None,
    }).unwrap();
    let void = OrderFillVoided::new(
        fill.trader_id, fill.strategy_id, fill.instrument_id, fill.client_order_id,
        fill.venue_order_id, fill.account_id, Ustr::from("BUST-1"), fill.trade_id,
        Quantity::from("0.020"), None, fill.order_side, fill.order_type, fill.last_px,
        fill.currency, fill.liquidity_side, fill.position_id, None, None, UUID4::new(),
        UnixNanos::from(fill.ts_event.as_u64() + 1), UnixNanos::from(fill.ts_event.as_u64() + 1), false, false,
    );
    child.apply(OrderEventAny::FillVoided(void)).unwrap();

    let busted = replay_parent(&primary, &children).unwrap();
    assert_eq!(busted.filled, live.filled - 20);
    // A closed parent does not trade again; the shortfall is reported, not hidden.
    assert_eq!((busted.state, busted.closed), (ParentState::Cancelled, true));
    let child_filled: u128 = children.iter().map(|c| atoms(c.filled_qty())).sum();
    assert_eq!(busted.filled, child_filled, "bust applied exactly once, matching native child state");

    // A child without an intent tag cannot be explained by the ledger rules.
    let foreign = children.iter().find(|c| c.quantity() == Quantity::from("0.010")).unwrap().clone();
    let mut unexplained: Vec<OrderAny> = children.into_iter().filter(|c| c.quantity() != Quantity::from("0.010")).collect();
    let mut stripped = foreign.clone();
    if let OrderEventAny::Initialized(init) = &foreign.events()[0] {
        let mut init = init.clone();
        init.tags = None;
        stripped = OrderAny::from_events(vec![OrderEventAny::Initialized(init)]).unwrap();
    }
    unexplained.push(stripped);
    let err = replay_parent(&primary, &unexplained).unwrap_err().to_string();
    assert!(err.contains("no valid xi intent tag"), "{err}");
}
