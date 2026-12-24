//! TQQQ/SQQQ rotation on a Markov forecast of QQQ, executed through Xi parents.
//!
//! Shortly before each session opens the strategy forecasts it from daily closes up to the
//! previous session, and holds the bull ETF, the bear ETF or cash. Parents carry the
//! session open as `xi_start_at_ns`, so nothing trades before the open or on a quote from
//! before it. The ETF being left is sold completely before the other is bought. Whatever
//! has not finished shortly before the close is cancelled, and the next decision starts
//! from the positions actually held.
//!
//! A session is skipped, keeping current positions, when the previous session's bar is
//! missing for any instrument, when there is too little history, or when a parent is still
//! open. A position already in the target is kept as it is, without resizing.

use std::{cell::RefCell, collections::BTreeMap, fmt::Debug, rc::Rc, time::Duration};

use indexmap::IndexMap;
use nautilus_common::{
    actor::DataActor,
    msgbus::{self, ShareableMessageHandler},
    timer::TimeEvent,
};
use nautilus_trading::{Strategy, StrategyConfig, StrategyCore, nautilus_strategy};
use rust_decimal::{Decimal, RoundingStrategy, prelude::ToPrimitive};
use ustr::Ustr;
use xi_engine::{
    parent::ParentState,
    parent_algorithm::{ParentReport, report_topic},
};
use xi_model::{
    data::Bar,
    enums::OrderSide,
    identifiers::{ClientOrderId, ExecAlgorithmId, InstrumentId, StrategyId},
    instruments::Instrument,
    orders::Order,
    types::Quantity,
};

use crate::{
    daily::{Calendar, History, daily_bar_type},
    markov::{Forecast, Model},
};

const DECIDE: &str = "xi-rotation-decide";
const WIND_DOWN: &str = "xi-rotation-wind-down";
const CHECK: &str = "xi-rotation-check";
const NANOS_PER_SEC: u64 = 1_000_000_000;

