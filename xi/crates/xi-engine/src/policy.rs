//! Child policies: how an Xi parent is worked (M5, ADR-0003).
//!
//! A [`ChildPolicy`] is a pure function from a [`PolicyView`] (ledger totals, clock,
//! quote, traded volume) to one [`Decision`]. It holds configuration only, so the same
//! view always gives the same decision and a restarted parent needs no policy state.
//! The hosting algorithm owns orders and enforces ledger capacity and the parent limit
//! price, whatever a policy asks for.
//!
//! Built-in policies (`xi_policy`):
//! - `slice` (default): fixed slices, one at a time.
//! - `twap`: equal quantity per time bucket.
//! - `vwap`: quantity per time bucket following a supplied volume curve.
//! - `pov`: a fixed share of the volume traded since the parent started.
//! - `adaptive`: `twap` that may run ahead when enough size is offered at a tight spread.
//! - `pressure`: `twap` that may run ahead when the market is about to move against it (M8).
//!
//! Quantities are instrument size atoms and prices are instrument price atoms.

use std::{collections::BTreeMap, fmt::Debug, num::NonZeroUsize};

use crate::{
    microstructure::{Config, Depth, Snapshot, Touch, bps},
    native_parent::decimal_atoms,
};

const BPS: u128 = 10_000;
const NANOS_PER_SEC: u64 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quote {
    pub bid: i64,
    pub ask: i64,
    pub bid_size: u64,
    pub ask_size: u64,
}

/// The parent's single working child.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Working {
    pub price: Option<i64>,
    pub remaining: u64,
}

/// Market signals a policy asks its host to follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignalNeeds {
    pub config: Config,
    /// Order book levels to read; `None` when quotes and trades are enough.
    pub levels: Option<NonZeroUsize>,
}

/// Market signals at the time of a decision, followed since the parent was registered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signals {
    pub features: Snapshot,
    /// `None` unless levels were asked for and the book has both sides.
    pub depth: Option<Depth>,
}

/// Buying pressure in basis points, from -10000 (all selling) to 10000 (all buying).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pressure {
    /// The signals cover their whole window.
    pub warm: bool,
    /// Resting size: the order book if levels were asked for, otherwise the touch.
    pub book: Option<i64>,
    /// Signed traded volume.
    pub trades: Option<i64>,
}

impl SignalNeeds {
    /// Missing book levels are reported as missing, never replaced by the touch.
    #[must_use]
    pub fn pressure(&self, signals: &Signals) -> Pressure {
        let features = &signals.features;
        let book = match self.levels {
            Some(_) => signals.depth.as_ref().and_then(Depth::imbalance),
            None => features.touch.as_ref().map(Touch::imbalance),
        };
        Pressure { warm: features.warm, book: book.map(bps), trades: features.traded.imbalance().map(bps) }
    }
}

/// Everything a policy may base a decision on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyView {
    pub now_ns: u64,
    pub start_ns: u64,
    pub side: Side,
    /// Parent limit price; `None` for a market parent.
    pub limit: Option<i64>,
    pub target: u64,
    pub filled: u64,
    /// Quantity neither filled nor reserved by the working child.
    pub available: u64,
    pub children: usize,
    pub working: Option<Working>,
    pub quote: Option<Quote>,
    /// Volume traded in the instrument since the parent started (policies that need trades).
    pub market_volume: u64,
    /// Present only for a policy that asks for them with [`ChildPolicy::signals`].
    pub signals: Option<Signals>,
    pub price_tick: i64,
    pub lot: u64,
    pub min_quantity: u64,
}

impl PolicyView {
    fn elapsed_ns(&self) -> u64 {
        self.now_ns.saturating_sub(self.start_ns)
    }

    /// Price and size on the side this parent would trade against.
    fn far(&self) -> Option<(i64, u64)> {
        self.quote.map(|q| match self.side {
            Side::Buy => (q.ask, q.ask_size),
            Side::Sell => (q.bid, q.bid_size),
        })
    }

    /// Price for joining the near side of the market, never beyond the parent limit.
    #[must_use]
    pub fn join_price(&self) -> Option<i64> {
        self.quote.map(|q| match self.side {
            Side::Buy => self.limit.map_or(q.bid, |l| l.min(q.bid)),
            Side::Sell => self.limit.map_or(q.ask, |l| l.max(q.ask)),
        })
    }

    /// Price at which a limited parent can take liquidity now, if any.
    #[must_use]
    pub fn cross_price(&self) -> Option<i64> {
        self.far().map(|(px, _)| px).filter(|px| match (self.side, self.limit) {
            (_, None) => true,
            (Side::Buy, Some(limit)) => *px <= limit,
            (Side::Sell, Some(limit)) => *px >= limit,
        })
    }

