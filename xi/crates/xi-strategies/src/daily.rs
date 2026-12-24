//! Daily bars tied to an exchange calendar, so no bar is usable before its close.
//!
//! The engine replays data by `ts_init` and trusts it. A daily bar stamped at midnight or
//! at the open would show a strategy that day's close before the day traded, and nothing
//! in a native `Bar` reveals the mistake. Records therefore name their session explicitly
//! and [`daily_bar`] refuses one that claims to be available before that session closed.

use std::collections::{BTreeMap, BTreeSet};

use rust_decimal::Decimal;
use xi_model::{
    data::{Bar, BarType},
    identifiers::InstrumentId,
    types::{Price, Quantity},
};

/// One trading session in UNIX nanoseconds. The close is exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session {
    pub open_ns: u64,
    pub close_ns: u64,
}

/// The exchange schedule, which is published ahead of time and so is safe to know early.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calendar(Vec<Session>);

impl Calendar {
    /// # Errors
    ///
    /// Returns an error unless sessions are non-empty, ordered and do not overlap.
    pub fn new(sessions: Vec<Session>) -> anyhow::Result<Self> {
        anyhow::ensure!(sessions.iter().all(|s| s.open_ns < s.close_ns), "a session must open before it closes");
        anyhow::ensure!(sessions.windows(2).all(|w| w[0].close_ns <= w[1].open_ns), "sessions must be ordered");
        Ok(Self(sessions))
    }

    #[must_use]
    pub fn sessions(&self) -> &[Session] {
        &self.0
    }

    #[must_use]
    pub fn get(&self, session: usize) -> Option<Session> {
        self.0.get(session).copied()
    }

    /// Session whose bar a message arriving at `ts` describes: the latest one closed, or
    /// `None` while a session is trading or before the first close.
    #[must_use]
    pub fn completed_at(&self, ts: u64) -> Option<usize> {
        let closed = self.0.partition_point(|s| s.close_ns <= ts).checked_sub(1)?;
        let trading = self.get(closed + 1).is_some_and(|next| next.open_ns <= ts);
        (!trading).then_some(closed)
    }
}

/// One instrument's daily prices for a named session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyRecord {
    pub instrument_id: InstrumentId,
    /// Index into the [`Calendar`].
    pub session: usize,
    pub open: Decimal,
    pub high: Decimal,
    pub low: Decimal,
    pub close: Decimal,
    pub volume: u64,
    /// When the bar could first be known, in UNIX nanoseconds.
    pub available_ns: u64,
}

/// Bar type used for the daily bars of an instrument.
#[must_use]
pub fn daily_bar_type(instrument_id: InstrumentId) -> BarType {
    BarType::from(format!("{instrument_id}-1-DAY-LAST-EXTERNAL").as_str())
}

/// Convert a record to a native bar stamped with the time it became available.
///
/// # Errors
///
/// Returns an error if the session is unknown, the bar claims to be available before its
/// session closed or after the next one opened, or its prices are inconsistent.
pub fn daily_bar(record: &DailyRecord, calendar: &Calendar, price_precision: u8) -> anyhow::Result<Bar> {
    let (id, n) = (record.instrument_id, record.session);
    let session = calendar.get(n).ok_or_else(|| anyhow::anyhow!("{id}: no session {n} in the calendar"))?;
    anyhow::ensure!(record.available_ns >= session.close_ns,
        "{id} session {n}: available at {} before the close at {}", record.available_ns, session.close_ns);
    anyhow::ensure!(calendar.completed_at(record.available_ns) == Some(n),
        "{id} session {n}: available at {}, after a later session opened", record.available_ns);
    anyhow::ensure!(record.low > Decimal::ZERO, "{id} session {n}: prices must be positive");
    let price = |v: Decimal| Price::from_decimal_dp(v, price_precision).map_err(|e| anyhow::anyhow!("{e}"));
    Bar::new_checked(daily_bar_type(id), price(record.open)?, price(record.high)?, price(record.low)?,
        price(record.close)?, Quantity::from(record.volume), session.close_ns.into(), record.available_ns.into())
}

/// Daily closes as they arrive, by session.
#[derive(Debug, Clone)]
pub struct History {
    calendar: Calendar,
    closes: BTreeMap<(InstrumentId, usize), f64>,
    conflicted: BTreeSet<(InstrumentId, usize)>,
}

