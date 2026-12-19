//! PROTOTYPE: Xi-owned parent order hosted inside a native execution algorithm.
//!
//! Hybrid model under evaluation for M3:
//! - The Xi [`Parent`] ledger is the authority for the parent: original target,
//!   reservations, fills and lifecycle state.
//! - Children are ordinary native orders. They pass through the native risk engine,
//!   cache, matching and position accounting, attributed to the submitting strategy.
//! - The native primary order is only an envelope that carries the parent request
//!   into the algorithm. It is never sent to a venue, and its quantity is never
//!   reduced (`reduce_primary = false`), so it keeps the original target.
//! - When the ledger reaches a terminal state, the envelope is closed locally with
//!   `OrderCanceled`, the only local terminal transition the native model offers.
//!   Read the parent outcome from Xi reports, not from the envelope status.
//!
//! Scheduling policy here is deliberately minimal (one working child at a time,
//! fixed slice size, fixed interval). Not yet covered: parent state recovery after
//! restart, parent amendment, children on other instruments or venues, and
//! `OrderFillVoided` / `OrderUpdated` reconciliation.
//!
//! Primary order parameters (`exec_algorithm_params`):
//! - `xi_slice_qty`: child size in instrument quantity units (required).
//! - `xi_interval_secs`: whole seconds between slice attempts (default 1).

use std::{cell::RefCell, collections::BTreeMap, fmt::Debug, rc::Rc, time::Duration};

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
        OrderAccepted, OrderCanceled, OrderDenied, OrderEventAny, OrderExpired, OrderFilled,
        OrderRejected,
    },
    identifiers::ClientOrderId,
    orders::{Order, OrderAny},
    types::Quantity,
};

use crate::{
    native_parent::decimal_atoms,
    parent::{ChildState, Parent, ParentState},
};

const SLICE_PARAM: &str = "xi_slice_qty";
const INTERVAL_PARAM: &str = "xi_interval_secs";

/// Externally observable parent outcome, keyed by the envelope client order ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentReport {
    pub target: u64,
    pub filled: u128,
    pub children: usize,
    pub state: ParentState,
}

pub type ParentReports = Rc<RefCell<BTreeMap<ClientOrderId, ParentReport>>>;

#[derive(Debug)]
struct ParentRecord {
    ledger: Parent,
    precision: u8,
    slice: u64,
    /// Set once the envelope is closed, by Xi completion or by the strategy's cancel.
    envelope_closed: bool,
    finished: bool,
}

#[derive(Debug)]
pub struct XiParentAlgorithm {
    core: ExecutionAlgorithmCore,
    parents: BTreeMap<ClientOrderId, ParentRecord>,
    child_parent: BTreeMap<ClientOrderId, ClientOrderId>,
    reports: ParentReports,
}

impl XiParentAlgorithm {
    #[must_use]
    pub fn new(config: ExecutionAlgorithmConfig) -> Self {
        Self {
            core: ExecutionAlgorithmCore::new(config),
            parents: BTreeMap::new(),
            child_parent: BTreeMap::new(),
            reports: Rc::default(),
        }
    }

    /// Shared view of parent outcomes; clone before handing the algorithm to an engine.
    #[must_use]
    pub fn reports(&self) -> ParentReports {
        Rc::clone(&self.reports)
    }