/// Message bus topic on which a rotation strategy publishes each [`RotationDecision`].
#[must_use]
pub fn decision_topic(strategy_id: StrategyId) -> String {
    format!("xi.rotation.{strategy_id}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Bull,
    Bear,
    Cash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    /// The previous session's bar is missing or contradictory for this instrument.
    MissingBar(InstrumentId),
    NotEnoughHistory,
    /// A parent from an earlier session has not ended.
    ParentOpen,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotationDecision {
    /// Session the decision is for.
    pub session: usize,
    /// Last session whose data it used.
    pub cutoff: usize,
    pub decided_ns: u64,
    pub outcome: Result<Target, Skip>,
    pub forecast: Option<Forecast>,
}

#[derive(Debug, Clone)]
pub struct RotationConfig {
    pub strategy_id: StrategyId,
    pub algorithm_id: ExecAlgorithmId,
    /// Instrument the forecast is made on. It is never traded.
    pub signal: InstrumentId,
    pub bull: InstrumentId,
    pub bear: InstrumentId,
    pub calendar: Calendar,
    pub model: Model,
    /// Probability of up minus down needed to hold an ETF rather than cash.
    pub min_edge: f64,
    /// Share of free cash to spend on a purchase. The rest absorbs an opening gap, since a
    /// purchase before the open is sized on the previous close.
    pub allocation: Decimal,
    /// How long before the open to decide.
    pub decide_before_open_secs: u64,
    /// How long before the close to cancel unfinished parents.
    pub stop_before_close_secs: u64,
    /// Parent parameters (policy and its options).
    pub execution: Vec<(String, String)>,
}

impl RotationConfig {
    /// Defaults: decide 5 minutes before the open, work each parent as an aggressive
    /// 10-minute TWAP, stop 5 minutes before the close.
    #[must_use]
    pub fn new(signal: InstrumentId, bull: InstrumentId, bear: InstrumentId, calendar: Calendar) -> Self {
        let execution = [("xi_policy", "twap"), ("xi_horizon_secs", "600"), ("xi_slices", "10"), ("xi_urgency", "aggressive")];
        Self {
            strategy_id: StrategyId::from("XI-ROTATION-001"),
            algorithm_id: ExecAlgorithmId::from("XI-PARENT"),
            signal,
            bull,
            bear,
            calendar,
            model: Model::default(),
            min_edge: 0.05,
            allocation: Decimal::new(80, 2),
            decide_before_open_secs: 300,
            stop_before_close_secs: 300,
            execution: execution.map(|(k, v)| (k.to_owned(), v.to_owned())).to_vec(),
        }
    }

    fn validate(&self) -> anyhow::Result<()> {
        self.model.validate()?;
        anyhow::ensure!(self.signal != self.bull && self.signal != self.bear && self.bull != self.bear,
            "signal, bull and bear must be different instruments");
        anyhow::ensure!(self.bull.venue == self.bear.venue, "bull and bear must share a venue");
        anyhow::ensure!(self.allocation > Decimal::ZERO && self.allocation <= Decimal::ONE, "allocation must be in (0, 1]");
        anyhow::ensure!(self.min_edge.is_finite() && self.min_edge >= 0.0, "min_edge must be non-negative");
        anyhow::ensure!(self.decide_before_open_secs > 0, "the decision must come before the open");
        let (lead, stop) = (self.decide_before_open_secs * NANOS_PER_SEC, self.stop_before_close_secs * NANOS_PER_SEC);
        let sessions = self.calendar.sessions();
        anyhow::ensure!(sessions.iter().all(|s| s.close_ns - s.open_ns > stop), "a session is too short to trade");
        anyhow::ensure!(sessions.windows(2).all(|w| w[1].open_ns - w[0].close_ns > lead),
            "the decision must come after the previous close");
        Ok(())
    }

    /// The decision for the session after `cutoff`, from closes up to `cutoff` only.
    pub fn decide(&self, history: &History, cutoff: usize) -> (Result<Target, Skip>, Option<Forecast>) {
        for id in [self.signal, self.bull, self.bear] {
            if history.close(id, cutoff).is_none() {
                return (Err(Skip::MissingBar(id)), None);
            }
        }
        let Some(forecast) = self.model.forecast(&history.closes_through(self.signal, cutoff), cutoff) else {
            return (Err(Skip::NotEnoughHistory), None);
        };
        let target = match forecast.edge() {
            edge if edge > self.min_edge => Target::Bull,
            edge if edge < -self.min_edge => Target::Bear,
            _ => Target::Cash,
        };
        (Ok(target), Some(forecast))
    }
}

/// What to do next, by index: 0 is the bull ETF and 1 the bear ETF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Sell(usize),
    Buy(usize),
    /// This position should be gone but its sale ended short, or it is negative.
    Blocked(usize),
    Done,
}

/// The next step once no parent is open, given positions held and ETFs already ordered
/// this session. Never buys while the other ETF is held.
fn next_step(target: Target, held: [Decimal; 2], ordered: [bool; 2]) -> Step {
    let target = match target {
        Target::Bull => Some(0),
        Target::Bear => Some(1),
        Target::Cash => None,
    };
    if let Some(i) = [0, 1].into_iter().find(|i| Some(*i) != target && !held[*i].is_zero()) {
        return if ordered[i] || held[i] < Decimal::ZERO { Step::Blocked(i) } else { Step::Sell(i) };
    }
    match target {
        Some(i) if held[i].is_zero() && !ordered[i] => Step::Buy(i),
        _ => Step::Done,
    }
}

/// The rotation being carried out in the current session.
#[derive(Debug)]
struct Rotation {
    session: usize,
    target: Target,
    /// Instruments already ordered. Each is ordered at most once per session.
    ordered: Vec<InstrumentId>,
}

pub struct Rotator {
    core: StrategyCore,
    config: RotationConfig,
    history: History,
    active: Option<Rotation>,
    /// The latest parent; never more than one is open.
    parent: Option<ClientOrderId>,
    reports: Rc<RefCell<BTreeMap<ClientOrderId, ParentReport>>>,
}

nautilus_strategy!(Rotator);

impl Debug for Rotator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rotator").field("active", &self.active).field("parent", &self.parent).finish_non_exhaustive()
    }
}

impl Rotator {
    /// # Errors
    ///
    /// Returns an error if the configuration is inconsistent.
    pub fn new(config: RotationConfig) -> anyhow::Result<Self> {
        config.validate()?;
        Ok(Self {
            core: StrategyCore::new(StrategyConfig {
                strategy_id: Some(config.strategy_id),
                order_id_tag: Some(config.strategy_id.get_tag().to_owned()),
                ..Default::default()
            }),
            history: History::new(config.calendar.clone()),
            config,
            active: None,
            parent: None,
            reports: Rc::default(),
        })
    }

    fn now(&self) -> u64 {
        self.clock().timestamp_ns().as_u64()
    }

