//! Order-flow and liquidity features for execution policies, strategies and research (M8).
//!
//! [`Microstructure`] follows the quotes and trades of one instrument and answers one
//! question: what was known at this moment? The same code runs inside a parent, inside a
//! strategy and over recorded data ([`sample`]), so research sees what live code sees.
//!
//! Time is the time data became available (`ts_init`), never when it happened at the
//! venue. Rules that keep the features free of look-ahead:
//! - A [`Snapshot`] can only be taken at or after the latest input.
//! - A [`Bucket`] is shown once it has ended; the one being built is never shown.
//! - Price impact compares a trade with the mid some time later. It is reported only after
//!   that time has passed.
//! - Input that happened before input already seen of the same kind is ignored.
//!
//! Taking a snapshot never changes a later one. Values are `Decimal`, exact up to its 28
//! significant digits, so repeat runs are equal.
//!
//! The sign convention is the market's: positive means buying pressure. Order book depth
//! ([`Depth`]) is read from the native book on demand and keeps no history.

use std::{collections::VecDeque, num::NonZeroUsize};

use rust_decimal::{Decimal, prelude::ToPrimitive};
use xi_model::{
    data::{Data, HasTsInit, OrderBookDepth, QuoteTick, TradeTick},
    enums::{AggressorSide, OrderSide},
    identifiers::InstrumentId,
    orderbook::OrderBook,
};

const NANOS_PER_SEC: u64 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// How far back averages and flows reach.
    pub window_ns: u64,
    /// Length of a time bucket. Buckets start at whole multiples of it in UNIX time.
    pub bucket_ns: u64,
    /// Buckets older than this many bucket lengths are dropped.
    pub buckets: u64,
    /// How long after a trade its price impact is measured.
    pub impact_ns: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self { window_ns: 60 * NANOS_PER_SEC, bucket_ns: 10 * NANOS_PER_SEC, buckets: 60, impact_ns: 5 * NANOS_PER_SEC }
    }
}

/// Best bid and ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Touch {
    pub bid: Decimal,
    pub ask: Decimal,
    pub bid_size: Decimal,
    pub ask_size: Decimal,
    /// When the venue quoted it.
    pub event_ns: u64,
}

impl Touch {
    /// `None` for a one-sided or crossed quote, which has no usable mid.
    fn new(quote: &QuoteTick) -> Option<Self> {
        let touch = Self {
            bid: quote.bid_price.as_decimal(),
            ask: quote.ask_price.as_decimal(),
            bid_size: quote.bid_size.as_decimal(),
            ask_size: quote.ask_size.as_decimal(),
            event_ns: quote.ts_event.as_u64(),
        };
        (touch.bid <= touch.ask && touch.bid_size > Decimal::ZERO && touch.ask_size > Decimal::ZERO).then_some(touch)
    }

    #[must_use]
    pub fn spread(&self) -> Decimal {
        self.ask - self.bid
    }

    #[must_use]
    pub fn mid(&self) -> Decimal {
        (self.bid + self.ask) / Decimal::TWO
    }

    /// Mid weighted towards the side showing less size, where the price is likelier to go.
    #[must_use]
    pub fn microprice(&self) -> Decimal {
        (self.bid * self.ask_size + self.ask * self.bid_size) / (self.bid_size + self.ask_size)
    }

    /// Size shown, from -1 (all on the ask) to 1 (all on the bid).
    #[must_use]
    pub fn imbalance(&self) -> Decimal {
        (self.bid_size - self.ask_size) / (self.bid_size + self.ask_size)
    }
}

/// Order flow imbalance (Cont, Kukanov and Stoikov): size added to the bid or taken from
/// the ask counts as buying, the reverse as selling.
fn flow_between(old: &Touch, new: &Touch) -> Decimal {
    let when = |condition: bool, size: Decimal| if condition { size } else { Decimal::ZERO };
    when(new.bid >= old.bid, new.bid_size) - when(new.bid <= old.bid, old.bid_size)
        - when(new.ask <= old.ask, new.ask_size) + when(new.ask >= old.ask, old.ask_size)
}

