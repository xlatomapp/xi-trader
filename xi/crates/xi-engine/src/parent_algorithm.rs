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
//! Child policy is deliberately minimal (one working child at a time, fixed slice,
//! fixed interval): `Take` for market slices, `Make` for limit slices, `FinishUp`
//! for a final residual smaller than a slice. A denied or rejected child cancels
//! the parent instead of retrying. A closed parent never trades again; a correction
//! arriving later is applied and reported, and any shortfall is left to the strategy.
//!
//! Not covered: parent amendment (native modify of an envelope is denied; cancel
//! and submit a new parent), children on other instruments or venues, repricing,
//! and a pluggable child policy.
//!
//! Primary order parameters (`exec_algorithm_params`):
//! - `xi_slice_qty`: child size in instrument quantity units (required, exact).
//! - `xi_interval_secs`: whole seconds between slice attempts (default 1).

use std::{collections::BTreeMap, fmt::Debug, time::Duration};

use nautilus_common::{
    actor::{DataActor, DataActorNative},
    msgbus,
    timer::TimeEvent,
};
use nautilus_trading::{
    ExecutionAlgorithm, ExecutionAlgorithmConfig, ExecutionAlgorithmCore,
    algorithm::ExecutionAlgorithmNative, nautilus_execution_algorithm,
};
use ustr::Ustr;
use xi_model::{
    enums::OrderType,
    events::{
        OrderAccepted, OrderCanceled, OrderDenied, OrderEventAny, OrderExpired, OrderFillVoided,
        OrderFilled, OrderRejected,
    },
    identifiers::{ClientOrderId, StrategyId},
    orders::{Order, OrderAny},
    types::Quantity,
};

use crate::{
    native_parent::decimal_atoms,
    parent::{ChildIntent, ChildState, Parent, ParentState},
};

const SLICE_PARAM: &str = "xi_slice_qty";
const INTERVAL_PARAM: &str = "xi_interval_secs";
const INTENT_TAG: &str = "xi:intent=";
const REPLACES_TAG: &str = "xi:replaces=";

/// Message bus topic on which parent reports for a strategy are published.
#[must_use]
pub fn report_topic(strategy_id: StrategyId) -> String {
    format!("xi.parent.{strategy_id}")
}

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
}