    /// Set the alert for the first session after now that can still be decided in time.
    fn schedule_decision(&mut self) -> anyhow::Result<()> {
        let (now, lead) = (self.now(), self.config.decide_before_open_secs * NANOS_PER_SEC);
        let next = self.config.calendar.sessions().iter().skip(1)
            .map(|s| s.open_ns.saturating_sub(lead)).find(|at| *at > now);
        match next {
            Some(at) => self.clock().set_time_alert_ns(DECIDE, at.into(), None, None),
            None => Ok(()),
        }
    }

    fn decide(&mut self) -> anyhow::Result<()> {
        let now = self.now();
        let Some(cutoff) = self.config.calendar.completed_at(now) else {
            anyhow::bail!("decision at {now} is not between sessions");
        };
        let session = cutoff + 1;
        let Some(times) = self.config.calendar.get(session) else { return Ok(()) };
        let (outcome, forecast) = if self.parent_open() {
            (Err(Skip::ParentOpen), None)
        } else {
            self.config.decide(&self.history, cutoff)
        };
        let decision = RotationDecision { session, cutoff, decided_ns: now, outcome, forecast };
        log::info!("{decision:?}");
        msgbus::publish_any(decision_topic(self.config.strategy_id).into(), &decision);
        let Ok(target) = outcome else { return Ok(()) };

        self.active = Some(Rotation { session, target, ordered: Vec::new() });
        let stop = times.close_ns - self.config.stop_before_close_secs * NANOS_PER_SEC;
        self.clock().set_time_alert_ns(WIND_DOWN, stop.into(), None, None)?;
        self.clock().set_timer(CHECK, Duration::from_secs(1), None, None, None, None, None)?;
        self.advance()
    }

    /// Whether the latest parent may still trade. A parent denied before the algorithm
    /// accepted it has no report, only a closed order.
    fn parent_open(&self) -> bool {
        let Some(id) = self.parent else { return false };
        match self.reports.borrow().get(&id) {
            Some(r) => !(r.closed && matches!(r.state, ParentState::Completed | ParentState::Cancelled)),
            None => self.cache().order(&id).is_none_or(|o| !o.is_closed()),
        }
    }

    /// Take the next step of the rotation once the previous parent has ended.
    fn advance(&mut self) -> anyhow::Result<()> {
        if self.parent_open() {
            return Ok(());
        }
        let Some(rotation) = &self.active else { return Ok(()) };
        let ids = [self.config.bull, self.config.bear];
        let held = ids.map(|id| self.portfolio().net_position(&id));
        let ordered = ids.map(|id| rotation.ordered.contains(&id));
        let session = rotation.session;
        match next_step(rotation.target, held, ordered) {
            Step::Sell(i) => self.submit(session, ids[i], OrderSide::Sell, held[i]),
            Step::Buy(i) => {
                let quantity = self.purchase(session, ids[i])?;
                self.submit(session, ids[i], OrderSide::Buy, quantity)
            }
            Step::Blocked(i) => {
                log::warn!("Session {session}: still holding {} {}; nothing is bought", held[i], ids[i]);
                self.finish()
            }
            Step::Done => self.finish(),
        }
    }

    /// Units to buy with the free cash: at the ask once the session has a quote of its own,
    /// otherwise at the previous close.
    fn purchase(&self, session: usize, id: InstrumentId) -> anyhow::Result<Decimal> {
        let open_ns = self.config.calendar.get(session).map_or(u64::MAX, |s| s.open_ns);
        let price = match self.cache().quote(&id).filter(|q| q.ts_event.as_u64() >= open_ns) {
            Some(quote) => quote.ask_price.as_decimal(),
            None => self.history.close(id, session - 1).and_then(|c| Decimal::try_from(c).ok())
                .ok_or_else(|| anyhow::anyhow!("no price to size {id}"))?,
        };
        let account = self.cache().account_for_venue(&id.venue)
            .ok_or_else(|| anyhow::anyhow!("no account at {}", id.venue))?;
        let currency = self.cache().instrument(&id).map(|i| i.quote_currency())
            .ok_or_else(|| anyhow::anyhow!("{id} not in cache"))?;
        let free = account.balance(Some(currency)).map_or(Decimal::ZERO, |b| b.free.as_decimal());
        Ok(free * self.config.allocation / price)
    }