impl History {
    #[must_use]
    pub fn new(calendar: Calendar) -> Self {
        Self { calendar, closes: BTreeMap::new(), conflicted: BTreeSet::new() }
    }

    /// Record a bar under the session that had closed when it arrived.
    ///
    /// # Errors
    ///
    /// Returns an error if the bar arrived while a session was trading, or contradicts one
    /// already held for the same session. That session then counts as missing.
    pub fn record(&mut self, bar: &Bar) -> anyhow::Result<()> {
        let id = bar.instrument_id();
        let session = self.calendar.completed_at(bar.ts_init.as_u64())
            .ok_or_else(|| anyhow::anyhow!("{id}: daily bar arrived at {} with no session just closed", bar.ts_init))?;
        let close = bar.close.as_f64();
        let held = *self.closes.entry((id, session)).or_insert(close);
        if held.to_bits() != close.to_bits() {
            self.conflicted.insert((id, session));
            anyhow::bail!("{id} session {session}: conflicting closes {held} and {close}");
        }
        Ok(())
    }

    #[must_use]
    pub fn close(&self, id: InstrumentId, session: usize) -> Option<f64> {
        let key = (id, session);
        if self.conflicted.contains(&key) { None } else { self.closes.get(&key).copied() }
    }

    /// Closes up to and including the `cutoff` session, whatever else has arrived.
    #[must_use]
    pub fn closes_through(&self, id: InstrumentId, cutoff: usize) -> Vec<(usize, f64)> {
        self.closes.range((id, 0)..=(id, cutoff))
            .filter(|(key, _)| !self.conflicted.contains(key))
            .map(|((_, session), close)| (*session, *close))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calendar() -> Calendar {
        Calendar::new((0..3).map(|d| Session { open_ns: d * 100 + 30, close_ns: d * 100 + 60 }).collect()).unwrap()
    }

    fn record(session: usize, available_ns: u64) -> DailyRecord {
        DailyRecord {
            instrument_id: InstrumentId::from("QQQ.XNAS"), session, open: Decimal::from(10), high: Decimal::from(12),
            low: Decimal::from(9), close: Decimal::from(11), volume: 100, available_ns,
        }
    }

    #[test]
    fn a_bar_is_refused_unless_available_between_its_close_and_the_next_open() {
        let calendar = calendar();
        // Midnight, the open, and just before the close of session 1.
        for early in [100, 130, 159] {
            assert!(daily_bar(&record(1, early), &calendar, 2).is_err(), "accepted at {early}");
        }
        for fine in [160, 200, 229] {
            assert_eq!(daily_bar(&record(1, fine), &calendar, 2).unwrap().ts_init.as_u64(), fine);
        }
        assert!(daily_bar(&record(1, 230), &calendar, 2).is_err());
        assert!(daily_bar(&record(3, 999), &calendar, 2).is_err());
    }

    #[test]
    fn calendars_must_be_ordered() {
        let s = |open_ns, close_ns| Session { open_ns, close_ns };
        assert!(Calendar::new(vec![s(0, 10), s(5, 20)]).is_err());
        assert!(Calendar::new(vec![s(10, 10)]).is_err());
    }

    #[test]
    fn history_refuses_bars_during_a_session_and_conflicting_ones() {
        let (calendar, id) = (calendar(), InstrumentId::from("QQQ.XNAS"));
        let mut history = History::new(calendar.clone());
        let bar = daily_bar(&record(0, 60), &calendar, 2).unwrap();
        history.record(&bar).unwrap();
        history.record(&bar).unwrap();
        assert_eq!(history.close(id, 0), Some(11.0));

        let mut trading = bar;
        trading.ts_init = 130.into();
        assert!(history.record(&trading).is_err());

        let mut other = bar;
        other.close = Price::from("10.50");
        assert!(history.record(&other).is_err());
        assert_eq!(history.close(id, 0), None);
        assert!(history.closes_through(id, 2).is_empty());
    }

    #[test]
    fn closes_after_the_cutoff_are_not_returned() {
        let (calendar, id) = (calendar(), InstrumentId::from("QQQ.XNAS"));
        let mut history = History::new(calendar.clone());
        for (session, at) in [(0, 60), (1, 160), (2, 260)] {
            history.record(&daily_bar(&record(session, at), &calendar, 2).unwrap()).unwrap();
        }
        assert_eq!(history.closes_through(id, 1), vec![(0, 11.0), (1, 11.0)]);
    }
}
