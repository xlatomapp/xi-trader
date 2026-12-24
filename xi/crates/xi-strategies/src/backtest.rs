//! Backtest of the rotation on daily bars with simulated intraday quotes.
//!
//! Daily bars drive decisions only: the venue does not execute against them, because the
//! engine would otherwise fill orders at the very close that produced the signal. Orders
//! trade on quotes. [`simulate_quotes`] draws those along a straight-line path through the
//! day's open, extremes and close; that path is invented, so fills are plausible prices
//! within the day's range and not evidence of trading cost.

use std::{cell::RefCell, rc::Rc};

use nautilus_backtest::{
    config::{BacktestEngineConfig, SimulatedVenueConfig},
    engine::BacktestEngine,
};
use nautilus_common::msgbus::{self, ShareableMessageHandler};
use nautilus_core::DurationNanos;
use nautilus_execution::models::{
    fee::{FeeModelAny, MakerTakerFeeModel},
    latency::{LatencyModelAny, StaticLatencyModel},
};
use nautilus_trading::ExecutionAlgorithmConfig;
use rust_decimal::Decimal;
use xi_engine::{
    parent_algorithm::{ParentReport, XiParentAlgorithm, report_topic},
    tca::{self, ExecutionReport, MarketData, Options},
};
use xi_model::{
    data::{Bar, Data, QuoteTick},
    enums::{AccountType, BookType, OmsType},
    identifiers::{InstrumentId, Symbol},
    instruments::{Equity, InstrumentAny},
    orders::{Order, OrderAny},
    types::{Currency, Money, Price, Quantity},
};

use crate::{
    daily::{Calendar, DailyRecord},
    rotation::{RotationConfig, RotationDecision, Rotator, decision_topic},
};

/// A US equity: whole shares, one-cent ticks, US dollars.
#[must_use]
pub fn us_equity(id: InstrumentId) -> InstrumentAny {
    InstrumentAny::Equity(
        Equity::builder()
            .instrument_id(id)
            .raw_symbol(Symbol::from(id.symbol.as_str()))
            .currency(Currency::USD())
            .price_precision(2)
            .price_increment(Price::from("0.01"))
            .lot_size(Quantity::from("1"))
            .ts_event(0.into())
            .ts_init(0.into())
            .build()
            .expect("valid equity"),
    )
}

/// How intraday quotes are drawn from a daily bar.
#[derive(Debug, Clone, Copy)]
pub struct QuoteModel {
    pub interval_secs: u64,
    /// Distance of bid and ask from the path.
    pub half_spread: Decimal,
    /// Shares shown on each side.
    pub size: u64,
}

impl Default for QuoteModel {
    fn default() -> Self {
        Self { interval_secs: 60, half_spread: Decimal::new(1, 2), size: 10_000 }
    }
}

/// Quotes from the open to just before the close: open, nearer extreme, other extreme,
/// close, in three equal legs.
///
/// # Errors
///
/// Returns an error if the session is unknown or a price cannot be represented.
pub fn simulate_quotes(record: &DailyRecord, calendar: &Calendar, model: QuoteModel) -> anyhow::Result<Vec<QuoteTick>> {
    let session = calendar.get(record.session)
        .ok_or_else(|| anyhow::anyhow!("no session {} in the calendar", record.session))?;
    let step = model.interval_secs.max(1) * 1_000_000_000;
    let length = session.close_ns - session.open_ns;
    let (open, high, low) = (record.open, record.high, record.low);
    let path = if high - open <= open - low { [open, high, low, record.close] } else { [open, low, high, record.close] };
    let price = |v: Decimal| Price::from_decimal_dp(v, 2).map_err(|e| anyhow::anyhow!("{e}"));
    let tick = Decimal::new(1, 2);
    (0..length.div_ceil(step)).map(|i| {
        let progress = Decimal::from(i * step * 3) / Decimal::from(length);
        let leg = usize::try_from(i * step * 3 / length)?.min(2);
        let mid = path[leg] + (path[leg + 1] - path[leg]) * (progress - Decimal::from(leg));
        let at = session.open_ns + i * step;
        let bid = (mid - model.half_spread).round_dp(2).max(tick);
        let ask = (mid + model.half_spread).round_dp(2).max(bid + tick);
        Ok(QuoteTick::new(record.instrument_id, price(bid)?, price(ask)?, Quantity::from(model.size),
            Quantity::from(model.size), at.into(), at.into()))
    }).collect()
}

#[derive(Debug, Clone)]
pub struct BacktestInputs {
    pub config: RotationConfig,
    /// Daily bars of all three instruments, from [`crate::daily::daily_bar`].
    pub bars: Vec<Bar>,
    pub quotes: Vec<QuoteTick>,
    pub starting_cash: Decimal,
    /// Delay between sending an order and its arrival at the venue.
    pub latency_ms: u64,
}