fn ratio(part: Decimal, whole: Decimal) -> Option<Decimal> {
    (!whole.is_zero()).then(|| part / whole)
}

/// Whole basis points of a ratio, rounded towards zero.
#[must_use]
pub fn bps(value: Decimal) -> i64 {
    (value * Decimal::from(10_000)).trunc().to_i64().unwrap_or_default()
}

/// Volume traded, by the side that took liquidity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TradeFlow {
    pub buy: Decimal,
    pub sell: Decimal,
    /// The venue named no aggressor and the price did not reveal one.
    pub unsigned: Decimal,
    /// Sum of price times size.
    pub value: Decimal,
    pub trades: usize,
}

impl TradeFlow {
    #[must_use]
    pub fn volume(&self) -> Decimal {
        self.buy + self.sell + self.unsigned
    }

    #[must_use]
    pub fn vwap(&self) -> Option<Decimal> {
        ratio(self.value, self.volume())
    }

    /// Signed volume from -1 (all sells) to 1 (all buys); `None` without signed trades.
    #[must_use]
    pub fn imbalance(&self) -> Option<Decimal> {
        ratio(self.buy - self.sell, self.buy + self.sell)
    }
}

/// What takers paid per unit, volume weighted, over trades old enough to judge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TradeImpact {
    pub volume: Decimal,
    /// Trade price against the mid at the trade: the effective half spread.
    pub paid: Decimal,
    /// How far the mid then moved in the trade's direction.
    pub moved: Decimal,
}

impl TradeImpact {
    /// What the resting side kept: the realised half spread.
    #[must_use]
    pub fn kept(&self) -> Decimal {
        self.paid - self.moved
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidRange {
    /// The mid when the bucket started, or the first one in it.
    pub open: Decimal,
    pub high: Decimal,
    pub low: Decimal,
    pub close: Decimal,
}

/// One finished time bucket, covering `start_ns` up to but not including `end_ns`.
/// Buckets in which nothing arrived are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bucket {
    pub start_ns: u64,
    pub end_ns: u64,
    pub mid: Option<MidRange>,
    /// Time-weighted spread.
    pub spread: Option<Decimal>,
    pub traded: TradeFlow,
    /// Order flow imbalance at the touch, in units of size.
    pub quote_flow: Decimal,
}

/// Everything known at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub at_ns: u64,
    /// Input has been followed for a whole window. Before that, sums cover less time.
    pub warm: bool,
    /// The latest quote, unless it was one-sided or crossed.
    pub touch: Option<Touch>,
    /// Spread over the window, weighted by how long each was quoted.
    pub average_spread: Option<Decimal>,
    pub traded: TradeFlow,
    /// Order flow imbalance at the touch over the window, in units of size.
    pub quote_flow: Decimal,
    pub impact: Option<TradeImpact>,
    /// Mid move per unit of net buying, fitted through the origin over the kept buckets.
    pub impact_slope: Option<Decimal>,
}

impl Snapshot {
    /// How long ago the venue sent the quote. A quiet market and a broken feed look alike.
    #[must_use]
    pub fn quote_age_ns(&self) -> Option<u64> {
        self.touch.map(|t| self.at_ns.saturating_sub(t.event_ns))
    }
}

/// Entries of the last window with running totals.
#[derive(Debug, Clone)]
struct Rolling<const N: usize> {
    items: VecDeque<(u64, [Decimal; N])>,
    totals: [Decimal; N],
}

impl<const N: usize> Rolling<N> {
    const fn new() -> Self {
        Self { items: VecDeque::new(), totals: [Decimal::ZERO; N] }
    }

    fn push(&mut self, at: u64, values: [Decimal; N]) {
        self.items.push_back((at, values));
        self.totals.iter_mut().zip(values).for_each(|(total, value)| *total += value);
    }

    /// Drop entries at or before `cutoff`.
    fn expire(&mut self, cutoff: u64) {
        while let Some((_, values)) = self.items.pop_front_if(|(at, _)| *at <= cutoff) {
            self.totals.iter_mut().zip(values).for_each(|(total, value)| *total -= value);
        }
    }
}

