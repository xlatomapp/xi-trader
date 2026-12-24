//! Transaction cost analysis of finished Xi parents (M7).
//!
//! [`analyse`] explains what a parent cost against the price when it was submitted
//! (implementation shortfall). It works after the event from the native orders and market
//! data, so a live session, a backtest and a replay are analysed alike.
//!
//! Costs are in quote currency and positive when they hurt. For a buy, per unit:
//!
//! | Part | From | To |
//! |---|---|---|
//! | `delay` | mid at submission (decision price) | mid when the parent could start (arrival price) |
//! | `timing` | arrival price | mid when the child was decided |
//! | `spread` | that mid | the quote side the fill belongs to: ask for a taker, bid for a maker |
//! | `slippage` | that side | fill price |
//! | `fees` | | commission |
//! | `opportunity` | decision price | mid at the end, on the quantity never filled |
//!
//! The parts add up exactly to `fill value - filled x decision price + fees +
//! opportunity`; nothing is estimated or left over. A resting child earns the spread, so
//! its `spread` is negative. That alone does not show resting was cheaper: the wait
//! appears as `timing` on later children, and [`ChildReport::markout`] shows whether the
//! market then moved against the fill.

use std::{collections::BTreeMap, ops::AddAssign};

use rust_decimal::Decimal;
use ustr::Ustr;
use xi_model::{
    data::{QuoteTick, TradeTick},
    enums::{LiquiditySide, OrderSide},
    events::OrderEventAny,
    identifiers::{ClientOrderId, InstrumentId, StrategyId, TradeId},
    instruments::{Instrument, InstrumentAny},
    orders::{Order, OrderAny},
    types::Currency,
};

use crate::{
    parent::{ChildIntent, ParentState},
    parent_algorithm::{DEFAULT_POLICY, DecisionRecord, POLICY_PARAM, START_PARAM, replay_parent},
};

/// Quotes and trades by instrument, in event-time order.
#[derive(Debug, Clone, Default)]
pub struct MarketData {
    quotes: BTreeMap<InstrumentId, Vec<QuoteTick>>,
    trades: BTreeMap<InstrumentId, Vec<TradeTick>>,
}

impl MarketData {
    #[must_use]
    pub fn new(quotes: impl IntoIterator<Item = QuoteTick>, trades: impl IntoIterator<Item = TradeTick>) -> Self {
        let mut data = Self::default();
        for quote in quotes {
            data.quotes.entry(quote.instrument_id).or_default().push(quote);
        }
        for trade in trades {
            data.trades.entry(trade.instrument_id).or_default().push(trade);
        }
        data.quotes.values_mut().for_each(|q| q.sort_by_key(|q| q.ts_event));
        data.trades.values_mut().for_each(|t| t.sort_by_key(|t| t.ts_event));
        data
    }

    fn quotes(&self, id: InstrumentId) -> &[QuoteTick] {
        self.quotes.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Latest quote at or before `ts`.
    fn quote_at(&self, id: InstrumentId, ts: u64) -> Option<&QuoteTick> {
        let quotes = self.quotes(id);
        quotes.partition_point(|q| q.ts_event.as_u64() <= ts).checked_sub(1).map(|i| &quotes[i])
    }

    /// First quote at or after `ts`.
    fn quote_from(&self, id: InstrumentId, ts: u64) -> Option<&QuoteTick> {
        let quotes = self.quotes(id);
        quotes.get(quotes.partition_point(|q| q.ts_event.as_u64() < ts))
    }

    /// Volume and value traded from `start` to `end` inclusive.
    fn traded(&self, id: InstrumentId, start: u64, end: u64) -> (Decimal, Decimal) {
        let trades = self.trades.get(&id).map_or(&[][..], Vec::as_slice);
        let from = trades.partition_point(|t| t.ts_event.as_u64() < start);
        trades[from..].iter().take_while(|t| t.ts_event.as_u64() <= end)
            .fold((Decimal::ZERO, Decimal::ZERO), |(volume, value), t| {
                let size = t.size.as_decimal();
                (volume + size, value + size * t.price.as_decimal())
            })
    }
}

fn mid(quote: &QuoteTick) -> Decimal {
    (quote.bid_price.as_decimal() + quote.ask_price.as_decimal()) / Decimal::TWO
}

#[derive(Debug, Clone)]
pub struct Options {
    /// Decision prices known to the caller, such as the price a strategy decided on.
    /// Other parents use the latest quote when they were submitted.
    pub decision_prices: BTreeMap<ClientOrderId, Decimal>,
    /// How long after each fill to measure [`ChildReport::markout`].
    pub markout_ns: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self { decision_prices: BTreeMap::new(), markout_ns: 60_000_000_000 }
    }
}

