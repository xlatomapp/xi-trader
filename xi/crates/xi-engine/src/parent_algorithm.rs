//! Xi-owned parent order hosted inside a native execution algorithm (M3).
//!
//! Hybrid model (ADR-0002):
//! - The Xi [`Parent`] ledger is the authority for the parent: original target,
//!   reservations, fills, corrections and lifecycle state.
//! - Children are ordinary native orders. They pass through the native risk engine,
//!   cache, matching and position accounting, attributed to the submitting strategy.
//! - The native primary order is only an envelope that carries the parent request
//!   into the algorithm. It is never sent to a venue, and its quantity is never
//!   reduced (`reduce_primary = false`), so it keeps the original target.
//! - When the ledger reaches a terminal state, the envelope is closed locally with
//!   `OrderCanceled`, the only local terminal transition the native model offers.
//!   The parent outcome is a [`ParentReport`] published on [`report_topic`]; never
//!   infer it from the envelope status.
//!
//! Every native child event is applied to the ledger by one function shared by live
//! handling and by [`replay_parent`], which rebuilds a parent from the native cache.
//! On start the algorithm resumes its open envelopes from that replay.
//!
//! Each child carries exactly one [`ChildIntent`], recorded in the ledger
//! (authoritative) and mirrored on the native order as the tag `xi:intent=<code>`
//! (plus `xi:replaces=<child>` for a reprice), appended to envelope tags. Replay
//! reads the intent back from that tag.
//!
//! How a parent is worked is decided by a [`ChildPolicy`] named in `xi_policy`
//! (default `slice`; see [`crate::policy`]). The algorithm asks it on every timer
//! tick, and again once a cancel it asked for is confirmed. One child works at a time.
//! What the policy saw is kept as a [`DecisionRecord`] per child and mirrored in the
//! tag `xi:decision=`.
//!
//! A denied or rejected child cancels the parent instead of retrying. A closed parent
//! never trades again; a correction arriving later is applied and reported, and any
//! shortfall is left to the strategy.
//!
//! Not covered: parent amendment (native modify of an envelope is denied; cancel
//! and submit a new parent), and children on other instruments or venues.
//!
//! Primary order parameters (`exec_algorithm_params`): `xi_policy`,
//! `xi_interval_secs` (whole seconds between policy evaluations, default 1),
//! `xi_start_at_ns` and the parameters of the chosen policy.
//!
//! `xi_start_at_ns` (UNIX nanoseconds) lets a parent be submitted before the session it
//! trades in. Until that time, and until a quote from that time or later has arrived,
//! the policy is not asked and no child exists; schedules are measured from it.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Debug,
    time::Duration,
};

use nautilus_common::{
    actor::{DataActor, DataActorNative},
    msgbus,
    timer::TimeEvent,
};
use nautilus_trading::{
    ExecutionAlgorithm, ExecutionAlgorithmConfig, ExecutionAlgorithmCore,
    algorithm::ExecutionAlgorithmNative, nautilus_execution_algorithm,
};
use rust_decimal::{Decimal, prelude::ToPrimitive};
use ustr::Ustr;
use xi_model::{
    data::{QuoteTick, TradeTick},
    enums::{BookType, OrderSide, OrderType, TimeInForce},
    events::{
        OrderAccepted, OrderCancelRejected, OrderCanceled, OrderDenied, OrderEventAny,
        OrderExpired, OrderFillVoided, OrderFilled, OrderPendingCancel, OrderRejected,
    },
    identifiers::{ClientOrderId, InstrumentId, StrategyId},
    instruments::{Instrument, InstrumentAny},
    orders::{Order, OrderAny},
    types::{Price, Quantity},
};

use crate::{
    native_parent::decimal_atoms,
    parent::{ChildIntent, ChildState, Parent, ParentState},
    microstructure::{Depth, Microstructure},
    policy::{
        self, CancelReason, ChildPolicy, Decision, Placement, PolicyFactory, PolicyParams,
        PolicyView, Pressure, Quote, Side, Signals, Working,
    },
};

pub(crate) const POLICY_PARAM: &str = "xi_policy";
pub(crate) const DEFAULT_POLICY: &str = "slice";
const INTERVAL_PARAM: &str = "xi_interval_secs";
pub(crate) const START_PARAM: &str = "xi_start_at_ns";
const INTENT_TAG: &str = "xi:intent=";
const REPLACES_TAG: &str = "xi:replaces=";
const DECISION_TAG: &str = "xi:decision=";

/// Message bus topic on which parent reports for a strategy are published.
#[must_use]
pub fn report_topic(strategy_id: StrategyId) -> String {
    format!("xi.parent.{strategy_id}")
}

/// What a policy saw when it created a child. Prices and quantities are in atoms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionRecord {
    pub policy: String,
    pub version: u32,
    pub at_ns: u64,
    pub bid: Option<i64>,
    pub ask: Option<i64>,
    /// Parent quantity filled, and the cumulative quantity the schedule called for.
    pub filled: u64,
    pub due: u64,
    pub market_volume: u64,
    /// Buying pressure seen, for policies that ask for market signals.
    pub pressure: Option<Pressure>,
}

impl DecisionRecord {
    fn tag(&self) -> Ustr {
        let optional = |v: Option<i64>| v.map_or_else(|| "none".to_owned(), |v| v.to_string());
        let mut tag = format!("{DECISION_TAG}{};{};{};{};{};{};{};{}", self.policy, self.version,
            self.at_ns, optional(self.bid), optional(self.ask), self.filled, self.due, self.market_volume);
        if let Some(p) = self.pressure {
            tag.push_str(&format!(";{};{};{}", p.warm, optional(p.book), optional(p.trades)));
        }
        Ustr::from(&tag)
    }