/// A period with one spread.
#[derive(Debug, Clone, Copy)]
struct SpreadPeriod {
    start: u64,
    end: u64,
    spread: Decimal,
}

impl SpreadPeriod {
    fn weighted(&self) -> Decimal {
        self.spread * Decimal::from(self.end - self.start)
    }
}

/// A trade waiting for its price impact to be measured.
#[derive(Debug, Clone, Copy)]
struct Pending {
    due: u64,
    /// 1 for a buy, -1 for a sell.
    sign: Decimal,
    size: Decimal,
    paid: Decimal,
    mid: Decimal,
}

#[derive(Debug, Clone)]
struct Building {
    bucket: Bucket,
    weighted: Decimal,
    quoted_ns: u64,
    accrued_to: u64,
}

impl Building {
    fn new(start_ns: u64, length: u64, touch: Option<&Touch>) -> Self {
        let mut building = Self {
            bucket: Bucket {
                start_ns, end_ns: start_ns.saturating_add(length), mid: None, spread: None,
                traded: TradeFlow::default(), quote_flow: Decimal::ZERO,
            },
            weighted: Decimal::ZERO,
            quoted_ns: 0,
            accrued_to: start_ns,
        };
        building.see(touch);
        building
    }

    fn see(&mut self, touch: Option<&Touch>) {
        let Some(mid) = touch.map(Touch::mid) else { return };
        let range = self.bucket.mid.get_or_insert(MidRange { open: mid, high: mid, low: mid, close: mid });
        range.high = range.high.max(mid);
        range.low = range.low.min(mid);
        range.close = mid;
    }

    /// Count the spread quoted since the last call.
    fn accrue(&mut self, to: u64, touch: Option<&Touch>) {
        if let Some(touch) = touch {
            let quoted = to - self.accrued_to;
            self.weighted += touch.spread() * Decimal::from(quoted);
            self.quoted_ns += quoted;
        }
        self.accrued_to = to;
    }

    fn finish(mut self, touch: Option<&Touch>) -> Bucket {
        self.accrue(self.bucket.end_ns, touch);
        self.bucket.spread = ratio(self.weighted, Decimal::from(self.quoted_ns));
        self.bucket
    }
}

/// Features of one instrument, updated by each quote and trade.
///
/// It assumes a continuous session. Call [`Self::reset`] at the start of another one;
/// otherwise the gap between them counts as order flow.
#[derive(Debug, Clone)]
pub struct Microstructure {
    instrument_id: InstrumentId,
    config: Config,
    now: u64,
    first_at: Option<u64>,
    touch: Option<Touch>,
    /// When the current spread was first quoted.
    spread_since: u64,
    last_quote_event: u64,
    last_trade_event: u64,
    spreads: VecDeque<SpreadPeriod>,
    /// Buy, sell and unsigned volume, and value.
    trades: Rolling<4>,
    quote_flow: Rolling<1>,
    pending: VecDeque<Pending>,
    /// Volume, volume times paid, and volume times moved.
    impact: Rolling<3>,
    building: Option<Building>,
    buckets: VecDeque<Bucket>,
}

impl Microstructure {
    /// # Errors
    ///
    /// Returns an error if a duration or the number of buckets is zero.
    pub fn new(instrument_id: InstrumentId, config: Config) -> anyhow::Result<Self> {
        if [config.window_ns, config.bucket_ns, config.buckets, config.impact_ns].contains(&0) {
            anyhow::bail!("microstructure settings must be positive: {config:?}");
        }
        Ok(Self {
            instrument_id,
            config,
            now: 0,
            first_at: None,
            touch: None,
            spread_since: 0,
            last_quote_event: 0,
            last_trade_event: 0,
            spreads: VecDeque::new(),
            trades: Rolling::new(),
            quote_flow: Rolling::new(),
            pending: VecDeque::new(),
            impact: Rolling::new(),
            building: None,
            buckets: VecDeque::new(),
        })
    }

    #[must_use]
    pub const fn instrument_id(&self) -> InstrumentId {
        self.instrument_id
    }