    /// A market parent can always cross; a limited one needs a price within its limit.
    #[must_use]
    pub fn can_cross(&self) -> bool {
        self.limit.is_none() || self.cross_price().is_some()
    }

    fn min_child(&self) -> u64 {
        self.min_quantity.max(self.lot)
    }

    /// Largest valid child for `want` out of `free`. Never leaves an untradable
    /// remainder, and exceeds `max_child` only when nothing else could complete the parent.
    fn size(&self, want: u64, free: u64, max_child: u64) -> Option<u64> {
        let floor = |q: u64| q - q % self.lot.max(1);
        let min = self.min_child();
        let mut quantity = floor(want.min(max_child).min(free));
        let left = free - quantity;
        if left > 0 && left < min {
            quantity = quantity.min(floor(free.saturating_sub(min)));
        }
        if quantity >= min {
            Some(quantity)
        } else {
            (want >= free && floor(free) >= min).then_some(floor(free))
        }
    }
}

/// Where a child is priced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// Take liquidity now: a market child, or an immediate-or-cancel limit at the touch
    /// for a limited parent.
    Cross,
    /// Rest on the near side of the market.
    Join,
    /// Rest at the parent limit price.
    AtLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelReason {
    /// The market moved away from the resting child; a resting replacement is a reprice.
    Drift,
    /// The quantity is needed to take liquidity.
    Urgency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Wait,
    Submit { quantity: u64, placement: Placement, finish: bool },
    /// Cancel the working child; the policy is asked again once that is confirmed.
    CancelWorking(CancelReason),
    /// End the parent and report any shortfall.
    Stop,
}

pub trait ChildPolicy: Debug {
    /// Increase whenever the same view would give a different decision.
    fn version(&self) -> u32;
    /// Cumulative quantity the schedule calls for now.
    fn due(&self, view: &PolicyView) -> u64;
    fn decide(&self, view: &PolicyView) -> Decision;
    fn needs_quotes(&self) -> bool {
        true
    }
    fn needs_trades(&self) -> bool {
        false
    }
    /// Market signals to follow for this parent.
    fn signals(&self) -> Option<SignalNeeds> {
        None
    }
    /// Market volume to assume when resuming a parent whose observed volume was lost.
    fn resume_volume(&self, _filled: u64) -> u64 {
        0
    }
}

/// Envelope parameters available to a policy factory.
#[derive(Debug, Clone)]
pub struct PolicyParams {
    pub values: BTreeMap<String, String>,
    pub target: u64,
    /// Instrument size precision, for exact quantity parsing.
    pub precision: u8,
    pub limited: bool,
}

pub type PolicyFactory = fn(&PolicyParams) -> Result<Box<dyn ChildPolicy>, &'static str>;

impl PolicyParams {
    /// Refuse any `xi_` parameter not listed, so a misspelling is never silently ignored.
    ///
    /// # Errors
    ///
    /// Returns `XI_UNKNOWN_PARAMETER`.
    pub fn allow(&self, keys: &[&str]) -> Result<(), &'static str> {
        let known = |k: &str| {
            keys.contains(&k) || matches!(k, "xi_policy" | "xi_interval_secs" | "xi_start_at_ns")
        };
        if self.values.keys().any(|k| k.starts_with("xi_") && !known(k)) {
            return Err("XI_UNKNOWN_PARAMETER");
        }
        Ok(())
    }

    /// An optional exact, positive quantity.
    ///
    /// # Errors
    ///
    /// Returns `reason` if the value is not exact or not positive.
    pub fn quantity(&self, key: &str, reason: &'static str) -> Result<Option<u64>, &'static str> {
        self.values.get(key).map(|v| {
            decimal_atoms(v, self.precision).ok().filter(|q| *q > 0).ok_or(reason)
        }).transpose()
    }

    /// An optional whole number within `range`.
    ///
    /// # Errors
    ///
    /// Returns `reason` if the value is not a whole number in range.
    pub fn whole(
        &self, key: &str, range: std::ops::RangeInclusive<u64>, reason: &'static str,
    ) -> Result<Option<u64>, &'static str> {
        self.values.get(key).map(|v| {
            v.parse::<u64>().ok().filter(|n| range.contains(n)).ok_or(reason)
        }).transpose()
    }
}

/// Built-in policy factory by name.
#[must_use]
pub fn builtin(name: &str) -> Option<PolicyFactory> {
    match name {
        "slice" => Some(slice),
        "twap" => Some(twap),
        "vwap" => Some(vwap),
        "pov" => Some(pov),
        "adaptive" => Some(adaptive),
        "pressure" => Some(pressure),
        _ => None,
    }
}

#[derive(Debug)]
struct Slice {
    slice: u64,
    limited: bool,
}