    fn parse(value: &str) -> Option<Self> {
        let optional = |v: &str| if v == "none" { Some(None) } else { v.parse().ok().map(Some) };
        let fields: Vec<&str> = value.split(';').collect();
        let (seen, pressure) = fields.split_at_checked(8)?;
        let [policy, version, at_ns, bid, ask, filled, due, volume] = seen.try_into().ok()?;
        Some(Self {
            policy: policy.to_owned(),
            version: version.parse().ok()?,
            at_ns: at_ns.parse().ok()?,
            bid: optional(bid)?,
            ask: optional(ask)?,
            filled: filled.parse().ok()?,
            due: due.parse().ok()?,
            market_volume: volume.parse().ok()?,
            pressure: match pressure {
                [] => None,
                [warm, book, trades] => Some(Pressure {
                    warm: warm.parse().ok()?, book: optional(book)?, trades: optional(trades)?,
                }),
                _ => return None,
            },
        })
    }
}

type Decisions = BTreeMap<ClientOrderId, DecisionRecord>;

/// Externally observable parent outcome, published on every parent change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentReport {
    pub parent_id: ClientOrderId,
    pub strategy_id: StrategyId,
    pub target: u64,
    pub filled: u128,
    pub children: usize,
    pub state: ParentState,
    /// The envelope is closed: no further children will be submitted.
    pub closed: bool,
    /// Authoritative intent per child, keyed by child client order ID.
    pub intents: BTreeMap<ClientOrderId, ChildIntent>,
    /// What the policy saw when it created each child.
    pub decisions: BTreeMap<ClientOrderId, DecisionRecord>,
}

impl ParentReport {
    fn new(envelope: &OrderAny, ledger: &Parent, decisions: &Decisions, closed: bool) -> Self {
        Self {
            parent_id: envelope.client_order_id(),
            strategy_id: envelope.strategy_id(),
            target: ledger.target(),
            filled: ledger.filled(),
            children: ledger.children().count(),
            state: ledger.state(),
            closed,
            intents: ledger
                .children()
                .map(|(id, c)| (ClientOrderId::new(id), c.intent.clone()))
                .collect(),
            decisions: decisions.clone(),
        }
    }
}

fn atoms(quantity: Quantity, precision: u8) -> anyhow::Result<u64> {
    if quantity.precision > precision {
        anyhow::bail!("quantity {quantity} finer than parent precision {precision}");
    }
    decimal_atoms(&quantity.as_decimal().to_string(), precision)
        .map_err(|e| anyhow::anyhow!("inexact quantity {quantity}: {e:?}"))
}

fn quantity(atoms: u64, precision: u8) -> anyhow::Result<Quantity> {
    let value = Decimal::from_i128_with_scale(i128::from(atoms), u32::from(precision));
    Quantity::from_decimal_dp(value, precision).map_err(|e| anyhow::anyhow!("{e}"))
}

fn scaled(value: Decimal, precision: u8) -> Option<Decimal> {
    value.checked_mul(Decimal::from(10u64.checked_pow(u32::from(precision))?))
}

fn price_atoms(price: Price, precision: u8) -> Option<i64> {
    scaled(price.as_decimal(), precision).filter(|v| v.fract().is_zero())?.to_i64()
}

fn price(atoms: i64, precision: u8) -> anyhow::Result<Price> {
    Price::from_decimal_dp(Decimal::from_i128_with_scale(i128::from(atoms), u32::from(precision)), precision)
        .map_err(|e| anyhow::anyhow!("{e}"))
}

/// Observed market size; anything finer than the instrument precision is dropped.
fn market_atoms(size: Quantity, precision: u8) -> u64 {
    scaled(size.as_decimal(), precision).and_then(|v| v.trunc().to_u64()).unwrap_or(0)
}

/// Instrument constraints in atoms.
#[derive(Debug, Clone, Copy)]
struct Terms {
    price_precision: u8,
    price_tick: i64,
    lot: u64,
    min_quantity: u64,
}

/// How a validated envelope will be worked.
#[derive(Debug)]
struct Plan {
    policy_name: String,
    policy: Box<dyn ChildPolicy>,
    interval_secs: u64,
    /// Earliest time to trade; also the oldest quote that may be traded on.
    start_at_ns: Option<u64>,
    side: Side,
    limit: Option<i64>,
    terms: Terms,
}

impl Plan {
    /// Validate an envelope, or return the denial reason.
    fn new(
        order: &OrderAny,
        instrument: Option<&InstrumentAny>,
        custom: &BTreeMap<String, PolicyFactory>,
    ) -> Result<Self, &'static str> {
        const PRECISION: &str = "XI_INVALID_PRECISION";
        const QUANTITY: &str = "XI_INVALID_QUANTITY";
        if !matches!(order.order_type(), OrderType::Market | OrderType::Limit) {
            return Err("XI_UNSUPPORTED_PARENT_ORDER_TYPE");
        }
        let instrument = instrument.ok_or("XI_INSTRUMENT_NOT_FOUND")?;
        let precision = instrument.size_precision();
        if order.quantity().precision != precision {
            return Err(PRECISION);
        }
        let price_precision = instrument.price_precision();
        let terms = Terms {
            price_precision,
            price_tick: price_atoms(instrument.price_increment(), price_precision).ok_or(PRECISION)?,
            lot: atoms(instrument.size_increment(), precision).map_err(|_| PRECISION)?.max(1),
            min_quantity: instrument.min_quantity()
                .map_or(Ok(0), |q| atoms(q, precision))
                .map_err(|_| PRECISION)?,
        };
        let target = atoms(order.quantity(), precision).map_err(|_| QUANTITY)?;
        if target % terms.lot != 0 || target < terms.min_quantity {
            return Err(QUANTITY);
        }
        let limit = match order.price() {
            Some(price) => Some(price_atoms(price, price_precision).ok_or(PRECISION)?),
            None => None,
        };
        let side = match order.order_side() {
            OrderSide::Buy => Side::Buy,
            OrderSide::Sell => Side::Sell,
        };
        let values: BTreeMap<String, String> = order.exec_algorithm_params()
            .map(|p| p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
            .unwrap_or_default();
        let interval_secs = match values.get(INTERVAL_PARAM).map(|v| v.parse::<u64>()) {
            None => 1,
            Some(Ok(secs)) if (1..=u64::MAX / 1_000_000_000).contains(&secs) => secs,
            Some(_) => return Err("XI_INVALID_INTERVAL"),
        };
        let start_at_ns = values.get(START_PARAM)
            .map(|v| v.parse::<u64>().map_err(|_| "XI_INVALID_START"))
            .transpose()?;
        let policy_name = values.get(POLICY_PARAM).map_or(DEFAULT_POLICY, String::as_str).to_owned();
        let factory = custom.get(&policy_name).copied()
            .or_else(|| policy::builtin(&policy_name))
            .ok_or("XI_UNKNOWN_POLICY")?;
        // Only fixed slices rest at the parent price with the parent's own instructions;
        // other policies place, reprice and cross children themselves.
        if policy_name != DEFAULT_POLICY {
            if order.is_post_only() {
                return Err("XI_UNSUPPORTED_POST_ONLY");
            }
            if !matches!(order.time_in_force(), TimeInForce::Gtc | TimeInForce::Day | TimeInForce::Gtd) {
                return Err("XI_UNSUPPORTED_TIME_IN_FORCE");
            }
        }
        let policy = factory(&PolicyParams { values, target, precision, limited: limit.is_some() })?;
        Ok(Self { policy_name, policy, interval_secs, start_at_ns, side, limit, terms })
    }