    fn atoms(quantity: Quantity, precision: u8) -> anyhow::Result<u64> {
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

    fn publish_report(&self, primary_id: ClientOrderId) {
        if let Some(record) = self.parents.get(&primary_id) {
            let ledger = &record.ledger;
            self.reports.borrow_mut().insert(primary_id, ParentReport {
                target: ledger.target(),
                filled: ledger.filled(),
                children: ledger.children().count(),
                state: ledger.state(),
            });
        }
    }

    fn cached_order(&self, id: &ClientOrderId) -> Option<OrderAny> {
        ExecutionAlgorithmNative::exec_algorithm_core(self)
            .cache_ref()
            .order(id)
            .map(|o| o.clone())
    }

    /// Submit the next child when the parent is active and has no working child.
    fn try_slice(&mut self, primary_id: ClientOrderId) -> anyhow::Result<()> {
        let Some(record) = self.parents.get(&primary_id) else { return Ok(()) };
        let ledger = &record.ledger;
        if ledger.state() != ParentState::Active
            || ledger.children().any(|(_, c)| c.state != ChildState::Terminal)
        {
            return Ok(());
        }
        let available = u64::try_from(ledger.available().max(0))?;
        let atoms = record.slice.min(available);
        if atoms == 0 {
            return Ok(());
        }
        let precision = record.precision;
        let quantity = Self::quantity(atoms, precision)?;
        let Some(mut primary) = self.cached_order(&primary_id) else {
            anyhow::bail!("envelope {primary_id} missing from cache");
        };

        // Never reduce the primary: it keeps the original target.
        let (tif, reduce_only) = (primary.time_in_force(), primary.is_reduce_only());
        let (expire, post_only, price) = (primary.expire_time(), primary.is_post_only(), primary.price());
        let child: OrderAny = match (primary.order_type(), price) {
            (OrderType::Market, _) => self
                .spawn_market(&mut primary, quantity, tif, reduce_only, None, false)?
                .into(),
            (OrderType::Limit, Some(price)) => self
                .spawn_limit(&mut primary, quantity, price, tif, expire, post_only,
                    reduce_only, None, None, None, false)?
                .into(),
            (other, _) => anyhow::bail!("unsupported envelope order type {other:?}"),
        };
        let child_id = child.client_order_id();

        // Reserve before dispatch so reports arriving during submission find the child.
        let record = self.parents.get_mut(&primary_id).expect("record exists");
        record.ledger.reserve(child_id.to_string(), atoms)
            .map_err(|e| anyhow::anyhow!("reserve {child_id}: {e:?}"))?;
        self.child_parent.insert(child_id, primary_id);

        if let Err(e) = self.submit_order(child, None, None) {
            // Errors are raised before the command is dispatched: definitely not sent.
            log::warn!("Child {child_id} not submitted: {e}");
            self.child_terminal(child_id);
        }
        Ok(())
    }

    fn child_terminal(&mut self, child_id: ClientOrderId) {
        let Some(primary_id) = self.child_parent.get(&child_id).copied() else { return };
        if let Some(record) = self.parents.get_mut(&primary_id) {
            let _ = record.ledger.confirm_terminal(child_id.as_str());
        }
        self.maybe_finish(primary_id);
    }

    /// Close the envelope and stop scheduling once the ledger is terminal.
    fn maybe_finish(&mut self, primary_id: ClientOrderId) {
        let Some(record) = self.parents.get(&primary_id) else { return };
        let state = record.ledger.state();
        let done = matches!(state, ParentState::Completed | ParentState::Cancelled);
        if !done || record.finished {
            self.publish_report(primary_id);
            return;
        }
        let close = !record.envelope_closed;
        if let Some(record) = self.parents.get_mut(&primary_id) {
            record.finished = true;
            record.envelope_closed = true;
        }
        let core = ExecutionAlgorithmNative::exec_algorithm_core_mut(self);
        if core.clock_mut().timer_names().contains(&primary_id.as_str()) {
            core.clock_mut().cancel_timer(primary_id.as_str());
        }
        self.publish_report(primary_id);
        if close
            && let Err(e) = self.close_envelope(primary_id)
        {
            log::error!("Failed to close envelope {primary_id}: {e}");
        }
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

    /// Strategy cancelled the envelope: stop new children and cancel working ones.
    fn cancel_parent(&mut self, primary_id: ClientOrderId) {
        let Some(record) = self.parents.get_mut(&primary_id) else { return };
        record.envelope_closed = true;
        let live: Vec<ClientOrderId> = record.ledger.children()
            .filter(|(_, c)| matches!(c.state, ChildState::PendingSubmit | ChildState::Working))
            .map(|(id, _)| ClientOrderId::new(id))
            .collect();
        record.ledger.cancel();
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
    fn on_time_event(&mut self, event: &TimeEvent) -> anyhow::Result<()> {
        ExecutionAlgorithm::on_time_event(self, event)
    }

    fn on_reset(&mut self) -> anyhow::Result<()> {
        ExecutionAlgorithm::on_reset(self)
    }
}

nautilus_execution_algorithm!(XiParentAlgorithm, {
    fn on_order(&mut self, order: OrderAny) -> anyhow::Result<()> {
        let primary_id = order.client_order_id();
        if self.parents.contains_key(&primary_id) {
            anyhow::bail!("Parent {primary_id} already active");
        }
        if !matches!(order.order_type(), OrderType::Market | OrderType::Limit) {
            return self.deny_order(&order, Ustr::from("XI_UNSUPPORTED_PARENT_ORDER_TYPE"));
        }
        let precision = order.quantity().precision;
        // Exact decimal parsing; a slice finer than the instrument precision is refused.
        let slice = Self::param(&order, SLICE_PARAM)
            .and_then(|v| decimal_atoms(v.as_str(), precision).ok())
            .filter(|atoms| *atoms > 0);
        let Some(slice) = slice else {
            return self.deny_order(&order, Ustr::from("XI_INVALID_SLICE_QTY"));
        };
        let interval = match Self::param(&order, INTERVAL_PARAM) {
            None => 1,
            Some(v) => match v.as_str().parse::<u64>() {
                Ok(secs) if secs > 0 => secs,
                _ => return self.deny_order(&order, Ustr::from("XI_INVALID_INTERVAL")),
            },
        };
        let target = Self::atoms(order.quantity(), precision)?;
        let ledger = Parent::new(target).map_err(|e| anyhow::anyhow!("{e:?}"))?;

        {
            let cache_rc = ExecutionAlgorithmNative::exec_algorithm_core(self).cache_rc();
            let mut cache = cache_rc.borrow_mut();
            if !cache.order_exists(&primary_id) {
                cache.add_order(order.clone(), None, None, false)?;
            }
        }
        ExecutionAlgorithmNative::exec_algorithm_core_mut(self)
            .clock_mut()
            .set_timer(primary_id.as_str(), Duration::from_secs(interval), None, None, None, None, None)?;
        self.parents.insert(primary_id, ParentRecord {
            ledger, precision, slice, envelope_closed: false, finished: false,
        });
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
        let child_id = event.client_order_id;
        if let Some(primary_id) = self.child_parent.get(&child_id).copied()
            && let Some(record) = self.parents.get_mut(&primary_id)
        {
            let _ = record.ledger.acknowledge(child_id.as_str());
        }
    }

    fn on_algo_order_filled(&mut self, event: OrderFilled) {
        let child_id = event.client_order_id;
        let Some(primary_id) = self.child_parent.get(&child_id).copied() else {
            log::warn!("Fill for non-child order {child_id} ignored");
            return;
        };
        let Some(record) = self.parents.get_mut(&primary_id) else { return };
        let applied = Self::atoms(event.last_qty, record.precision).and_then(|atoms| {
            let report_id = format!("{child_id}:{}", event.trade_id);
            record.ledger.fill(report_id, child_id.as_str(), atoms)
                .map_err(|e| anyhow::anyhow!("{e:?}"))
        });
        if let Err(e) = applied {
            log::error!("Parent {primary_id} rejected fill on {child_id}: {e}");
        }
        self.maybe_finish(primary_id);
    }

    fn on_algo_order_canceled(&mut self, event: OrderCanceled) {
        let id = event.client_order_id;
        if let Some(record) = self.parents.get(&id) {
            // Our own completion closes the envelope too; only react to external cancels.
            if !record.envelope_closed {
                self.cancel_parent(id);
            }
        } else {
            self.child_terminal(id);
        }
    }

    fn on_order_denied(&mut self, event: OrderDenied) {
        self.child_terminal(event.client_order_id);
    }

    fn on_order_rejected(&mut self, event: OrderRejected) {
        self.child_terminal(event.client_order_id);
    }

    fn on_order_expired(&mut self, event: OrderExpired) {
        self.child_terminal(event.client_order_id);
    }
});