impl ChildPolicy for Slice {
    fn version(&self) -> u32 { 1 }
    fn needs_quotes(&self) -> bool { false }
    fn due(&self, view: &PolicyView) -> u64 { view.target }
    fn decide(&self, view: &PolicyView) -> Decision {
        let quantity = self.slice.min(view.available);
        if view.working.is_some() || quantity == 0 {
            return Decision::Wait;
        }
        Decision::Submit {
            quantity,
            placement: if self.limited { Placement::AtLimit } else { Placement::Cross },
            finish: quantity < self.slice && view.children > 0,
        }
    }
}

fn slice(p: &PolicyParams) -> Result<Box<dyn ChildPolicy>, &'static str> {
    p.allow(&["xi_slice_qty"])?;
    let slice = p.quantity("xi_slice_qty", "XI_INVALID_SLICE_QTY")?.ok_or("XI_INVALID_SLICE_QTY")?;
    Ok(Box::new(Slice { slice, limited: p.limited }))
}

/// How readily a scheduled policy gives up the spread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Urgency {
    /// Rest until the horizon, then take the remainder.
    Passive,
    /// Rest, but take whatever falls behind schedule by more than the tolerance.
    Neutral,
    /// Take the scheduled quantity as soon as it is due.
    Aggressive,
}

/// Placement rules shared by the scheduled policies.
#[derive(Debug)]
struct Tactic {
    urgency: Urgency,
    max_behind: u64,
    max_child: u64,
    reprice_ticks: i64,
}

const TACTIC_KEYS: [&str; 4] =
    ["xi_urgency", "xi_max_behind_qty", "xi_max_child_qty", "xi_reprice_ticks"];

impl Tactic {
    fn parse(p: &PolicyParams, default_behind: Option<u64>) -> Result<Self, &'static str> {
        let urgency = match p.values.get("xi_urgency").map(String::as_str) {
            Some("passive") => Urgency::Passive,
            None | Some("neutral") => Urgency::Neutral,
            Some("aggressive") => Urgency::Aggressive,
            Some(_) => return Err("XI_INVALID_URGENCY"),
        };
        let max_behind = p.quantity("xi_max_behind_qty", "XI_INVALID_MAX_BEHIND")?.or(default_behind);
        if urgency == Urgency::Neutral && max_behind.is_none() {
            return Err("XI_INVALID_MAX_BEHIND");
        }
        Ok(Self {
            urgency,
            max_behind: max_behind.unwrap_or(0),
            max_child: p.quantity("xi_max_child_qty", "XI_INVALID_MAX_CHILD")?.unwrap_or(u64::MAX),
            reprice_ticks: p.whole("xi_reprice_ticks", 1..=1_000_000, "XI_INVALID_REPRICE_TICKS")?
                .unwrap_or(1) as i64,
        })
    }

    /// Take `want` now, cancelling the working child first. `None` if no valid child fits.
    fn take(&self, view: &PolicyView, want: u64, finish: bool) -> Option<Decision> {
        let free = view.available + view.working.map_or(0, |w| w.remaining);
        let quantity = view.size(want, free, self.max_child)?;
        Some(if view.working.is_some() {
            Decision::CancelWorking(CancelReason::Urgency)
        } else {
            Decision::Submit { quantity, placement: Placement::Cross, finish }
        })
    }

    /// Take up to `size`, but no more than `max_ahead_bps` of the target beyond the schedule.
    fn run_ahead(&self, view: &PolicyView, due: u64, max_ahead_bps: u64, size: u64) -> Option<Decision> {
        if !view.can_cross() {
            return None;
        }
        let ahead = u128::from(view.target) * u128::from(max_ahead_bps) / BPS;
        let ceiling = (u128::from(due) + ahead).min(u128::from(view.target)) as u64;
        self.take(view, ceiling.saturating_sub(view.filled).min(size), false)
    }

    fn drifted(&self, view: &PolicyView, working: Working) -> bool {
        let (Some(join), Some(price)) = (view.join_price(), working.price) else { return false };
        let away = match view.side {
            Side::Buy => join.saturating_sub(price),
            Side::Sell => price.saturating_sub(join),
        };
        away >= self.reprice_ticks.saturating_mul(view.price_tick)
    }

    /// Track a schedule that calls for `due` in total by now.
    fn track(&self, view: &PolicyView, due: u64, ended: bool) -> Decision {
        if view.working.is_none() && view.available < view.min_child() {
            return Decision::Stop;
        }
        if ended {
            if !view.can_cross() {
                return Decision::Stop;
            }
            return self.take(view, u64::MAX, true).unwrap_or(Decision::Stop);
        }
        let behind = due.saturating_sub(view.filled);
        let overdue = match self.urgency {
            Urgency::Passive => 0,
            Urgency::Neutral => behind.saturating_sub(self.max_behind),
            Urgency::Aggressive => behind,
        };
        if overdue > 0
            && view.can_cross()
            && let Some(decision) = self.take(view, overdue, false)
        {
            return decision;
        }
        if let Some(working) = view.working {
            return if self.drifted(view, working) {
                Decision::CancelWorking(CancelReason::Drift)
            } else {
                Decision::Wait
            };
        }
        match (view.join_price(), view.size(behind, view.available, self.max_child)) {
            (Some(_), Some(quantity)) =>
                Decision::Submit { quantity, placement: Placement::Join, finish: false },
            _ => Decision::Wait,
        }
    }
}