    fn needs_quotes(&self) -> bool {
        self.start_at_ns.is_some() || self.policy.needs_quotes() || self.policy.signals().is_some()
    }

    fn needs_trades(&self) -> bool {
        self.policy.needs_trades() || self.policy.signals().is_some()
    }

    fn needs_book(&self) -> bool {
        self.policy.signals().is_some_and(|s| s.levels.is_some())
    }
}

fn intent_tags(intent: &ChildIntent) -> Vec<Ustr> {
    let mut tags = vec![Ustr::from(&format!("{INTENT_TAG}{}", intent.code()))];
    if let ChildIntent::Reprice { replaces } = intent {
        tags.push(Ustr::from(&format!("{REPLACES_TAG}{replaces}")));
    }
    tags
}

/// Read a child's intent back from its native tags; exactly one intent tag is required.
#[must_use]
pub fn intent_from_tags(tags: &[Ustr]) -> Option<ChildIntent> {
    let find = |prefix: &str| -> Vec<&str> {
        tags.iter().filter_map(|t| t.as_str().strip_prefix(prefix)).collect()
    };
    let (codes, replaces) = (find(INTENT_TAG), find(REPLACES_TAG));
    match (codes.as_slice(), replaces.as_slice()) {
        (["make"], []) => Some(ChildIntent::Make),
        (["take"], []) => Some(ChildIntent::Take),
        (["finishup"], []) => Some(ChildIntent::FinishUp),
        (["reprice"], [replaces]) => Some(ChildIntent::Reprice { replaces: (*replaces).to_owned() }),
        _ => None,
    }
}

fn fill_report_id(child: ClientOrderId, trade_id: impl std::fmt::Display) -> String {
    format!("{child}:{trade_id}")
}

/// Apply one native child event to the parent ledger. Shared by live handling and
/// replay so both produce the same parent state. Returns true when the event
/// ended the child abnormally (denied or rejected).
fn apply_child_event(ledger: &mut Parent, precision: u8, event: &OrderEventAny) -> anyhow::Result<bool> {
    let err = |e| anyhow::anyhow!("{e:?}");
    match event {
        OrderEventAny::Initialized(e) => {
            let intent = intent_from_tags(e.tags.as_deref().unwrap_or_default())
                .ok_or_else(|| anyhow::anyhow!("child {} has no valid xi intent tag", e.client_order_id))?;
            ledger.reserve(e.client_order_id.to_string(), atoms(e.quantity, precision)?, intent).map_err(err)?;
        }
        OrderEventAny::Accepted(e) => ledger.acknowledge(e.client_order_id.as_str()).map_err(err)?,
        OrderEventAny::PendingCancel(e) => ledger.request_cancel(e.client_order_id.as_str()).map_err(err)?,
        OrderEventAny::CancelRejected(e) => ledger.reject_cancel(e.client_order_id.as_str()).map_err(err)?,
        OrderEventAny::Filled(e) => {
            let report_id = fill_report_id(e.client_order_id, e.trade_id);
            ledger.fill(report_id, e.client_order_id.as_str(), atoms(e.last_qty, precision)?).map_err(err)?;
        }
        OrderEventAny::FillVoided(e) => {
            let fill_id = fill_report_id(e.client_order_id, e.trade_id);
            let effective = ledger.fill_effective(&fill_id)
                .ok_or_else(|| anyhow::anyhow!("void of unknown fill {fill_id}"))?;
            let remaining = effective.checked_sub(atoms(e.voided_qty, precision)?)
                .ok_or_else(|| anyhow::anyhow!("void of {fill_id} exceeds its effective quantity"))?;
            let correction_id = format!("{}:void:{}", e.client_order_id, e.correction_id);
            ledger.correct_fill(correction_id, &fill_id, remaining).map_err(err)?;
        }
        OrderEventAny::Denied(e) => {
            ledger.confirm_terminal(e.client_order_id.as_str()).map_err(err)?;
            return Ok(true);
        }
        OrderEventAny::Rejected(e) => {
            ledger.confirm_terminal(e.client_order_id.as_str()).map_err(err)?;
            return Ok(true);
        }
        OrderEventAny::Canceled(e) => ledger.confirm_terminal(e.client_order_id.as_str()).map_err(err)?,
        OrderEventAny::Expired(e) => ledger.confirm_terminal(e.client_order_id.as_str()).map_err(err)?,
        _ => {}
    }
    Ok(false)
}