/// Where a decision price came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionSource {
    Supplied,
    /// Latest quote at submission. Between sessions this is an old one, and `delay` then
    /// contains the gap to the open.
    Quote,
    /// No quote existed at submission, so `delay` is zero by construction.
    Arrival,
}

/// Cost parts in quote currency; see the module documentation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Costs {
    pub delay: Decimal,
    pub timing: Decimal,
    pub spread: Decimal,
    pub slippage: Decimal,
    pub fees: Decimal,
    pub opportunity: Decimal,
}

impl Costs {
    #[must_use]
    pub fn total(&self) -> Decimal {
        self.delay + self.timing + self.spread + self.slippage + self.fees + self.opportunity
    }
}

impl AddAssign for Costs {
    fn add_assign(&mut self, other: Self) {
        self.delay += other.delay;
        self.timing += other.timing;
        self.spread += other.spread;
        self.slippage += other.slippage;
        self.fees += other.fees;
        self.opportunity += other.opportunity;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildReport {
    pub child_id: ClientOrderId,
    pub intent: ChildIntent,
    pub decided_ns: u64,
    /// Mid the policy saw.
    pub decision_mid: Decimal,
    pub quantity: Decimal,
    pub filled: Decimal,
    /// Fill price x filled x multiplier.
    pub value: Decimal,
    /// This child's share; its `opportunity` is always zero.
    pub costs: Costs,
    /// Loss against the mid `markout_ns` after each fill: positive when the market moved
    /// against the position. `None` without a fill or without data that far.
    pub markout: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionReport {
    pub parent_id: ClientOrderId,
    pub strategy_id: StrategyId,
    pub instrument_id: InstrumentId,
    pub currency: Currency,
    pub side: OrderSide,
    pub policy: String,
    pub state: ParentState,
    pub submitted_ns: u64,
    /// When the parent was allowed to start.
    pub start_ns: u64,
    pub end_ns: u64,
    pub target: Decimal,
    pub filled: Decimal,
    pub multiplier: Decimal,
    pub decision_price: Decimal,
    pub decision_source: DecisionSource,
    /// `None` if no quote arrived between the start and the end.
    pub arrival_price: Option<Decimal>,
    pub average_price: Option<Decimal>,
    /// Volume and volume-weighted average price printed from start to end.
    pub market_volume: Decimal,
    pub market_vwap: Option<Decimal>,
    pub costs: Costs,
    pub children: Vec<ChildReport>,
}

fn sign(side: OrderSide) -> Decimal {
    match side {
        OrderSide::Buy => Decimal::ONE,
        OrderSide::Sell => Decimal::NEGATIVE_ONE,
    }
}

fn bps(cost: Decimal, base: Decimal) -> Option<Decimal> {
    (cost * Decimal::from(10_000)).checked_div(base)
}

impl ExecutionReport {
    /// Target at the decision price: the base for costs in basis points.
    #[must_use]
    pub fn notional(&self) -> Decimal {
        self.target * self.decision_price * self.multiplier
    }

    #[must_use]
    pub fn shortfall_bps(&self) -> Option<Decimal> {
        bps(self.costs.total(), self.notional())
    }

    /// Average fill price against the market's, in basis points and before fees.
    /// Positive is worse than the market. `None` without fills or printed trades.
    #[must_use]
    pub fn vwap_slippage_bps(&self) -> Option<Decimal> {
        let (average, vwap) = (self.average_price?, self.market_vwap?);
        bps(sign(self.side) * (average - vwap), vwap)
    }

    /// Filled quantity as a share of printed volume, which may or may not include it.
    #[must_use]
    pub fn participation(&self) -> Option<Decimal> {
        self.filled.checked_div(self.market_volume)
    }

    #[must_use]
    pub fn csv_header() -> &'static str {
        "parent_id,strategy_id,instrument_id,currency,side,policy,state,submitted_ns,start_ns,end_ns,\
         target,filled,decision_price,decision_source,arrival_price,average_price,market_vwap,market_volume,\
         delay,timing,spread,slippage,fees,opportunity,shortfall,shortfall_bps,vwap_slippage_bps,children"
    }

    /// One line matching [`Self::csv_header`]. Absent values are empty; ratios are rounded.
    #[must_use]
    pub fn csv_row(&self) -> String {
        let show = |v: Option<Decimal>| v.map_or_else(String::new, |v| v.round_dp(6).normalize().to_string());
        let c = &self.costs;
        [
            self.parent_id.to_string(), self.strategy_id.to_string(), self.instrument_id.to_string(),
            self.currency.code.to_string(), self.side.to_string(), self.policy.clone(), format!("{:?}", self.state),
            self.submitted_ns.to_string(), self.start_ns.to_string(), self.end_ns.to_string(),
            show(Some(self.target)), show(Some(self.filled)), show(Some(self.decision_price)),
            format!("{:?}", self.decision_source), show(self.arrival_price), show(self.average_price),
            show(self.market_vwap), show(Some(self.market_volume)),
            show(Some(c.delay)), show(Some(c.timing)), show(Some(c.spread)), show(Some(c.slippage)),
            show(Some(c.fees)), show(Some(c.opportunity)), show(Some(c.total())),
            show(self.shortfall_bps()), show(self.vwap_slippage_bps()), self.children.len().to_string(),
        ].join(",")
    }
}

/// A fill after any later voids.
struct Fill {
    ts: u64,
    price: Decimal,
    quantity: Decimal,
    fee: Decimal,
    maker: bool,
}

fn effective_fills(child: &OrderAny, currency: Currency) -> anyhow::Result<Vec<Fill>> {
    let id = child.client_order_id();
    let fee = |money: Option<xi_model::types::Money>| match money {
        Some(m) if m.currency != currency && !m.is_zero() =>
            anyhow::bail!("{id}: commission in {} but costs are in {currency}", m.currency),
        Some(m) => Ok(m.as_decimal()),
        None => Ok(Decimal::ZERO),
    };
    let mut fills: Vec<(TradeId, Fill)> = Vec::new();
    for event in child.events() {
        match event {
            OrderEventAny::Filled(e) => fills.push((e.trade_id, Fill {
                ts: e.ts_event.as_u64(),
                price: e.last_px.as_decimal(),
                quantity: e.last_qty.as_decimal(),
                fee: fee(e.commission)?,
                maker: e.liquidity_side == LiquiditySide::Maker,
            })),
            OrderEventAny::FillVoided(e) => {
                let (_, fill) = fills.iter_mut().find(|(trade, _)| *trade == e.trade_id)
                    .ok_or_else(|| anyhow::anyhow!("{id}: void of unknown trade {}", e.trade_id))?;
                fill.quantity -= e.voided_qty.as_decimal();
                fill.fee -= fee(e.commission_voided)?;
            }
            _ => {}
        }
    }
    Ok(fills.into_iter().map(|(_, fill)| fill).collect())
}

/// Bid and ask the policy saw, or the market's at that time if it saw none.
fn touch(decision: &DecisionRecord, id: InstrumentId, precision: u8, market: &MarketData) -> Option<(Decimal, Decimal)> {
    let price = |atoms: i64| Decimal::from_i128_with_scale(i128::from(atoms), u32::from(precision));
    match (decision.bid, decision.ask) {
        (Some(bid), Some(ask)) => Some((price(bid), price(ask))),
        _ => market.quote_at(id, decision.at_ns).map(|q| (q.bid_price.as_decimal(), q.ask_price.as_decimal())),
    }
}

/// Analyse one finished parent from its envelope and children.
///
/// # Errors
///
/// Returns an error if the parent is still open, its history does not replay, the
/// instrument is inverse, fees are in another currency, or market data needed for a cost
/// is missing. A cost is never guessed.
pub fn analyse(
    envelope: &OrderAny,
    children: &[OrderAny],
    instrument: &InstrumentAny,
    market: &MarketData,
    options: &Options,
) -> anyhow::Result<ExecutionReport> {
    let (parent_id, id) = (envelope.client_order_id(), envelope.instrument_id());
    let missing = |what: &str| anyhow::anyhow!("{parent_id}: no quote for the {what} price");
    anyhow::ensure!(instrument.id() == id, "{parent_id}: instrument {} is not {id}", instrument.id());
    anyhow::ensure!(!instrument.is_inverse(), "{parent_id}: inverse instruments are not supported");
    let ledger = replay_parent(envelope, children)?;
    anyhow::ensure!(ledger.closed && matches!(ledger.state, ParentState::Completed | ParentState::Cancelled),
        "{parent_id}: still open");

    let params = envelope.exec_algorithm_params();
    let param = |key: &str| params.and_then(|p| p.get(&Ustr::from(key))).map(|v| v.to_string());
    let submitted_ns = envelope.ts_init().as_u64();
    let gate = param(START_PARAM).map(|v| v.parse::<u64>()).transpose()?;
    let start_ns = submitted_ns.max(gate.unwrap_or(0));
    // A fill voided later does not prolong the execution.
    let end_ns = children.iter().chain([envelope]).flat_map(|o| o.events())
        .filter(|e| !matches!(e, OrderEventAny::FillVoided(_)))
        .map(|e| e.ts_event().as_u64()).max().unwrap_or(start_ns).max(start_ns);

    let (side, currency, multiplier) = (envelope.order_side(), instrument.quote_currency(), instrument.multiplier().as_decimal());
    // A gated parent cannot act before a quote from after its start.
    let arrival_price = match gate {
        Some(_) => market.quote_from(id, start_ns),
        None => market.quote_at(id, start_ns).or_else(|| market.quote_from(id, start_ns)),
    }.filter(|q| q.ts_event.as_u64() <= end_ns).map(mid);
    let (decision_price, decision_source) = if let Some(price) = options.decision_prices.get(&parent_id) {
        (*price, DecisionSource::Supplied)
    } else if let Some(quote) = market.quote_at(id, submitted_ns) {
        (mid(quote), DecisionSource::Quote)
    } else {
        (arrival_price.ok_or_else(|| missing("decision"))?, DecisionSource::Arrival)
    };
    anyhow::ensure!(decision_price > Decimal::ZERO, "{parent_id}: decision price must be positive");

    let unit = sign(side) * multiplier;
    let (mut costs, mut filled, mut value) = (Costs::default(), Decimal::ZERO, Decimal::ZERO);
    let mut reports = Vec::with_capacity(children.len());
    for child in children {
        let child_id = child.client_order_id();
        let decision = ledger.decisions.get(&child_id)
            .ok_or_else(|| anyhow::anyhow!("{child_id}: no decision record"))?;
        let (bid, ask) = touch(decision, id, instrument.price_precision(), market).ok_or_else(|| missing("child decision"))?;
        let decision_mid = (bid + ask) / Decimal::TWO;
        let mut report = ChildReport {
            child_id,
            intent: ledger.intents[&child_id].clone(),
            decided_ns: decision.at_ns,
            decision_mid,
            quantity: child.quantity().as_decimal(),
            filled: Decimal::ZERO,
            value: Decimal::ZERO,
            costs: Costs::default(),
            markout: None,
        };
        let mut markout = Some(Decimal::ZERO);
        for fill in effective_fills(child, currency)? {
            report.costs.fees += fill.fee;
            if fill.quantity.is_zero() {
                continue;
            }
            let arrival = arrival_price.ok_or_else(|| missing("arrival"))?;
            let quantity = fill.quantity * unit;
            let own_side = if fill.maker == (side == OrderSide::Buy) { bid } else { ask };
            report.costs.delay += quantity * (arrival - decision_price);
            report.costs.timing += quantity * (decision_mid - arrival);
            report.costs.spread += quantity * (own_side - decision_mid);
            report.costs.slippage += quantity * (fill.price - own_side);
            report.filled += fill.quantity;
            report.value += fill.quantity * fill.price * multiplier;
            let later = fill.ts.saturating_add(options.markout_ns);
            let known = market.quotes(id).last().is_some_and(|q| q.ts_event.as_u64() >= later);
            markout = markout.zip(market.quote_at(id, later).filter(|_| known))
                .map(|(sum, quote)| sum + quantity * (fill.price - mid(quote)));
        }
        report.markout = markout.filter(|_| !report.filled.is_zero());
        filled += report.filled;
        value += report.value;
        costs += report.costs;
        reports.push(report);
    }

    let target = envelope.quantity().as_decimal();
    if filled < target {
        let end = market.quote_at(id, end_ns).map(mid).ok_or_else(|| missing("end"))?;
        costs.opportunity = (target - filled) * unit * (end - decision_price);
    }
    let (market_volume, market_value) = market.traded(id, start_ns, end_ns);
    Ok(ExecutionReport {
        parent_id,
        strategy_id: envelope.strategy_id(),
        instrument_id: id,
        currency,
        side,
        policy: param(POLICY_PARAM).unwrap_or_else(|| DEFAULT_POLICY.to_owned()),
        state: ledger.state,
        submitted_ns,
        start_ns,
        end_ns,
        target,
        filled,
        multiplier,
        decision_price,
        decision_source,
        arrival_price,
        average_price: value.checked_div(filled * multiplier),
        market_volume,
        market_vwap: market_value.checked_div(market_volume),
        costs,
        children: reports,
    })
}

/// Analyse every parent among `orders`, in submission order. Envelopes denied before the
/// algorithm accepted them have no execution and are left out.
///
/// # Errors
///
/// Returns the first error from [`analyse`], or an error for an unknown instrument.
pub fn analyse_all(
    orders: &[OrderAny],
    instruments: &[InstrumentAny],
    market: &MarketData,
    options: &Options,
) -> anyhow::Result<Vec<ExecutionReport>> {
    let mut children: BTreeMap<ClientOrderId, Vec<OrderAny>> = BTreeMap::new();
    for order in orders.iter().filter(|o| !o.is_primary()) {
        if let Some(parent) = order.exec_spawn_id() {
            children.entry(parent).or_default().push(order.clone());
        }
    }
    let denied = |o: &OrderAny| o.events().iter().any(|e| matches!(e, OrderEventAny::Denied(_)));
    let mut envelopes: Vec<&OrderAny> = orders.iter()
        .filter(|o| o.is_primary() && o.exec_algorithm_id().is_some() && !denied(o)).collect();
    envelopes.sort_by_key(|o| (o.ts_init(), o.client_order_id()));
    envelopes.into_iter().map(|envelope| {
        let instrument = instruments.iter().find(|i| i.id() == envelope.instrument_id())
            .ok_or_else(|| anyhow::anyhow!("instrument {} not supplied", envelope.instrument_id()))?;
        let mut own = children.remove(&envelope.client_order_id()).unwrap_or_default();
        own.sort_by_key(|c| (c.ts_init(), c.client_order_id().as_str().len(), c.client_order_id()));
        analyse(envelope, &own, instrument, market, options)
    }).collect()
}

/// Totals over parents.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub parents: usize,
    /// Parents that ended without filling their target.
    pub incomplete: usize,
    pub notional: Decimal,
    pub costs: Costs,
}

impl Summary {
    /// Shortfall weighted by parent notional.
    #[must_use]
    pub fn shortfall_bps(&self) -> Option<Decimal> {
        bps(self.costs.total(), self.notional)
    }
}

/// Totals over children of one intent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntentSummary {
    pub children: usize,
    /// Quantity sent and filled, both valued at each child's decision mid.
    pub sent: Decimal,
    pub filled: Decimal,
    pub costs: Costs,
    /// Sum of known markouts and the filled value they cover.
    pub markout: Decimal,
    pub markout_value: Decimal,
}