/// Cumulative quantity over equal time buckets. The first bucket is due immediately.
#[derive(Debug)]
struct Curve {
    horizon_ns: u64,
    /// Running totals of the bucket weights.
    cumulative: Vec<u64>,
}

impl Curve {
    fn new(horizon_ns: u64, weights: &[u64]) -> Option<Self> {
        let mut total = 0u64;
        let mut cumulative = Vec::with_capacity(weights.len());
        for weight in weights {
            total = total.checked_add(*weight)?;
            cumulative.push(total);
        }
        // Every bucket must last at least a nanosecond.
        (total > 0 && horizon_ns >= weights.len() as u64).then_some(Self { horizon_ns, cumulative })
    }

    fn through(&self, target: u64, bucket: usize) -> u64 {
        let total = *self.cumulative.last().expect("curve has buckets");
        (u128::from(target) * u128::from(self.cumulative[bucket]) / u128::from(total)) as u64
    }

    fn due(&self, view: &PolicyView) -> u64 {
        let n = self.cumulative.len();
        let bucket = u128::from(view.elapsed_ns()) * n as u128 / u128::from(self.horizon_ns);
        self.through(view.target, usize::try_from(bucket).unwrap_or(usize::MAX).min(n - 1))
    }

    fn ended(&self, view: &PolicyView) -> bool {
        view.elapsed_ns() >= self.horizon_ns
    }

    fn largest_bucket(&self, target: u64) -> u64 {
        (0..self.cumulative.len())
            .map(|i| self.through(target, i) - if i == 0 { 0 } else { self.through(target, i - 1) })
            .max()
            .unwrap_or(target)
    }
}

/// Upper bound on buckets, so parameters cannot request an unbounded allocation.
const MAX_BUCKETS: u64 = 10_000;

fn horizon_ns(p: &PolicyParams) -> Result<u64, &'static str> {
    p.whole("xi_horizon_secs", 1..=u64::MAX / NANOS_PER_SEC, "XI_INVALID_HORIZON")?
        .map(|secs| secs * NANOS_PER_SEC)
        .ok_or("XI_INVALID_HORIZON")
}

fn even_curve(p: &PolicyParams) -> Result<Curve, &'static str> {
    let slices = p.whole("xi_slices", 1..=MAX_BUCKETS, "XI_INVALID_SLICES")?.ok_or("XI_INVALID_SLICES")?;
    Curve::new(horizon_ns(p)?, &vec![1; slices as usize]).ok_or("XI_INVALID_HORIZON")
}

/// TWAP and VWAP: the same schedule with even or supplied weights.
#[derive(Debug)]
struct Scheduled {
    curve: Curve,
    tactic: Tactic,
}

impl ChildPolicy for Scheduled {
    fn version(&self) -> u32 { 1 }
    fn due(&self, view: &PolicyView) -> u64 { self.curve.due(view) }
    fn decide(&self, view: &PolicyView) -> Decision {
        self.tactic.track(view, self.curve.due(view), self.curve.ended(view))
    }
}

fn twap(p: &PolicyParams) -> Result<Box<dyn ChildPolicy>, &'static str> {
    p.allow(&[&TACTIC_KEYS[..], &["xi_horizon_secs", "xi_slices"]].concat())?;
    let curve = even_curve(p)?;
    let tactic = Tactic::parse(p, Some(curve.largest_bucket(p.target)))?;
    Ok(Box::new(Scheduled { curve, tactic }))
}

fn vwap(p: &PolicyParams) -> Result<Box<dyn ChildPolicy>, &'static str> {
    const REASON: &str = "XI_INVALID_VOLUME_CURVE";
    p.allow(&[&TACTIC_KEYS[..], &["xi_horizon_secs", "xi_volume_curve"]].concat())?;
    let weights = p.values.get("xi_volume_curve").ok_or(REASON)?
        .split(',')
        .map(|w| w.trim().parse::<u64>().map_err(|_| REASON))
        .collect::<Result<Vec<_>, _>>()?;
    if weights.len() as u64 > MAX_BUCKETS {
        return Err(REASON);
    }
    let curve = Curve::new(horizon_ns(p)?, &weights).ok_or(REASON)?;
    let tactic = Tactic::parse(p, Some(curve.largest_bucket(p.target)))?;
    Ok(Box::new(Scheduled { curve, tactic }))
}