/// The decision recorded on a child, if any. A malformed or repeated record is an error.
fn decision_from_tags(child: &OrderAny) -> anyhow::Result<Option<DecisionRecord>> {
    let found: Vec<&str> = child.tags().unwrap_or_default().iter()
        .filter_map(|t| t.as_str().strip_prefix(DECISION_TAG))
        .collect();
    match found.as_slice() {
        [] => Ok(None),
        [value] => DecisionRecord::parse(value).map(Some)
            .ok_or_else(|| anyhow::anyhow!("child {} has an invalid decision tag", child.client_order_id())),
        _ => anyhow::bail!("child {} has several decision tags", child.client_order_id()),
    }
}

fn rebuild(envelope: &OrderAny, children: &[OrderAny]) -> anyhow::Result<(Parent, Decisions)> {
    let precision = envelope.quantity().precision;
    let mut ledger = Parent::new(atoms(envelope.quantity(), precision)?)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    // Merge child histories in event-time order; at equal times, child events
    // precede envelope events (completion closes the envelope after the last fill).
    let mut events: Vec<(u64, u8, usize, usize, &OrderEventAny)> = Vec::new();
    let mut decisions = Decisions::new();
    for (i, child) in children.iter().enumerate() {
        if child.exec_spawn_id() != Some(envelope.client_order_id()) || child.is_primary() {
            anyhow::bail!("{} is not a child of {}", child.client_order_id(), envelope.client_order_id());
        }
        if let Some(decision) = decision_from_tags(child)? {
            decisions.insert(child.client_order_id(), decision);
        }
        for (j, event) in child.events().into_iter().enumerate() {
            events.push((event.ts_event().as_u64(), 0, i, j, event));
        }
    }
    for (j, event) in envelope.events().into_iter().enumerate() {
        if matches!(event, OrderEventAny::Canceled(_)) {
            events.push((event.ts_event().as_u64(), 1, 0, j, event));
        }
    }
    events.sort_by_key(|(ts, rank, i, j, _)| (*ts, *rank, *i, *j));
    for (_, rank, _, _, event) in events {
        if rank == 1 {
            ledger.cancel();
        } else {
            apply_child_event(&mut ledger, precision, event)?;
        }
    }
    Ok((ledger, decisions))
}

/// Rebuild a parent from the native envelope and its children's event history.
///
/// # Errors
///
/// Returns an error if the history cannot be explained by the ledger rules, such as
/// a child without an intent tag, an inexact quantity, or a conflicting fill.
pub fn replay_parent(envelope: &OrderAny, children: &[OrderAny]) -> anyhow::Result<ParentReport> {
    let (ledger, decisions) = rebuild(envelope, children)?;
    Ok(ParentReport::new(envelope, &ledger, &decisions, envelope.is_closed()))
}

#[derive(Debug)]
struct ParentRecord {
    ledger: Parent,
    decisions: Decisions,
    plan: Plan,
    precision: u8,
    strategy_id: StrategyId,
    instrument_id: InstrumentId,
    start_ns: u64,
    /// Volume traded since the start, for policies that need trades.
    market_volume: u64,
    /// Market signals followed since registration, if the policy asked for them. They are
    /// not recovered: a resumed parent starts cold.
    signals: Option<Microstructure>,
    /// Child whose cancel the policy asked for, until it is replaced.
    replacing: Option<(ClientOrderId, CancelReason)>,
    /// Set once the envelope is closed, by Xi completion or by the strategy's cancel.
    envelope_closed: bool,
    finished: bool,
}

#[derive(Debug)]
pub struct XiParentAlgorithm {
    core: ExecutionAlgorithmCore,
    parents: BTreeMap<ClientOrderId, ParentRecord>,
    child_parent: BTreeMap<ClientOrderId, ClientOrderId>,
    custom_policies: BTreeMap<String, PolicyFactory>,
    quote_feeds: BTreeSet<InstrumentId>,
    trade_feeds: BTreeSet<InstrumentId>,
    book_feeds: BTreeSet<InstrumentId>,
}

impl XiParentAlgorithm {
    #[must_use]
    pub fn new(config: ExecutionAlgorithmConfig) -> Self {
        Self {
            core: ExecutionAlgorithmCore::new(config),
            parents: BTreeMap::new(),
            child_parent: BTreeMap::new(),
            custom_policies: BTreeMap::new(),
            quote_feeds: BTreeSet::new(),
            trade_feeds: BTreeSet::new(),
            book_feeds: BTreeSet::new(),
        }
    }