    /// Forget everything except the time and which input has been seen.
    pub fn reset(&mut self) {
        let fresh = Self::new(self.instrument_id, self.config).expect("settings were accepted before");
        *self = Self {
            now: self.now,
            last_quote_event: self.last_quote_event,
            last_trade_event: self.last_trade_event,
            ..fresh
        };
    }

    /// Finished buckets, oldest first.
    pub fn buckets(&self) -> impl DoubleEndedIterator<Item = &Bucket> {
        self.buckets.iter()
    }

    /// Move time forward. Whatever becomes known by then is settled with the current
    /// quote, before the input that moved time is applied.
    fn advance(&mut self, to: u64) {
        let to = to.max(self.now);
        // Strictly before `to`: another quote may still arrive at `to` itself.
        while let Some(p) = self.pending.pop_front_if(|p| p.due < to) {
            if let Some(touch) = &self.touch {
                let moved = p.sign * (touch.mid() - p.mid);
                self.impact.push(p.due, [p.size, p.size * p.paid, p.size * moved]);
            }
        }
        if let Some(building) = self.building.take_if(|b| b.bucket.end_ns <= to) {
            self.buckets.push_back(building.finish(self.touch.as_ref()));
        }
        self.now = to;

        let cutoff = self.window_start();
        self.trades.expire(cutoff);
        self.quote_flow.expire(cutoff);
        self.impact.expire(cutoff);
        while self.spreads.pop_front_if(|s| s.end <= cutoff).is_some() {}
        let oldest = to.saturating_sub(self.config.bucket_ns.saturating_mul(self.config.buckets));
        while self.buckets.pop_front_if(|b| b.start_ns < oldest).is_some() {}
    }

    fn window_start(&self) -> u64 {
        self.now.saturating_sub(self.config.window_ns)
    }

    /// The bucket covering now, started from the quote in force before the new input.
    fn building(&mut self) -> &mut Building {
        let (now, length, touch) = (self.now, self.config.bucket_ns, self.touch);
        self.first_at.get_or_insert(now);
        self.building.get_or_insert_with(|| Building::new(now - now % length, length, touch.as_ref()))
    }

    /// Apply a quote. Returns false if it was ignored, being for another instrument or
    /// older than one already seen.
    pub fn on_quote(&mut self, quote: &QuoteTick) -> bool {
        let event = quote.ts_event.as_u64();
        if quote.instrument_id != self.instrument_id || event < self.last_quote_event {
            return false;
        }
        self.last_quote_event = event;
        self.advance(quote.ts_init.as_u64());

        let (now, old, new) = (self.now, self.touch, Touch::new(quote));
        let flow = old.zip(new).map_or(Decimal::ZERO, |(old, new)| flow_between(&old, &new));
        let building = self.building();
        building.accrue(now, old.as_ref());
        building.see(new.as_ref());
        building.bucket.quote_flow += flow;
        if !flow.is_zero() {
            self.quote_flow.push(now, [flow]);
        }
        if old.map(|t| t.spread()) != new.map(|t| t.spread()) {
            if let Some(old) = old
                && now > self.spread_since
            {
                self.spreads.push_back(SpreadPeriod { start: self.spread_since, end: now, spread: old.spread() });
            }
            self.spread_since = now;
        }
        self.touch = new;
        true
    }