#[derive(Debug)]
struct Pov {
    rate_bps: u64,
    tactic: Tactic,
}

impl ChildPolicy for Pov {
    fn version(&self) -> u32 { 1 }
    fn needs_trades(&self) -> bool { true }
    fn due(&self, view: &PolicyView) -> u64 {
        let share = u128::from(view.market_volume) * u128::from(self.rate_bps) / BPS;
        share.min(u128::from(view.target)) as u64
    }
    fn decide(&self, view: &PolicyView) -> Decision {
        self.tactic.track(view, self.due(view), false)
    }
    fn resume_volume(&self, filled: u64) -> u64 {
        let volume = (u128::from(filled) * BPS).div_ceil(u128::from(self.rate_bps));
        u64::try_from(volume).unwrap_or(u64::MAX)
    }
}

fn pov(p: &PolicyParams) -> Result<Box<dyn ChildPolicy>, &'static str> {
    p.allow(&[&TACTIC_KEYS[..], &["xi_participation_bps"]].concat())?;
    let rate_bps = p.whole("xi_participation_bps", 1..=10_000, "XI_INVALID_PARTICIPATION")?
        .ok_or("XI_INVALID_PARTICIPATION")?;
    Ok(Box::new(Pov { rate_bps, tactic: Tactic::parse(p, None)? }))
}

#[derive(Debug)]
struct Adaptive {
    curve: Curve,
    tactic: Tactic,
    /// Displayed size that counts as an opportunity.
    opportunity: u64,
    max_ahead_bps: u64,
    tight_ticks: i64,
}

impl ChildPolicy for Adaptive {
    fn version(&self) -> u32 { 1 }
    fn due(&self, view: &PolicyView) -> u64 { self.curve.due(view) }
    fn decide(&self, view: &PolicyView) -> Decision {
        let (due, ended) = (self.curve.due(view), self.curve.ended(view));
        if !ended
            && let (Some(quote), Some((_, size))) = (view.quote, view.far())
            && size >= self.opportunity
            && quote.ask.saturating_sub(quote.bid) <= self.tight_ticks.saturating_mul(view.price_tick)
            && let Some(decision) = self.tactic.run_ahead(view, due, self.max_ahead_bps, size)
        {
            return decision;
        }
        self.tactic.track(view, due, ended)
    }
}

fn adaptive(p: &PolicyParams) -> Result<Box<dyn ChildPolicy>, &'static str> {
    p.allow(&[&TACTIC_KEYS[..], &["xi_horizon_secs", "xi_slices", "xi_opportunity_qty",
        "xi_max_ahead_bps", "xi_tight_ticks"]].concat())?;
    let curve = even_curve(p)?;
    let tactic = Tactic::parse(p, Some(curve.largest_bucket(p.target)))?;
    Ok(Box::new(Adaptive {
        curve,
        tactic,
        opportunity: p.quantity("xi_opportunity_qty", "XI_INVALID_OPPORTUNITY")?
            .ok_or("XI_INVALID_OPPORTUNITY")?,
        max_ahead_bps: p.whole("xi_max_ahead_bps", 0..=10_000, "XI_INVALID_MAX_AHEAD")?.unwrap_or(1_000),
        tight_ticks: p.whole("xi_tight_ticks", 1..=1_000_000, "XI_INVALID_TIGHT_TICKS")?.unwrap_or(1) as i64,
    }))
}

/// `twap` that takes liquidity early when resting size and recent trades both press
/// against the parent. Without usable signals it is `twap`.
#[derive(Debug)]
struct PressureAware {
    curve: Curve,
    tactic: Tactic,
    needs: SignalNeeds,
    threshold_bps: i64,
    max_ahead_bps: u64,
}

impl PressureAware {
    fn adverse(&self, view: &PolicyView) -> bool {
        let Some(pressure) = view.signals.as_ref().map(|s| self.needs.pressure(s)) else { return false };
        let against = |value: Option<i64>| value.is_some_and(|v| match view.side {
            Side::Buy => v >= self.threshold_bps,
            Side::Sell => v <= -self.threshold_bps,
        });
        pressure.warm && against(pressure.book) && against(pressure.trades)
    }
}

impl ChildPolicy for PressureAware {
    fn version(&self) -> u32 { 1 }
    fn due(&self, view: &PolicyView) -> u64 { self.curve.due(view) }
    fn signals(&self) -> Option<SignalNeeds> { Some(self.needs) }
    fn decide(&self, view: &PolicyView) -> Decision {
        let (due, ended) = (self.curve.due(view), self.curve.ended(view));
        if !ended
            && self.adverse(view)
            && let Some((_, size)) = view.far()
            && let Some(decision) = self.tactic.run_ahead(view, due, self.max_ahead_bps, size)
        {
            return decision;
        }
        self.tactic.track(view, due, ended)
    }
}