    /// Make a policy available to envelopes under `xi_policy = name`.
    ///
    /// # Errors
    ///
    /// Returns an error if the name is taken or is not made of ASCII letters, digits,
    /// `-` and `_`.
    pub fn register_policy(&mut self, name: &str, factory: PolicyFactory) -> anyhow::Result<()> {
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            anyhow::bail!("invalid policy name {name:?}");
        }
        if policy::builtin(name).is_some() || self.custom_policies.contains_key(name) {
            anyhow::bail!("policy {name} already exists");
        }
        self.custom_policies.insert(name.to_owned(), factory);
        Ok(())
    }

    fn plan(&self, envelope: &OrderAny) -> Result<Plan, &'static str> {
        let core = ExecutionAlgorithmNative::exec_algorithm_core(self);
        let instrument = core.cache_ref().instrument(&envelope.instrument_id()).cloned();
        Plan::new(envelope, instrument.as_ref(), &self.custom_policies)
    }

    fn cached_order(&self, id: &ClientOrderId) -> Option<OrderAny> {
        ExecutionAlgorithmNative::exec_algorithm_core(self)
            .cache_ref()
            .order(id)
            .map(|o| o.clone())
    }

    fn publish_report(&self, primary_id: ClientOrderId) {
        let (Some(record), Some(envelope)) = (self.parents.get(&primary_id), self.cached_order(&primary_id))
        else {
            return;
        };
        let report = ParentReport::new(&envelope, &record.ledger, &record.decisions, record.envelope_closed);
        msgbus::publish_any(report_topic(record.strategy_id).into(), &report);
    }

    fn register(&mut self, envelope: &OrderAny, ledger: Parent, decisions: Decisions, plan: Plan) -> anyhow::Result<()> {
        let (primary_id, instrument_id) = (envelope.client_order_id(), envelope.instrument_id());
        let signals = plan.policy.signals()
            .map(|needs| Microstructure::new(instrument_id, needs.config)).transpose()?;
        for (child, _) in ledger.children() {
            self.child_parent.insert(ClientOrderId::new(child), primary_id);
        }
        ExecutionAlgorithmNative::exec_algorithm_core_mut(self)
            .clock_mut()
            .set_timer(primary_id.as_str(), Duration::from_secs(plan.interval_secs), None, None, None, None, None)?;
        let (quotes, trades, book) = (plan.needs_quotes(), plan.needs_trades(), plan.needs_book());
        let plan_start = plan.start_at_ns.unwrap_or(0);
        let filled = u64::try_from(ledger.filled())?;
        self.parents.insert(primary_id, ParentRecord {
            market_volume: plan.policy.resume_volume(filled),
            ledger,
            decisions,
            plan,
            precision: envelope.quantity().precision,
            strategy_id: envelope.strategy_id(),
            instrument_id,
            signals,
            start_ns: envelope.ts_init().as_u64().max(plan_start),
            replacing: None,
            envelope_closed: false,
            finished: false,
        });
        if quotes && self.quote_feeds.insert(instrument_id) {
            self.subscribe_quotes(instrument_id, None, None);
        }
        if trades && self.trade_feeds.insert(instrument_id) {
            self.subscribe_trades(instrument_id, None, None);
        }
        if book && self.book_feeds.insert(instrument_id) {
            self.subscribe_book_deltas(instrument_id, BookType::L2_MBP, None, None, true, None);
        }
        Ok(())
    }

    /// Drop market data that no unfinished parent needs.
    fn release_feeds(&mut self, instrument_id: InstrumentId) {
        let needed = |need: fn(&Plan) -> bool| self.parents.values()
            .any(|r| !r.finished && r.instrument_id == instrument_id && need(&r.plan));
        let (quotes, trades, book) =
            (needed(Plan::needs_quotes), needed(Plan::needs_trades), needed(Plan::needs_book));
        if !quotes && self.quote_feeds.remove(&instrument_id) {
            self.unsubscribe_quotes(instrument_id, None, None);
        }
        if !trades && self.trade_feeds.remove(&instrument_id) {
            self.unsubscribe_trades(instrument_id, None, None);
        }
        if !book && self.book_feeds.remove(&instrument_id) {
            self.unsubscribe_book_deltas(instrument_id, None, None);
        }
    }

    /// Resume an open envelope owned by this algorithm from the native cache.
    fn recover(&mut self, envelope: &OrderAny) -> anyhow::Result<()> {
        let primary_id = envelope.client_order_id();
        let plan = self.plan(envelope).map_err(|r| anyhow::anyhow!(r))?;
        let children: Vec<OrderAny> = ExecutionAlgorithmNative::exec_algorithm_core(self)
            .cache_ref()
            .orders_for_exec_spawn(&primary_id)
            .iter()
            .filter(|o| !o.is_primary())
            .map(|o| (*o).clone())
            .collect();
        let (ledger, decisions) = rebuild(envelope, &children)?;
        self.subscribe_to_strategy_events(envelope.strategy_id());
        self.register(envelope, ledger, decisions, plan)?;
        log::info!("Recovered parent {primary_id} with {} children", children.len());
        self.maybe_finish(primary_id);
        self.evaluate(primary_id)
    }

    /// A parent with a start time waits for it and for a quote from no earlier, so one
    /// submitted between sessions cannot trade on the previous session's last price.
    fn started(&self, record: &ParentRecord) -> bool {
        if record.plan.start_at_ns.is_none() {
            return true;
        }
        let core = ExecutionAlgorithmNative::exec_algorithm_core(self);
        let now = core.clock_rc().borrow().timestamp_ns().as_u64();
        now >= record.start_ns
            && core.cache_ref().quote(&record.instrument_id)
                .is_some_and(|q| q.ts_event.as_u64() >= record.start_ns)
    }

    /// Market signals as of now, for a policy that asked for them.
    fn signals(&mut self, primary_id: ClientOrderId) -> Option<Signals> {
        let core = ExecutionAlgorithmNative::exec_algorithm_core(self);
        let now = core.clock_rc().borrow().timestamp_ns().as_u64();
        let record = self.parents.get(&primary_id)?;
        let depth = record.plan.policy.signals()?.levels
            .and_then(|levels| Some(Depth::from_book(core.cache_ref().order_book(&record.instrument_id)?, levels)))
            .filter(|d| !d.bids.is_empty() && !d.asks.is_empty());
        match self.parents.get_mut(&primary_id)?.signals.as_mut()?.snapshot(now) {
            Ok(features) => Some(Signals { features, depth }),
            Err(e) => {
                log::warn!("Parent {primary_id} decides without market signals: {e}");
                None
            }
        }
    }

    /// What the policy may see now, or `None` while a child is in transition.
    fn view(&self, primary_id: ClientOrderId) -> anyhow::Result<Option<PolicyView>> {
        let Some(record) = self.parents.get(&primary_id) else { return Ok(None) };
        let core = ExecutionAlgorithmNative::exec_algorithm_core(self);
        let terms = record.plan.terms;
        let working = match record.ledger.children().find(|(_, c)| c.state != ChildState::Terminal) {
            None => None,
            Some((id, child)) if child.state == ChildState::Working => Some(Working {
                price: self.cached_order(&ClientOrderId::new(id))
                    .and_then(|o| o.price())
                    .and_then(|p| price_atoms(p, terms.price_precision)),
                remaining: child.quantity.saturating_sub(child.filled),
            }),
            Some(_) => return Ok(None),
        };
        let quote = core.cache_ref().quote(&record.instrument_id).and_then(|q| Some(Quote {
            bid: price_atoms(q.bid_price, terms.price_precision)?,
            ask: price_atoms(q.ask_price, terms.price_precision)?,
            bid_size: market_atoms(q.bid_size, record.precision),
            ask_size: market_atoms(q.ask_size, record.precision),
        }));
        Ok(Some(PolicyView {
            now_ns: core.clock_rc().borrow().timestamp_ns().as_u64(),
            start_ns: record.start_ns,
            side: record.plan.side,
            limit: record.plan.limit,
            target: record.ledger.target(),
            filled: u64::try_from(record.ledger.filled())?,
            available: u64::try_from(record.ledger.available().max(0))?,
            children: record.ledger.children().count(),
            working,
            quote,
            market_volume: record.market_volume,
            signals: None,
            price_tick: terms.price_tick,
            lot: terms.lot,
            min_quantity: terms.min_quantity,
        }))
    }

    /// Ask the policy what to do now and carry it out.
    fn evaluate(&mut self, primary_id: ClientOrderId) -> anyhow::Result<()> {
        let Some(record) = self.parents.get(&primary_id) else { return Ok(()) };
        if record.finished {
            return Ok(());
        }
        match record.ledger.state() {
            ParentState::Active => {}
            // A refused cancel leaves its child working: ask again until it ends.
            ParentState::Draining => {
                self.cancel_working(primary_id);
                return Ok(());
            }
            _ => return Ok(()),
        }
        if !self.started(record) {
            return Ok(());
        }
        let Some(mut view) = self.view(primary_id)? else { return Ok(()) };
        view.signals = self.signals(primary_id);
        let decision = self.parents[&primary_id].plan.policy.decide(&view);
        match decision {
            Decision::Wait => Ok(()),
            Decision::Stop => {
                log::warn!("Parent {primary_id} stopped by its policy with {} unfilled", view.target.saturating_sub(view.filled));
                self.cancel_parent(primary_id);
                Ok(())
            }
            Decision::CancelWorking(reason) => {
                let record = self.parents.get_mut(&primary_id).expect("record exists");
                record.replacing = record.ledger.children()
                    .find(|(_, c)| c.state == ChildState::Working)
                    .map(|(id, _)| (ClientOrderId::new(id), reason));
                self.cancel_working(primary_id);
                Ok(())
            }
            Decision::Submit { quantity, placement, finish } => {
                let submitted = self.submit_child(primary_id, &view, quantity, placement, finish);
                if submitted.is_err() {
                    // Asking again would repeat the same failure.
                    self.cancel_parent(primary_id);
                }
                submitted
            }
        }
    }

    fn submit_child(
        &mut self,
        primary_id: ClientOrderId,
        view: &PolicyView,
        atoms: u64,
        placement: Placement,
        finish: bool,
    ) -> anyhow::Result<()> {
        if atoms == 0 || atoms > view.available || view.working.is_some() {
            anyhow::bail!("policy asked for {atoms} with {} available", view.available);
        }
        let Some(mut primary) = self.cached_order(&primary_id) else {
            anyhow::bail!("envelope {primary_id} missing from cache");
        };
        let record = self.parents.get_mut(&primary_id).expect("record exists");
        let replaced = record.replacing.take();
        let intent = match (placement, replaced) {
            _ if finish => ChildIntent::FinishUp,
            (Placement::Cross, _) => ChildIntent::Take,
            (_, Some((id, CancelReason::Drift))) => ChildIntent::Reprice { replaces: id.to_string() },
            _ => ChildIntent::Make,
        };
        let decision = DecisionRecord {
            policy: record.plan.policy_name.clone(),
            version: record.plan.policy.version(),
            at_ns: view.now_ns,
            bid: view.quote.map(|q| q.bid),
            ask: view.quote.map(|q| q.ask),
            filled: view.filled,
            due: record.plan.policy.due(view),
            market_volume: view.market_volume,
            pressure: record.plan.policy.signals().zip(view.signals.as_ref()).map(|(needs, s)| needs.pressure(s)),
        };
        let child_quantity = quantity(atoms, record.precision)?;
        let price_precision = record.plan.terms.price_precision;
        let mut tags = primary.tags().map(<[Ustr]>::to_vec).unwrap_or_default();
        tags.extend(intent_tags(&intent));
        tags.push(decision.tag());
        let tags = Some(tags);

        // Never reduce the primary: it keeps the original target.
        let (tif, expire) = (primary.time_in_force(), primary.expire_time());
        let (post_only, reduce_only) = (primary.is_post_only(), primary.is_reduce_only());
        let limit = match placement {
            Placement::Cross if view.limit.is_none() => None,
            Placement::Cross => Some((view.cross_price(), TimeInForce::Ioc, None, false)),
            Placement::Join => Some((view.join_price(), tif, expire, post_only)),
            Placement::AtLimit => Some((view.limit, tif, expire, post_only)),
        };
        let child: OrderAny = match limit {
            None => self
                .spawn_market(&mut primary, child_quantity, tif, reduce_only, tags, false)?
                .into(),
            Some((at, tif, expire, post_only)) => {
                let at = at.ok_or_else(|| anyhow::anyhow!("no price available to {placement:?}"))?;
                self.spawn_limit(&mut primary, child_quantity, price(at, price_precision)?, tif, expire,
                    post_only, reduce_only, None, None, tags, false)?
                    .into()
            }
        };
        let child_id = child.client_order_id();

        // Reserve from the child's own initialization event before dispatch, through the
        // same path replay uses, so reports arriving during submission find the child.
        let record = self.parents.get_mut(&primary_id).expect("record exists");
        let init = child.events().into_iter().next().cloned()
            .ok_or_else(|| anyhow::anyhow!("child {child_id} has no initialization event"))?;
        apply_child_event(&mut record.ledger, record.precision, &init)?;
        record.decisions.insert(child_id, decision);
        self.child_parent.insert(child_id, primary_id);
        self.publish_report(primary_id);

        if let Err(e) = self.submit_order(child, None, None) {
            // Errors are raised before the command is dispatched: definitely not sent.
            log::warn!("Child {child_id} not submitted: {e}");
            if let Some(record) = self.parents.get_mut(&primary_id) {
                let _ = record.ledger.confirm_terminal(child_id.as_str());
            }
            self.cancel_parent(primary_id);
        }
        Ok(())
    }

    /// Request cancellation of every working child. A request that cannot be sent leaves
    /// the child working, so it is retried on the next evaluation.
    fn cancel_working(&mut self, primary_id: ClientOrderId) {
        let Some(record) = self.parents.get(&primary_id) else { return };
        let working: Vec<ClientOrderId> = record.ledger.children()
            .filter(|(_, c)| c.state == ChildState::Working)
            .map(|(id, _)| ClientOrderId::new(id))
            .collect();
        self.request_cancels(primary_id, &working);
    }

    fn request_cancels(&mut self, primary_id: ClientOrderId, children: &[ClientOrderId]) {
        for child_id in children {
            if let Some(record) = self.parents.get_mut(&primary_id) {
                let _ = record.ledger.request_cancel(child_id.as_str());
            }
            let Some(mut order) = self.cached_order(child_id) else { continue };
            if let Err(e) = self.cancel_order(&mut order, None) {
                log::warn!("Cancel for child {child_id} not sent: {e}");
                if let Some(record) = self.parents.get_mut(&primary_id) {
                    let _ = record.ledger.reject_cancel(child_id.as_str());
                }
            }
        }
    }

    fn on_child_event(&mut self, event: &OrderEventAny) {
        let child_id = event.client_order_id();
        let Some(primary_id) = self.child_parent.get(&child_id).copied() else {
            log::warn!("Event for non-child order {child_id} ignored");
            return;
        };
        let Some(record) = self.parents.get_mut(&primary_id) else { return };
        match apply_child_event(&mut record.ledger, record.precision, event) {
            Ok(true) if !record.envelope_closed => {
                log::warn!("Child {child_id} ended abnormally; cancelling parent {primary_id}");
                self.cancel_parent(primary_id);
            }
            Ok(_) => {
                let replace = matches!(event, OrderEventAny::Canceled(_))
                    && record.replacing.is_some_and(|(id, _)| id == child_id);
                self.maybe_finish(primary_id);
                // Only a cancel the policy asked for is followed up at once. Anything else
                // waits for the timer, so an unfilled immediate child cannot loop.
                if replace && let Err(e) = self.evaluate(primary_id) {
                    log::error!("Parent {primary_id} not continued: {e}");
                }
            }
            Err(e) => {
                log::error!("Parent {primary_id} rejected event on {child_id}: {e}");
                self.maybe_finish(primary_id);
            }
        }
    }

    /// Close the envelope and stop scheduling once the ledger is terminal.
    fn maybe_finish(&mut self, primary_id: ClientOrderId) {
        let Some(record) = self.parents.get_mut(&primary_id) else { return };
        let done = matches!(record.ledger.state(), ParentState::Completed | ParentState::Cancelled);
        if !done || record.finished {
            self.publish_report(primary_id);
            return;
        }
        // Seal the ledger: a closed parent never trades again.
        record.ledger.cancel();
        record.finished = true;
        let close = !record.envelope_closed;
        record.envelope_closed = true;
        let instrument_id = record.instrument_id;
        self.release_feeds(instrument_id);
        let core = ExecutionAlgorithmNative::exec_algorithm_core_mut(self);
        if core.clock_mut().timer_names().contains(&primary_id.as_str()) {
            core.clock_mut().cancel_timer(primary_id.as_str());
        }
        if close
            && let Err(e) = self.close_envelope(primary_id)
        {
            log::error!("Failed to close envelope {primary_id}: {e}");
        }
        self.publish_report(primary_id);
    }

    fn close_envelope(&mut self, primary_id: ClientOrderId) -> anyhow::Result<()> {
        let Some(primary) = self.cached_order(&primary_id) else { return Ok(()) };
        if primary.is_closed() {
            return Ok(());
        }
        let event = OrderEventAny::Canceled(self.generate_order_canceled(&primary));
        ExecutionAlgorithmNative::exec_algorithm_core(self)
            .cache_rc()
            .borrow_mut()
            .update_order(&event)?;
        msgbus::publish_order_event(
            format!("events.order.{}", primary.strategy_id()).into(),
            &event,
        );
        Ok(())
    }

    /// Stop new children, cancel working ones and close the envelope.
    fn cancel_parent(&mut self, primary_id: ClientOrderId) {
        let Some(record) = self.parents.get_mut(&primary_id) else { return };
        let live: Vec<ClientOrderId> = record.ledger.children()
            .filter(|(_, c)| matches!(c.state, ChildState::PendingSubmit | ChildState::Working))
            .map(|(id, _)| ClientOrderId::new(id))
            .collect();
        record.ledger.cancel();
        let close = !record.envelope_closed;
        record.envelope_closed = true;
        if close
            && let Err(e) = self.close_envelope(primary_id)
        {
            log::error!("Failed to close envelope {primary_id}: {e}");
        }
        self.request_cancels(primary_id, &live);
        self.maybe_finish(primary_id);
    }
}