fn same_currency(reports: &[ExecutionReport]) -> anyhow::Result<()> {
    anyhow::ensure!(reports.windows(2).all(|w| w[0].currency == w[1].currency), "reports are in different currencies");
    Ok(())
}

/// Total reports by any key, such as policy or instrument.
///
/// # Errors
///
/// Returns an error if the reports are not all in one currency.
pub fn summarise<K: Ord>(
    reports: &[ExecutionReport],
    key: impl Fn(&ExecutionReport) -> K,
) -> anyhow::Result<BTreeMap<K, Summary>> {
    same_currency(reports)?;
    let mut totals: BTreeMap<K, Summary> = BTreeMap::new();
    for report in reports {
        let total = totals.entry(key(report)).or_default();
        total.parents += 1;
        total.incomplete += usize::from(report.filled < report.target);
        total.notional += report.notional();
        total.costs += report.costs;
    }
    Ok(totals)
}

/// Total children by intent code.
///
/// # Errors
///
/// Returns an error if the reports are not all in one currency.
pub fn summarise_intents(reports: &[ExecutionReport]) -> anyhow::Result<BTreeMap<&'static str, IntentSummary>> {
    same_currency(reports)?;
    let mut totals: BTreeMap<&'static str, IntentSummary> = BTreeMap::new();
    for report in reports {
        for child in &report.children {
            let total = totals.entry(child.intent.code()).or_default();
            let price = child.decision_mid * report.multiplier;
            total.children += 1;
            total.sent += child.quantity * price;
            total.filled += child.filled * price;
            total.costs += child.costs;
            if let Some(markout) = child.markout {
                total.markout += markout;
                total.markout_value += child.filled * price;
            }
        }
    }
    Ok(totals)
}