    /// Apply a trade. Without a named aggressor, a trade above the mid counts as a buy and
    /// one below it as a sell. Returns false if it was ignored, as for quotes.
    pub fn on_trade(&mut self, trade: &TradeTick) -> bool {
        let event = trade.ts_event.as_u64();
        if trade.instrument_id != self.instrument_id || event < self.last_trade_event {
            return false;
        }
        self.last_trade_event = event;
        self.advance(trade.ts_init.as_u64());

        let (price, size, now) = (trade.price.as_decimal(), trade.size.as_decimal(), self.now);
        let mid = self.touch.as_ref().map(Touch::mid);
        let side = match trade.aggressor_side {
            AggressorSide::NoAggressor => match mid {
                Some(mid) if price > mid => AggressorSide::Buy,
                Some(mid) if price < mid => AggressorSide::Sell,
                _ => AggressorSide::NoAggressor,
            },
            named => named,
        };
        let (volumes, sign) = match side {
            AggressorSide::Buy => ([size, Decimal::ZERO, Decimal::ZERO], Decimal::ONE),
            AggressorSide::Sell => ([Decimal::ZERO, size, Decimal::ZERO], Decimal::NEGATIVE_ONE),
            AggressorSide::NoAggressor => ([Decimal::ZERO, Decimal::ZERO, size], Decimal::ZERO),
        };
        let value = price * size;
        self.trades.push(now, [volumes[0], volumes[1], volumes[2], value]);
        let traded = &mut self.building().bucket.traded;
        traded.buy += volumes[0];
        traded.sell += volumes[1];
        traded.unsigned += volumes[2];
        traded.value += value;
        traded.trades += 1;
        if let Some(mid) = mid
            && !sign.is_zero()
        {
            let due = now.saturating_add(self.config.impact_ns);
            self.pending.push_back(Pending { due, sign, size, paid: sign * (price - mid), mid });
        }
        true
    }

    /// Apply whichever input this follows; anything else is ignored.
    pub fn on_data(&mut self, data: &Data) -> bool {
        match data {
            Data::Quote(quote) => self.on_quote(quote),
            Data::Trade(trade) => self.on_trade(trade),
            _ => false,
        }
    }

    /// What is known at `now_ns`.
    ///
    /// # Errors
    ///
    /// Returns an error if later input has been seen, because the answer would include it.
    pub fn snapshot(&mut self, now_ns: u64) -> anyhow::Result<Snapshot> {
        if now_ns < self.now {
            anyhow::bail!("{} has input up to {}, after {now_ns}", self.instrument_id, self.now);
        }
        self.advance(now_ns);
        let [buy, sell, unsigned, value] = self.trades.totals;
        let [volume, paid, moved] = self.impact.totals;
        Ok(Snapshot {
            at_ns: now_ns,
            warm: self.first_at.is_some_and(|first| now_ns - first >= self.config.window_ns),
            touch: self.touch,
            average_spread: self.average_spread(),
            traded: TradeFlow { buy, sell, unsigned, value, trades: self.trades.items.len() },
            quote_flow: self.quote_flow.totals[0],
            impact: (volume > Decimal::ZERO)
                .then(|| TradeImpact { volume, paid: paid / volume, moved: moved / volume }),
            impact_slope: self.impact_slope(),
        })
    }

    fn average_spread(&self) -> Option<Decimal> {
        let cutoff = self.window_start();
        let open = self.touch.map(|t| SpreadPeriod { start: self.spread_since, end: self.now, spread: t.spread() });
        let (weighted, quoted) = self.spreads.iter().copied().chain(open)
            .map(|s| SpreadPeriod { start: s.start.max(cutoff), ..s })
            .fold((Decimal::ZERO, 0), |(weighted, quoted), s| (weighted + s.weighted(), quoted + s.end - s.start));
        ratio(weighted, Decimal::from(quoted))
    }

    fn impact_slope(&self) -> Option<Decimal> {
        let (xy, xx) = self.buckets.iter()
            .filter_map(|b| b.mid.map(|m| (b.traded.buy - b.traded.sell, m.close - m.open)))
            .fold((Decimal::ZERO, Decimal::ZERO), |(xy, xx), (x, y)| (xy + x * y, xx + x * x));
        ratio(xy, xx)
    }
}

/// Size resting in the order book, best price first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Depth {
    /// When the venue last changed the book.
    pub event_ns: u64,
    /// Price and size per level.
    pub bids: Vec<(Decimal, Decimal)>,
    pub asks: Vec<(Decimal, Decimal)>,
}

impl Depth {
    /// The best `levels` of a native book, such as the one kept in the cache.
    #[must_use]
    pub fn from_book(book: &OrderBook, levels: NonZeroUsize) -> Self {
        Self {
            event_ns: book.ts_last.as_u64(),
            bids: book.bids_as_map(Some(levels.get())).into_iter().collect(),
            asks: book.asks_as_map(Some(levels.get())).into_iter().collect(),
        }
    }