impl DataActor for XiParentAlgorithm {
    fn on_start(&mut self) -> anyhow::Result<()> {
        ExecutionAlgorithm::on_start(self)
    }

    fn on_time_event(&mut self, event: &TimeEvent) -> anyhow::Result<()> {
        ExecutionAlgorithm::on_time_event(self, event)
    }

    fn on_quote(&mut self, quote: &QuoteTick) -> anyhow::Result<()> {
        for record in self.parents.values_mut().filter(|r| !r.finished) {
            if let Some(signals) = &mut record.signals {
                signals.on_quote(quote);
            }
        }
        Ok(())
    }

    fn on_trade(&mut self, tick: &TradeTick) -> anyhow::Result<()> {
        for record in self.parents.values_mut() {
            if !record.finished
                && let Some(signals) = &mut record.signals
            {
                signals.on_trade(tick);
            }
            if !record.finished
                && record.instrument_id == tick.instrument_id
                && record.plan.policy.needs_trades()
                && tick.ts_event.as_u64() >= record.start_ns
            {
                let volume = market_atoms(tick.size, record.precision);
                record.market_volume = record.market_volume.saturating_add(volume);
            }
        }
        Ok(())
    }

    fn on_reset(&mut self) -> anyhow::Result<()> {
        ExecutionAlgorithm::on_reset(self)
    }
}