    fn submit(&mut self, session: usize, id: InstrumentId, side: OrderSide, quantity: Decimal) -> anyhow::Result<()> {
        let precision = self.cache().instrument(&id).map(|i| i.size_precision())
            .ok_or_else(|| anyhow::anyhow!("{id} not in cache"))?;
        let quantity = quantity.round_dp_with_strategy(u32::from(precision), RoundingStrategy::ToZero);
        if quantity <= Decimal::ZERO {
            log::warn!("Session {session}: not enough cash to buy {id}");
            return self.finish();
        }
        let start = self.config.calendar.get(session).ok_or_else(|| anyhow::anyhow!("no session {session}"))?.open_ns;
        let params: IndexMap<Ustr, Ustr> = self.config.execution.iter()
            .map(|(k, v)| (Ustr::from(k), Ustr::from(v)))
            .chain([(Ustr::from("xi_start_at_ns"), Ustr::from(&start.to_string()))])
            .collect();
        let order = self.order().market(id, side, Quantity::from_decimal_dp(quantity, precision).map_err(|e| anyhow::anyhow!("{e}"))?,
            None, Some(side == OrderSide::Sell), None, Some(self.config.algorithm_id), Some(params), None, None);
        self.parent = Some(order.client_order_id());
        self.reports.borrow_mut().clear();
        if let Some(rotation) = &mut self.active {
            rotation.ordered.push(id);
        }
        log::info!("Session {session}: {side} {} {id}", quantity.to_f64().unwrap_or_default());
        self.submit_order(order, None, None, None)
    }

    fn finish(&mut self) -> anyhow::Result<()> {
        self.active = None;
        for timer in [CHECK, WIND_DOWN] {
            if self.clock().timer_names().iter().any(|name| name == timer) {
                self.clock().cancel_timer(timer);
            }
        }
        Ok(())
    }

    /// Cancel whatever is unfinished so nothing is left open overnight.
    fn wind_down(&mut self) -> anyhow::Result<()> {
        self.finish()?;
        if self.parent_open() && let Some(id) = self.parent {
            log::warn!("Parent {id} unfinished near the close; cancelling");
            self.cancel_order(id, None, None)?;
        }
        Ok(())
    }
}

impl DataActor for Rotator {
    fn on_start(&mut self) -> anyhow::Result<()> {
        let reports = Rc::clone(&self.reports);
        msgbus::subscribe_any(
            report_topic(self.config.strategy_id).as_str().into(),
            ShareableMessageHandler::from_typed(move |r: &ParentReport| {
                reports.borrow_mut().insert(r.parent_id, r.clone());
            }),
            None,
        );
        for id in [self.config.signal, self.config.bull, self.config.bear] {
            self.subscribe_bars(daily_bar_type(id), None, None);
        }
        for id in [self.config.bull, self.config.bear] {
            self.subscribe_quotes(id, None, None);
        }
        self.schedule_decision()
    }

    fn on_bar(&mut self, bar: &Bar) -> anyhow::Result<()> {
        if let Err(e) = self.history.record(bar) {
            // The session then counts as missing and is skipped.
            log::error!("Daily bar refused: {e}");
        }
        Ok(())
    }

    fn on_time_event(&mut self, event: &TimeEvent) -> anyhow::Result<()> {
        match event.name.as_str() {
            DECIDE => {
                let decided = self.decide();
                self.schedule_decision()?;
                decided
            }
            CHECK => self.advance(),
            WIND_DOWN => self.wind_down(),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(target: Target, held: [i64; 2], ordered: [bool; 2]) -> Step {
        next_step(target, held.map(Decimal::from), ordered)
    }

    #[test]
    fn the_other_etf_is_sold_before_the_target_is_bought() {
        assert_eq!(step(Target::Bear, [100, 0], [false, false]), Step::Sell(0));
        assert_eq!(step(Target::Bear, [0, 0], [true, false]), Step::Buy(1));
        assert_eq!(step(Target::Bear, [0, 80], [true, true]), Step::Done);
        assert_eq!(step(Target::Cash, [0, 80], [false, false]), Step::Sell(1));
        assert_eq!(step(Target::Cash, [0, 0], [false, true]), Step::Done);
        assert_eq!(step(Target::Bull, [100, 0], [false, false]), Step::Done);
    }

    #[test]
    fn a_sale_that_ended_short_blocks_the_purchase() {
        assert_eq!(step(Target::Bear, [40, 0], [true, false]), Step::Blocked(0));
        assert_eq!(step(Target::Bull, [0, 1], [false, true]), Step::Blocked(1));
        assert_eq!(step(Target::Bull, [0, -5], [false, false]), Step::Blocked(1));
    }

    #[test]
    fn a_purchase_that_ended_short_is_not_repeated() {
        assert_eq!(step(Target::Bull, [0, 0], [true, false]), Step::Done);
        assert_eq!(step(Target::Bull, [30, 0], [true, false]), Step::Done);
    }
}