    /// The best `levels` of a recorded depth update. Empty padding levels are dropped.
    #[must_use]
    pub fn from_update(update: &OrderBookDepth, levels: NonZeroUsize) -> Self {
        let side = |orders: &[xi_model::data::BookOrder]| orders.iter()
            .map(|o| (o.price.as_decimal(), o.size.as_decimal()))
            .filter(|(_, size)| *size > Decimal::ZERO)
            .take(levels.get())
            .collect();
        Self { event_ns: update.ts_event.as_u64(), bids: side(&update.bids), asks: side(&update.asks) }
    }

    /// Total size on the bid and on the ask.
    #[must_use]
    pub fn sizes(&self) -> (Decimal, Decimal) {
        let total = |side: &[(Decimal, Decimal)]| side.iter().map(|(_, size)| *size).sum();
        (total(&self.bids), total(&self.asks))
    }

    /// Size resting, from -1 (all on the ask) to 1 (all on the bid). `None` if a side is empty.
    #[must_use]
    pub fn imbalance(&self) -> Option<Decimal> {
        let (bid, ask) = self.sizes();
        if bid.is_zero() || ask.is_zero() { None } else { ratio(bid - ask, bid + ask) }
    }

    /// What taking `quantity` now would cost per unit against the mid, positive when it
    /// hurts. `None` if the levels do not hold that much.
    #[must_use]
    pub fn cost(&self, side: OrderSide, quantity: Decimal) -> Option<Decimal> {
        let mid = (self.bids.first()?.0 + self.asks.first()?.0) / Decimal::TWO;
        let (levels, sign) = match side {
            OrderSide::Buy => (&self.asks, Decimal::ONE),
            OrderSide::Sell => (&self.bids, Decimal::NEGATIVE_ONE),
        };
        let (mut left, mut value) = (quantity, Decimal::ZERO);
        for (price, size) in levels {
            let taken = left.min(*size);
            value += taken * price;
            left -= taken;
        }
        (quantity > Decimal::ZERO && left.is_zero()).then(|| sign * (value / quantity - mid))
    }
}

/// Snapshots of recorded data at every multiple of `every_ns`, for research. Each includes
/// input available at that time and nothing later.
///
/// # Errors
///
/// Returns an error if the settings are invalid or the data is not in order of availability.
/// Data is not sorted here, because the order of simultaneous input would be a guess.
pub fn sample<'a>(
    instrument_id: InstrumentId, config: Config, data: impl IntoIterator<Item = &'a Data>, every_ns: u64,
) -> anyhow::Result<Vec<Snapshot>> {
    if every_ns == 0 {
        anyhow::bail!("the sampling interval must be positive");
    }
    let mut features = Microstructure::new(instrument_id, config)?;
    let (mut samples, mut next, mut last) = (Vec::new(), None, 0);
    for item in data {
        let at = item.ts_init().as_u64();
        if at < last {
            anyhow::bail!("data at {at} follows data at {last}");
        }
        last = at;
        while let Some(due) = next.filter(|due| *due < at) {
            samples.push(features.snapshot(due)?);
            next = Some(due + every_ns);
        }
        if features.on_data(item) {
            next.get_or_insert(at.next_multiple_of(every_ns));
        }
    }
    if let Some(due) = next.filter(|due| *due == last) {
        samples.push(features.snapshot(due)?);
    }
    Ok(samples)
}

/// Change in the mid from each sample to the one `steps` later.
///
/// This looks ahead by design: use it to judge features after the event, never as one.
#[must_use]
pub fn forward_moves(samples: &[Snapshot], steps: usize) -> Vec<Option<Decimal>> {
    let mid = |s: &Snapshot| s.touch.as_ref().map(Touch::mid);
    samples.iter().enumerate()
        .map(|(i, s)| Some(mid(samples.get(i + steps)?)? - mid(s)?))
        .collect()
}