nautilus_execution_algorithm!(XiParentAlgorithm, {
    fn on_start(&mut self) -> anyhow::Result<()> {
        let id = self.id();
        let open: Vec<OrderAny> = ExecutionAlgorithmNative::exec_algorithm_core(self)
            .cache_ref()
            .orders_for_exec_algorithm(&id, None, None, None, None, None)
            .iter()
            .filter(|o| o.is_primary() && !o.is_closed())
            .map(|o| (*o).clone())
            .collect();
        for envelope in open {
            // A parent that cannot be explained is left untouched for the operator.
            if let Err(e) = self.recover(&envelope) {
                log::error!("Parent {} not recovered: {e}", envelope.client_order_id());
            }
        }
        Ok(())
    }

    fn on_order(&mut self, order: OrderAny) -> anyhow::Result<()> {
        let primary_id = order.client_order_id();
        if self.parents.contains_key(&primary_id) {
            anyhow::bail!("Parent {primary_id} already active");
        }
        let plan = match self.plan(&order) {
            Ok(plan) => plan,
            Err(reason) => return self.deny_order(&order, Ustr::from(reason)),
        };
        let precision = order.quantity().precision;
        let ledger = Parent::new(atoms(order.quantity(), precision)?).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        {
            let cache_rc = ExecutionAlgorithmNative::exec_algorithm_core(self).cache_rc();
            let mut cache = cache_rc.borrow_mut();
            if !cache.order_exists(&primary_id) {
                cache.add_order(order.clone(), None, None, false)?;
            }
        }
        self.register(&order, ledger, Decisions::new(), plan)?;
        self.publish_report(primary_id);
        self.evaluate(primary_id)
    }

    fn on_time_event(&mut self, event: &TimeEvent) -> anyhow::Result<()> {
        self.evaluate(ClientOrderId::new(event.name))
    }

    fn on_reset(&mut self) -> anyhow::Result<()> {
        self.unsubscribe_all_strategy_events();
        ExecutionAlgorithmNative::exec_algorithm_core_mut(self).reset();
        self.parents.clear();
        self.child_parent.clear();
        self.quote_feeds.clear();
        self.trade_feeds.clear();
        self.book_feeds.clear();
        Ok(())
    }

    fn on_order_accepted(&mut self, event: OrderAccepted) {
        self.on_child_event(&OrderEventAny::Accepted(event));
    }

    fn on_order_pending_cancel(&mut self, event: OrderPendingCancel) {
        self.on_child_event(&OrderEventAny::PendingCancel(event));
    }

    fn on_order_cancel_rejected(&mut self, event: OrderCancelRejected) {
        self.on_child_event(&OrderEventAny::CancelRejected(event));
    }

    fn on_algo_order_filled(&mut self, event: OrderFilled) {
        self.on_child_event(&OrderEventAny::Filled(event));
    }

    fn on_order_fill_voided(&mut self, event: &OrderFillVoided) {
        self.on_child_event(&OrderEventAny::FillVoided(event.clone()));
    }

    fn on_algo_order_canceled(&mut self, event: OrderCanceled) {
        let id = event.client_order_id;
        if let Some(record) = self.parents.get(&id) {
            // Our own close also produces this event; only react to external cancels.
            if !record.envelope_closed {
                if let Some(record) = self.parents.get_mut(&id) {
                    record.envelope_closed = true;
                }
                self.cancel_parent(id);
            }
        } else {
            self.on_child_event(&OrderEventAny::Canceled(event));
        }
    }

    fn on_order_denied(&mut self, event: OrderDenied) {
        self.on_child_event(&OrderEventAny::Denied(event));
    }

    fn on_order_rejected(&mut self, event: OrderRejected) {
        self.on_child_event(&OrderEventAny::Rejected(event));
    }

    fn on_order_expired(&mut self, event: OrderExpired) {
        self.on_child_event(&OrderEventAny::Expired(event));
    }
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decision_tags_read_back_exactly_with_and_without_pressure() {
        // Written before market signals existed; such parents must still be replayed.
        let old = "twap;1;1000;99;none;5;10;400";
        let record = DecisionRecord::parse(old).unwrap();
        assert_eq!((record.ask, record.pressure), (None, None));
        assert_eq!(record.tag().as_str(), format!("{DECISION_TAG}{old}"));
        for pressure in [
            Pressure { warm: true, book: Some(-2500), trades: None },
            Pressure { warm: false, book: None, trades: Some(10_000) },
        ] {
            let record = DecisionRecord { pressure: Some(pressure), ..record.clone() };
            assert_eq!(DecisionRecord::parse(record.tag().strip_prefix(DECISION_TAG).unwrap()), Some(record));
        }
        for bad in ["twap;1;1000;99;none;5;10", "twap;1;1000;99;none;5;10;400;true", "twap;1;1000;99;none;5;10;400;yes;1;1"] {
            assert_eq!(DecisionRecord::parse(bad), None, "{bad}");
        }
    }
}