pub struct BacktestOutcome {
    pub decisions: Vec<RotationDecision>,
    /// Every parent report, in publication order.
    pub reports: Vec<ParentReport>,
    /// Envelopes and children.
    pub orders: Vec<OrderAny>,
    pub engine: BacktestEngine,
}

/// Run the rotation over the inputs with zero commission.
///
/// # Errors
///
/// Returns an error if the configuration is invalid or the engine fails.
pub fn run(inputs: &BacktestInputs) -> anyhow::Result<BacktestOutcome> {
    let config = &inputs.config;
    let mut engine = BacktestEngine::new(BacktestEngineConfig { bypass_logging: true, ..Default::default() })?;
    let delay = DurationNanos::new(inputs.latency_ms * 1_000_000);
    let zero = DurationNanos::new(0);
    let latency = (inputs.latency_ms > 0)
        .then(|| LatencyModelAny::Static(StaticLatencyModel::new(delay, zero, zero, zero)));
    engine.add_venue(
        SimulatedVenueConfig::builder()
            .venue(config.bull.venue)
            .oms_type(OmsType::Netting)
            .account_type(AccountType::Cash)
            .book_type(BookType::L1_MBP)
            .starting_balances(vec![Money::from_decimal(inputs.starting_cash, Currency::USD())?])
            .fee_model(FeeModelAny::MakerTaker(MakerTakerFeeModel::zero()).into())
            .bar_execution(false)
            .maybe_latency_model(latency.map(Into::into))
            .build()?,
    )?;
    for id in [config.signal, config.bull, config.bear] {
        engine.add_instrument(&us_equity(id))?;
    }

    let decisions: Rc<RefCell<Vec<RotationDecision>>> = Rc::default();
    let reports: Rc<RefCell<Vec<ParentReport>>> = Rc::default();
    let sink = Rc::clone(&decisions);
    msgbus::subscribe_any(decision_topic(config.strategy_id).as_str().into(),
        ShareableMessageHandler::from_typed(move |d: &RotationDecision| sink.borrow_mut().push(d.clone())), None);
    let sink = Rc::clone(&reports);
    msgbus::subscribe_any(report_topic(config.strategy_id).as_str().into(),
        ShareableMessageHandler::from_typed(move |r: &ParentReport| sink.borrow_mut().push(r.clone())), None);

    engine.add_exec_algorithm(XiParentAlgorithm::new(ExecutionAlgorithmConfig {
        exec_algorithm_id: Some(config.algorithm_id),
        ..Default::default()
    }))?;
    engine.add_strategy(Rotator::new(config.clone())?)?;
    let data = inputs.quotes.iter().map(|q| Data::Quote(*q)).chain(inputs.bars.iter().map(|b| Data::Bar(*b))).collect();
    engine.add_data(data, None, true, true)?;
    engine.run(None, None, None, false)?;

    let orders = engine.kernel().cache.borrow().orders(None, None, None, None, None).iter().map(|o| (*o).clone()).collect();
    let outcome = BacktestOutcome { decisions: decisions.take(), reports: reports.take(), orders, engine };
    Ok(outcome)
}

/// Execution cost of every parent, measured from the close the decision was made on.
///
/// Both legs of a switch are measured from that close, so the time the purchase waits for
/// the sale counts as `delay`, as does the overnight gap.
///
/// # Errors
///
/// Returns an error if a parent cannot be placed in a session, its previous close is
/// missing, or [`tca::analyse_all`] fails.
pub fn analyse(inputs: &BacktestInputs, outcome: &BacktestOutcome) -> anyhow::Result<Vec<ExecutionReport>> {
    let calendar = &inputs.config.calendar;
    let mut options = Options::default();
    for envelope in outcome.orders.iter().filter(|o| o.is_primary()) {
        let (id, sent) = (envelope.instrument_id(), envelope.ts_init().as_u64());
        // Submitted before the open of its session, or during it.
        let session = calendar.sessions().partition_point(|s| s.close_ns <= sent);
        let close = session.checked_sub(1).and_then(|previous| calendar.get(previous))
            .and_then(|previous| inputs.bars.iter()
                .find(|b| b.instrument_id() == id && b.ts_event.as_u64() == previous.close_ns))
            .ok_or_else(|| anyhow::anyhow!("no previous close for {}", envelope.client_order_id()))?;
        options.decision_prices.insert(envelope.client_order_id(), close.close.as_decimal());
    }
    let instruments = [inputs.config.bull, inputs.config.bear].map(us_equity);
    tca::analyse_all(&outcome.orders, &instruments, &MarketData::new(inputs.quotes.iter().copied(), []), &options)
}
