//! Reference strategy on the shared market signals (M8).
//!
//! Holds a fixed quantity while resting size and recent trades both show buying pressure,
//! and nothing otherwise. It shows how a strategy uses [`Microstructure`]; the rule is an
//! example, not a researched signal.
//!
//! Signals are read on a timer and published on [`snapshot_topic`], so a run can be
//! compared with the same features computed from recorded data.

use std::{fmt::Debug, time::Duration};

use indexmap::IndexMap;
use nautilus_common::{actor::DataActor, msgbus, timer::TimeEvent};
use nautilus_trading::{Strategy, StrategyConfig, StrategyCore, nautilus_strategy};
use rust_decimal::Decimal;
use ustr::Ustr;
use xi_engine::microstructure::{Config, Microstructure, Snapshot, Touch, bps};
use xi_model::{
    data::{QuoteTick, TradeTick},
    enums::OrderSide,
    identifiers::{ClientOrderId, ExecAlgorithmId, InstrumentId, StrategyId},
    orders::Order,
    types::Quantity,
};

const CHECK: &str = "xi-pressure-check";

/// Message bus topic on which the signals seen at each check are published.
#[must_use]
pub fn snapshot_topic(strategy_id: StrategyId) -> String {
    format!("xi.microstructure.{strategy_id}")
}

#[derive(Debug, Clone)]
pub struct PressureConfig {
    pub strategy_id: StrategyId,
    pub algorithm_id: ExecAlgorithmId,
    pub instrument_id: InstrumentId,
    pub quantity: Quantity,
    pub signals: Config,
    pub check_every: Duration,
    /// Buying pressure, in basis points, needed to buy.
    pub enter_bps: i64,
    /// Pressure from trades, in basis points, at or below which the position is sold.
    pub exit_bps: i64,
    /// Older quotes are not traded on.
    pub max_quote_age: Duration,
    /// Parent parameters (policy and its options).
    pub execution: Vec<(String, String)>,
}

/// The side to trade, if any. Nothing is done on incomplete signals or an old quote.
fn signal(config: &PressureConfig, now: &Snapshot, holding: bool) -> Option<OrderSide> {
    let age = Duration::from_nanos(now.quote_age_ns()?);
    if !now.warm || age > config.max_quote_age {
        return None;
    }
    let shown = now.touch.as_ref().map(Touch::imbalance).map(bps)?;
    let traded = now.traded.imbalance().map(bps)?;
    match holding {
        false => (shown >= config.enter_bps && traded >= config.enter_bps).then_some(OrderSide::Buy),
        true => (traded <= config.exit_bps).then_some(OrderSide::Sell),
    }
}

pub struct PressureStrategy {
    core: StrategyCore,
    config: PressureConfig,
    features: Microstructure,
    /// The latest parent; never more than one is open.
    parent: Option<ClientOrderId>,
}

nautilus_strategy!(PressureStrategy);

impl Debug for PressureStrategy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PressureStrategy").field("config", &self.config).finish_non_exhaustive()
    }
}

impl PressureStrategy {
    /// # Errors
    ///
    /// Returns an error if the configuration is inconsistent.
    pub fn new(config: PressureConfig) -> anyhow::Result<Self> {
        anyhow::ensure!(!config.check_every.is_zero(), "the check interval must be positive");
        anyhow::ensure!(config.enter_bps > config.exit_bps, "entry must need more pressure than exit");
        Ok(Self {
            core: StrategyCore::new(StrategyConfig {
                strategy_id: Some(config.strategy_id),
                order_id_tag: Some(config.strategy_id.get_tag().to_owned()),
                ..Default::default()
            }),
            features: Microstructure::new(config.instrument_id, config.signals)?,
            config,
            parent: None,
        })
    }

    fn check(&mut self) -> anyhow::Result<()> {
        let now = self.clock().timestamp_ns().as_u64();
        let snapshot = self.features.snapshot(now)?;
        msgbus::publish_any(snapshot_topic(self.config.strategy_id).into(), &snapshot);
        if self.parent.is_some_and(|id| self.cache().order(&id).is_none_or(|o| !o.is_closed())) {
            return Ok(());
        }
        let held = self.portfolio().net_position(&self.config.instrument_id);
        let Some(side) = signal(&self.config, &snapshot, held > Decimal::ZERO) else { return Ok(()) };
        let quantity = match side {
            OrderSide::Buy => self.config.quantity,
            // An entry that ended short leaves less than the configured quantity.
            OrderSide::Sell => Quantity::from_decimal_dp(held, self.config.quantity.precision)
                .map_err(|e| anyhow::anyhow!("{e}"))?,
        };
        let params: IndexMap<Ustr, Ustr> =
            self.config.execution.iter().map(|(k, v)| (Ustr::from(k), Ustr::from(v))).collect();
        let order = self.order().market(self.config.instrument_id, side, quantity, None,
            Some(side == OrderSide::Sell), None, Some(self.config.algorithm_id), Some(params), None, None);
        self.parent = Some(order.client_order_id());
        self.submit_order(order, None, None, None)
    }
}

impl DataActor for PressureStrategy {
    fn on_start(&mut self) -> anyhow::Result<()> {
        self.subscribe_quotes(self.config.instrument_id, None, None);
        self.subscribe_trades(self.config.instrument_id, None, None);
        self.clock().set_timer(CHECK, self.config.check_every, None, None, None, None, None)
    }

    fn on_quote(&mut self, quote: &QuoteTick) -> anyhow::Result<()> {
        self.features.on_quote(quote);
        Ok(())
    }

    fn on_trade(&mut self, trade: &TradeTick) -> anyhow::Result<()> {
        self.features.on_trade(trade);
        Ok(())
    }

    fn on_time_event(&mut self, event: &TimeEvent) -> anyhow::Result<()> {
        if event.name.as_str() == CHECK { self.check() } else { Ok(()) }
    }
}