impl ParentReport {
    fn new(envelope: &OrderAny, ledger: &Parent, closed: bool) -> Self {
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
    let value = rust_decimal::Decimal::from_i128_with_scale(i128::from(atoms), u32::from(precision));
    Quantity::from_decimal_dp(value, precision).map_err(|e| anyhow::anyhow!("{e}"))
}

fn param(order: &OrderAny, key: &str) -> Option<Ustr> {
    order.exec_algorithm_params().and_then(|p| p.get(&Ustr::from(key)).copied())
}

/// Validated envelope parameters, or the denial reason.
fn parse_params(order: &OrderAny) -> Result<(u64, u64), &'static str> {
    if !matches!(order.order_type(), OrderType::Market | OrderType::Limit) {
        return Err("XI_UNSUPPORTED_PARENT_ORDER_TYPE");
    }
    let precision = order.quantity().precision;
    // Exact decimal parsing; a slice finer than the instrument precision is refused.
    let slice = param(order, SLICE_PARAM)
        .and_then(|v| decimal_atoms(v.as_str(), precision).ok())
        .filter(|atoms| *atoms > 0)
        .ok_or("XI_INVALID_SLICE_QTY")?;
    let interval = match param(order, INTERVAL_PARAM) {
        None => 1,
        Some(v) => match v.as_str().parse::<u64>() {
            Ok(secs) if secs > 0 => secs,
            _ => return Err("XI_INVALID_INTERVAL"),
        },
    };
    Ok((slice, interval))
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

fn rebuild_ledger(envelope: &OrderAny, children: &[OrderAny]) -> anyhow::Result<Parent> {
    let precision = envelope.quantity().precision;
    let mut ledger = Parent::new(atoms(envelope.quantity(), precision)?)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    // Merge child histories in event-time order; at equal times, child events
    // precede envelope events (completion closes the envelope after the last fill).
    let mut events: Vec<(u64, u8, usize, usize, &OrderEventAny)> = Vec::new();
    for (i, child) in children.iter().enumerate() {
        if child.exec_spawn_id() != Some(envelope.client_order_id()) || child.is_primary() {
            anyhow::bail!("{} is not a child of {}", child.client_order_id(), envelope.client_order_id());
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
    Ok(ledger)
}

/// Rebuild a parent from the native envelope and its children's event history.
///
/// # Errors
///
/// Returns an error if the history cannot be explained by the ledger rules, such as
/// a child without an intent tag, an inexact quantity, or a conflicting fill.
pub fn replay_parent(envelope: &OrderAny, children: &[OrderAny]) -> anyhow::Result<ParentReport> {
    let ledger = rebuild_ledger(envelope, children)?;
    Ok(ParentReport::new(envelope, &ledger, envelope.is_closed()))
}

#[derive(Debug)]
struct ParentRecord {
    ledger: Parent,
    precision: u8,
    slice: u64,
    strategy_id: StrategyId,
    /// Set once the envelope is closed, by Xi completion or by the strategy's cancel.
    envelope_closed: bool,
    finished: bool,
}

#[derive(Debug)]
pub struct XiParentAlgorithm {
    core: ExecutionAlgorithmCore,
    parents: BTreeMap<ClientOrderId, ParentRecord>,
    child_parent: BTreeMap<ClientOrderId, ClientOrderId>,
}

impl XiParentAlgorithm {
    #[must_use]
    pub fn new(config: ExecutionAlgorithmConfig) -> Self {
        Self {
            core: ExecutionAlgorithmCore::new(config),
            parents: BTreeMap::new(),
            child_parent: BTreeMap::new(),
        }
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
        let report = ParentReport::new(&envelope, &record.ledger, record.envelope_closed);
        msgbus::publish_any(report_topic(record.strategy_id).into(), &report);
    }

    fn register(&mut self, envelope: &OrderAny, ledger: Parent, slice: u64, interval: u64) -> anyhow::Result<()> {
        let primary_id = envelope.client_order_id();
        for (child, _) in ledger.children() {
            self.child_parent.insert(ClientOrderId::new(child), primary_id);
        }
        ExecutionAlgorithmNative::exec_algorithm_core_mut(self)
            .clock_mut()
            .set_timer(primary_id.as_str(), Duration::from_secs(interval), None, None, None, None, None)?;
        self.parents.insert(primary_id, ParentRecord {
            ledger,
            precision: envelope.quantity().precision,
            slice,
            strategy_id: envelope.strategy_id(),
            envelope_closed: false,
            finished: false,
        });
        Ok(())
    }

    /// Resume an open envelope owned by this algorithm from the native cache.
    fn recover(&mut self, envelope: &OrderAny) -> anyhow::Result<()> {
        let primary_id = envelope.client_order_id();
        let (slice, interval) = parse_params(envelope).map_err(|r| anyhow::anyhow!(r))?;
        let children: Vec<OrderAny> = ExecutionAlgorithmNative::exec_algorithm_core(self)
            .cache_ref()
            .orders_for_exec_spawn(&primary_id)
            .iter()
            .filter(|o| !o.is_primary())
            .map(|o| (*o).clone())
            .collect();
        let ledger = rebuild_ledger(envelope, &children)?;
        self.subscribe_to_strategy_events(envelope.strategy_id());
        self.register(envelope, ledger, slice, interval)?;
        log::info!("Recovered parent {primary_id} with {} children", children.len());
        self.maybe_finish(primary_id);
        self.try_slice(primary_id)
    }

    /// Submit the next child when the parent is active and has no working child.
    fn try_slice(&mut self, primary_id: ClientOrderId) -> anyhow::Result<()> {
        let Some(record) = self.parents.get(&primary_id) else { return Ok(()) };
        let ledger = &record.ledger;
        if record.finished
            || ledger.state() != ParentState::Active
            || ledger.children().any(|(_, c)| c.state != ChildState::Terminal)
        {
            return Ok(());
        }
        let available = u64::try_from(ledger.available().max(0))?;
        let atoms = record.slice.min(available);
        if atoms == 0 {
            return Ok(());
        }
        let residual = atoms == available && atoms < record.slice && ledger.children().next().is_some();
        let child_quantity = quantity(atoms, record.precision)?;
        let Some(mut primary) = self.cached_order(&primary_id) else {
            anyhow::bail!("envelope {primary_id} missing from cache");
        };

        let intent = match primary.order_type() {
            _ if residual => ChildIntent::FinishUp,
            OrderType::Market => ChildIntent::Take,
            _ => ChildIntent::Make,
        };
        let mut tags = primary.tags().map(<[Ustr]>::to_vec).unwrap_or_default();
        tags.extend(intent_tags(&intent));
        let tags = Some(tags);
        // Never reduce the primary: it keeps the original target.
        let (tif, reduce_only) = (primary.time_in_force(), primary.is_reduce_only());
        let (expire, post_only, price) = (primary.expire_time(), primary.is_post_only(), primary.price());
        let child: OrderAny = match (primary.order_type(), price) {
            (OrderType::Market, _) => self
                .spawn_market(&mut primary, child_quantity, tif, reduce_only, tags, false)?
                .into(),
            (OrderType::Limit, Some(price)) => self
                .spawn_limit(&mut primary, child_quantity, price, tif, expire, post_only,
                    reduce_only, None, None, tags, false)?
                .into(),
            (other, _) => anyhow::bail!("unsupported envelope order type {other:?}"),
        };
        let child_id = child.client_order_id();

        // Reserve from the child's own initialization event before dispatch, through the
        // same path replay uses, so reports arriving during submission find the child.
        let record = self.parents.get_mut(&primary_id).expect("record exists");
        let init = child.events().into_iter().next().cloned()
            .ok_or_else(|| anyhow::anyhow!("child {child_id} has no initialization event"))?;
        apply_child_event(&mut record.ledger, record.precision, &init)?;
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
            Ok(_) => self.maybe_finish(primary_id),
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
        for child_id in live {
            if let Some(mut order) = self.cached_order(&child_id)
                && let Err(e) = self.cancel_order(&mut order, None)
            {
                log::warn!("Cancel for child {child_id} not sent: {e}");
            }
        }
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
        let (slice, interval) = match parse_params(&order) {
            Ok(params) => params,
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
        self.register(&order, ledger, slice, interval)?;
        self.publish_report(primary_id);
        self.try_slice(primary_id)
    }

    fn on_time_event(&mut self, event: &TimeEvent) -> anyhow::Result<()> {
        self.try_slice(ClientOrderId::new(event.name))
    }

    fn on_reset(&mut self) -> anyhow::Result<()> {
        self.unsubscribe_all_strategy_events();
        ExecutionAlgorithmNative::exec_algorithm_core_mut(self).reset();
        self.parents.clear();
        self.child_parent.clear();
        Ok(())
    }

    fn on_order_accepted(&mut self, event: OrderAccepted) {
        self.on_child_event(&OrderEventAny::Accepted(event));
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