fn pressure(p: &PolicyParams) -> Result<Box<dyn ChildPolicy>, &'static str> {
    p.allow(&[&TACTIC_KEYS[..], &["xi_horizon_secs", "xi_slices", "xi_signal_secs", "xi_signal_bps",
        "xi_depth_levels", "xi_max_ahead_bps"]].concat())?;
    let curve = even_curve(p)?;
    let tactic = Tactic::parse(p, Some(curve.largest_bucket(p.target)))?;
    let window = p.whole("xi_signal_secs", 1..=86_400, "XI_INVALID_SIGNAL_WINDOW")?.unwrap_or(30);
    let levels = p.whole("xi_depth_levels", 1..=1_000, "XI_INVALID_DEPTH_LEVELS")?;
    Ok(Box::new(PressureAware {
        curve,
        tactic,
        needs: SignalNeeds {
            config: Config { window_ns: window * NANOS_PER_SEC, ..Config::default() },
            levels: levels.and_then(|n| NonZeroUsize::new(n as usize)),
        },
        threshold_bps: p.whole("xi_signal_bps", 1..=10_000, "XI_INVALID_SIGNAL_THRESHOLD")?.unwrap_or(3_000) as i64,
        max_ahead_bps: p.whole("xi_max_ahead_bps", 0..=10_000, "XI_INVALID_MAX_AHEAD")?.unwrap_or(1_000),
    }))
}

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;

    use crate::microstructure::TradeFlow;

    use super::*;

    const SEC: u64 = NANOS_PER_SEC;

    fn build(target: u64, limited: bool, values: &[(&str, &str)]) -> Result<Box<dyn ChildPolicy>, &'static str> {
        let values: BTreeMap<String, String> =
            values.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect();
        let factory = builtin(&values["xi_policy"]).unwrap();
        factory(&PolicyParams { values, target, precision: 0, limited })
    }

    fn view(target: u64) -> PolicyView {
        PolicyView {
            now_ns: 0, start_ns: 0, side: Side::Buy, limit: None, target, filled: 0,
            available: target, children: 0, working: None,
            quote: Some(Quote { bid: 99, ask: 101, bid_size: 50, ask_size: 50 }),
            market_volume: 0, signals: None, price_tick: 1, lot: 1, min_quantity: 1,
        }
    }

    fn submit(quantity: u64, placement: Placement) -> Decision {
        Decision::Submit { quantity, placement, finish: false }
    }

    #[test]
    fn schedules_are_exact_and_monotonic() {
        let twap = build(100, false, &[("xi_policy", "twap"), ("xi_horizon_secs", "3"), ("xi_slices", "3")]).unwrap();
        let vwap = build(100, false,
            &[("xi_policy", "vwap"), ("xi_horizon_secs", "3"), ("xi_volume_curve", "1,2,1")]).unwrap();
        let due = |p: &dyn ChildPolicy, secs| p.due(&PolicyView { now_ns: secs * SEC, ..view(100) });
        assert_eq!([0, 1, 2, 3, 9].map(|s| due(twap.as_ref(), s)), [33, 66, 100, 100, 100]);
        assert_eq!([0, 1, 2, 3, 9].map(|s| due(vwap.as_ref(), s)), [25, 75, 100, 100, 100]);
    }

    #[test]
    fn neutral_rests_then_takes_only_what_is_overdue() {
        let p = build(90, false, &[("xi_policy", "twap"), ("xi_horizon_secs", "3"), ("xi_slices", "3")]).unwrap();
        assert_eq!(p.decide(&view(90)), submit(30, Placement::Join));
        let resting = PolicyView {
            available: 60, children: 1, working: Some(Working { price: Some(99), remaining: 30 }), ..view(90)
        };
        assert_eq!(p.decide(&resting), Decision::Wait);
        let late = PolicyView { now_ns: SEC, ..resting };
        assert_eq!(p.decide(&late), Decision::CancelWorking(CancelReason::Urgency));
        let cancelled = PolicyView { available: 90, working: None, ..late };
        assert_eq!(p.decide(&cancelled), submit(30, Placement::Cross));
        let ended = PolicyView { now_ns: 3 * SEC, ..cancelled };
        assert_eq!(p.decide(&ended),
            Decision::Submit { quantity: 90, placement: Placement::Cross, finish: true });
    }

    #[test]
    fn drift_reprices_only_when_the_market_moves_away_within_the_limit() {
        let p = build(90, true, &[("xi_policy", "twap"), ("xi_horizon_secs", "3"), ("xi_slices", "3"),
            ("xi_urgency", "passive"), ("xi_reprice_ticks", "2")]).unwrap();
        for (side, limit, away, toward) in [(Side::Buy, 105, 1, -1), (Side::Sell, 95, -1, 1)] {
            let rest = if side == Side::Buy { 99 } else { 101 };
            let at = |shift: i64, limit| PolicyView {
                side, limit: Some(limit), available: 60, working: Some(Working { price: Some(rest), remaining: 30 }),
                quote: Some(Quote { bid: 99 + shift, ask: 101 + shift, bid_size: 1, ask_size: 1 }), ..view(90)
            };
            assert_eq!(p.decide(&at(away, limit)), Decision::Wait);
            assert_eq!(p.decide(&at(2 * away, limit)), Decision::CancelWorking(CancelReason::Drift));
            assert_eq!(p.decide(&at(9 * toward, limit)), Decision::Wait, "never chase a better price");
            assert_eq!(p.decide(&at(9 * away, rest)), Decision::Wait, "already at the limit");
        }
    }

    #[test]
    fn a_limited_parent_never_crosses_its_limit_and_stops_at_the_horizon() {
        let p = build(90, true, &[("xi_policy", "twap"), ("xi_horizon_secs", "3"), ("xi_slices", "3"),
            ("xi_urgency", "aggressive")]).unwrap();
        let v = PolicyView { limit: Some(100), ..view(90) };
        assert_eq!(p.decide(&v), submit(30, Placement::Join));
        assert_eq!(p.decide(&PolicyView { limit: Some(101), ..v.clone() }), submit(30, Placement::Cross));
        assert_eq!(p.decide(&PolicyView { now_ns: 3 * SEC, ..v }), Decision::Stop);
    }

    #[test]
    fn pov_follows_volume_and_resumes_at_its_filled_quantity() {
        let p = build(1000, false, &[("xi_policy", "pov"), ("xi_participation_bps", "1500"),
            ("xi_urgency", "aggressive")]).unwrap();
        assert_eq!(p.decide(&view(1000)), Decision::Wait);
        let v = PolicyView { market_volume: 1000, filled: 100, available: 900, ..view(1000) };
        assert_eq!(p.decide(&v), submit(50, Placement::Cross));
        for filled in [0, 1, 7, 999, 1000] {
            let volume = p.resume_volume(filled);
            assert_eq!(p.due(&PolicyView { market_volume: volume, ..view(1000) }), filled);
        }
    }

    #[test]
    fn adaptive_runs_ahead_only_for_displayed_size_at_a_tight_spread() {
        let p = build(100, false, &[("xi_policy", "adaptive"), ("xi_horizon_secs", "10"), ("xi_slices", "10"),
            ("xi_opportunity_qty", "40"), ("xi_max_ahead_bps", "2000")]).unwrap();
        let with = |bid, ask_size| PolicyView {
            quote: Some(Quote { bid, ask: 101, bid_size: 1, ask_size }), ..view(100)
        };
        assert_eq!(p.decide(&with(100, 40)), submit(30, Placement::Cross));
        assert_eq!(p.decide(&with(100, 39)), submit(10, Placement::Join));
        assert_eq!(p.decide(&with(99, 40)), submit(10, Placement::Join));
        let ahead = PolicyView { filled: 30, available: 70, ..with(100, 40) };
        assert_eq!(p.decide(&ahead), Decision::Wait, "the ceiling caps running ahead");
    }

    /// Signals with the given size shown on each side and volume traded on each side.
    fn signals(warm: bool, shown: [i64; 2], traded: [i64; 2]) -> Option<Signals> {
        let [bid_size, ask_size, buy, sell] = [shown[0], shown[1], traded[0], traded[1]].map(Decimal::from);
        Some(Signals {
            features: Snapshot {
                at_ns: 0, warm,
                touch: Some(Touch { bid: Decimal::from(99), ask: Decimal::from(101), bid_size, ask_size, event_ns: 0 }),
                average_spread: None,
                traded: TradeFlow { buy, sell, trades: 1, ..TradeFlow::default() },
                quote_flow: Decimal::ZERO, impact: None, impact_slope: None,
            },
            depth: None,
        })
    }

    #[test]
    fn pressure_runs_ahead_only_when_size_and_trades_both_press_against_it() {
        let values = [("xi_policy", "pressure"), ("xi_horizon_secs", "10"), ("xi_slices", "10"),
            ("xi_signal_bps", "5000"), ("xi_max_ahead_bps", "2000")];
        let p = build(100, false, &values).unwrap();
        let early = submit(30, Placement::Cross);
        let plain = submit(10, Placement::Join);
        let decide = |side, signals| p.decide(&PolicyView { side, signals, ..view(100) });
        // 75 against 25 is exactly 5000 basis points.
        assert_eq!(decide(Side::Buy, signals(true, [75, 25], [75, 25])), early);
        assert_eq!(decide(Side::Sell, signals(true, [25, 75], [25, 75])), early);
        for (side, signals) in [
            (Side::Buy, None),
            (Side::Buy, signals(false, [75, 25], [75, 25])),
            (Side::Buy, signals(true, [74, 26], [75, 25])),
            (Side::Buy, signals(true, [75, 25], [74, 26])),
            (Side::Buy, signals(true, [75, 25], [0, 0])),
            (Side::Buy, signals(true, [25, 75], [25, 75])),
            (Side::Sell, signals(true, [75, 25], [75, 25])),
        ] {
            assert_eq!(decide(side, signals.clone()), plain, "{side:?} {signals:?}");
        }
        let ahead = PolicyView { filled: 30, available: 70, signals: signals(true, [9, 1], [9, 1]), ..view(100) };
        assert_eq!(p.decide(&ahead), Decision::Wait, "the ceiling caps running ahead");
        let limited = build(100, true, &values).unwrap();
        let beyond = PolicyView { limit: Some(100), signals: signals(true, [9, 1], [9, 1]), ..view(100) };
        assert_eq!(limited.decide(&beyond), plain, "never past the parent limit");
    }

    #[test]
    fn pressure_from_the_book_is_never_replaced_by_the_touch() {
        let p = build(100, false, &[("xi_policy", "pressure"), ("xi_horizon_secs", "10"), ("xi_slices", "10"),
            ("xi_depth_levels", "5")]).unwrap();
        let mut v = PolicyView { signals: signals(true, [9, 1], [9, 1]), ..view(100) };
        assert_eq!(p.decide(&v), submit(10, Placement::Join), "the book is missing");
        let level = |price: i64, size: i64| (Decimal::from(price), Decimal::from(size));
        for (bid, expected) in [(90, submit(20, Placement::Cross)), (10, submit(10, Placement::Join))] {
            v.signals.as_mut().unwrap().depth =
                Some(Depth { event_ns: 0, bids: vec![level(99, bid)], asks: vec![level(101, 100 - bid)] });
            assert_eq!(p.decide(&v), expected);
        }
    }

    #[test]
    fn children_respect_lots_and_never_strand_a_remainder() {
        let v = |available| PolicyView { lot: 5, min_quantity: 10, available, ..view(100) };
        assert_eq!(v(100).size(23, 100, u64::MAX), Some(20));
        assert_eq!(v(100).size(9, 100, u64::MAX), None);
        assert_eq!(v(25).size(20, 25, u64::MAX), Some(15), "leaves a tradable 10");
        assert_eq!(v(15).size(10, 15, u64::MAX), None, "waits until everything is due");
        assert_eq!(v(15).size(15, 15, 10), Some(15), "completes rather than stranding 5");
        let p = build(100, false, &[("xi_policy", "twap"), ("xi_horizon_secs", "3"), ("xi_slices", "3")]).unwrap();
        assert_eq!(p.decide(&PolicyView { filled: 95, ..v(5) }), Decision::Stop);
    }

    #[test]
    fn invalid_parameters_are_refused() {
        let timed = [("xi_horizon_secs", "3"), ("xi_slices", "3")];
        let refuse = |policy: &'static str, extra: &[(&'static str, &'static str)]| {
            let mut values = vec![("xi_policy", policy)];
            values.extend(extra);
            build(100, false, &values).unwrap_err()
        };
        assert_eq!(refuse("twap", &timed[1..]), "XI_INVALID_HORIZON");
        assert_eq!(refuse("twap", &timed[..1]), "XI_INVALID_SLICES");
        assert_eq!(refuse("twap", &[timed[0], timed[1], ("xi_urgncy", "passive")]), "XI_UNKNOWN_PARAMETER");
        assert_eq!(refuse("twap", &[timed[0], timed[1], ("xi_urgency", "fast")]), "XI_INVALID_URGENCY");
        assert_eq!(refuse("vwap", &[timed[0], ("xi_volume_curve", "0,0")]), "XI_INVALID_VOLUME_CURVE");
        assert_eq!(refuse("vwap", &[timed[0], ("xi_volume_curve", "1,-1")]), "XI_INVALID_VOLUME_CURVE");
        assert_eq!(refuse("pov", &[("xi_participation_bps", "10001")]), "XI_INVALID_PARTICIPATION");
        assert_eq!(refuse("pov", &[("xi_participation_bps", "100")]), "XI_INVALID_MAX_BEHIND");
        assert_eq!(refuse("adaptive", &timed), "XI_INVALID_OPPORTUNITY");
        assert_eq!(refuse("pressure", &[timed[0], timed[1], ("xi_signal_secs", "0")]), "XI_INVALID_SIGNAL_WINDOW");
        assert_eq!(refuse("pressure", &[timed[0], timed[1], ("xi_signal_bps", "0")]), "XI_INVALID_SIGNAL_THRESHOLD");
        assert_eq!(refuse("pressure", &[timed[0], timed[1], ("xi_depth_levels", "0")]), "XI_INVALID_DEPTH_LEVELS");
    }
}
