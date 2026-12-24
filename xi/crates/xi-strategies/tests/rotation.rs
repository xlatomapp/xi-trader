//! The reference rotation run end to end on synthetic data (M5.1 EC-001 to EC-003).

use std::collections::BTreeMap;

use rust_decimal::{Decimal, prelude::{FromPrimitive, ToPrimitive}};
use xi_engine::{parent::ParentState, parent_algorithm::{ParentReport, replay_parent}, tca::summarise};
use xi_model::{
    data::QuoteTick,
    enums::OrderSide,
    events::OrderEventAny,
    identifiers::{ClientOrderId, InstrumentId},
    orders::{Order, OrderAny},
    types::{Price, Quantity},
};
use xi_strategies::{
    backtest::{BacktestInputs, BacktestOutcome, QuoteModel, analyse, run, simulate_quotes},
    daily::{Calendar, DailyRecord, History, Session, daily_bar},
    markov::Model,
    rotation::{RotationConfig, Skip, Target},
};

const SEC: u64 = 1_000_000_000;
const DAYS: usize = 60;

fn ids() -> [InstrumentId; 3] {
    ["QQQ.XNAS", "TQQQ.XNAS", "SQQQ.XNAS"].map(InstrumentId::from)
}

fn calendar(days: usize) -> Calendar {
    let first = 1_700_000_000 * SEC;
    Calendar::new((0..days as u64).map(|d| {
        let open_ns = first + d * 86_400 * SEC;
        Session { open_ns, close_ns: open_ns + 23_400 * SEC }
    }).collect()).unwrap()
}

/// Seeded daily data: QQQ moves in runs, so the model finds something, and the ETFs move
/// three times as much each way. Opens gap away from the previous close.
fn records(seed: u64, calendar: &Calendar) -> Vec<DailyRecord> {
    let mut state = seed;
    let mut uniform = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as f64 / (1u64 << 31) as f64
    };
    let mut closes = [400.0, 50.0, 50.0];
    let mut drift = 0.01;
    let mut records = Vec::new();
    for (session, times) in calendar.sessions().iter().enumerate() {
        if uniform() < 0.25 { drift = -drift; }
        let (gap, day) = ((uniform() - 0.5) * 0.01, drift + (uniform() - 0.5) * 0.012);
        let (up, down) = (uniform() * 0.004, uniform() * 0.004);
        for (i, leverage) in [1.0, 3.0, -3.0].into_iter().enumerate() {
            let money = |v: f64| Decimal::from_f64(v).unwrap().round_dp(2);
            let open = closes[i] * (1.0 + leverage * gap);
            let close = closes[i] * (1.0 + leverage * day);
            let (high, low) = (open.max(close) * (1.0 + 3.0 * up), open.min(close) * (1.0 - 3.0 * down));
            closes[i] = close;
            records.push(DailyRecord {
                instrument_id: ids()[i], session, open: money(open), high: money(high), low: money(low),
                close: money(close), volume: 1_000_000, available_ns: times.close_ns,
            });
        }
    }
    records
}

fn config(calendar: &Calendar) -> RotationConfig {
    let [signal, bull, bear] = ids();
    let mut config = RotationConfig::new(signal, bull, bear, calendar.clone());
    config.model = Model { volatility_window: 5, threshold: 0.3, smoothing: 1.0, min_transitions: 10 };
    config.min_edge = 0.1;
    config
}

fn inputs(records: &[DailyRecord], calendar: &Calendar) -> BacktestInputs {
    let quotes = records.iter().filter(|r| r.instrument_id != ids()[0])
        .flat_map(|r| simulate_quotes(r, calendar, QuoteModel { interval_secs: 300, ..Default::default() }).unwrap())
        .collect();
    BacktestInputs {
        config: config(calendar),
        bars: records.iter().map(|r| daily_bar(r, calendar, 2).unwrap()).collect(),
        quotes,
        starting_cash: Decimal::from(100_000),
        latency_ms: 0,
    }
}

type Fill = (u64, InstrumentId, OrderSide, u64, Decimal);

/// Fills in time order.
fn fills(outcome: &BacktestOutcome) -> Vec<Fill> {
    let mut fills: Vec<Fill> = outcome.orders.iter().flat_map(|o| o.events().into_iter().cloned().collect::<Vec<_>>())
        .filter_map(|e| match e {
            OrderEventAny::Filled(f) => Some((f.ts_event.as_u64(), f.instrument_id, f.order_side,
                f.last_qty.as_decimal().to_u64().unwrap(), f.last_px.as_decimal())),
            _ => None,
        }).collect();
    fills.sort_by_key(|f| (f.0, f.1, f.3));
    fills
}

fn final_reports(outcome: &BacktestOutcome) -> BTreeMap<ClientOrderId, ParentReport> {
    outcome.reports.iter().map(|r| (r.parent_id, r.clone())).collect()
}

fn session_of(calendar: &Calendar, ts: u64) -> Option<usize> {
    calendar.sessions().iter().position(|s| s.open_ns <= ts && ts < s.close_ns)
}

/// Everything that must hold for any run. Returns the largest position ever held in each ETF.
fn check(outcome: &BacktestOutcome, calendar: &Calendar) -> [i64; 2] {
    let [_, bull, bear] = ids();
    let reports = final_reports(outcome);
    let (envelopes, children): (Vec<&OrderAny>, Vec<&OrderAny>) = outcome.orders.iter().partition(|o| o.is_primary());
    assert_eq!(envelopes.len(), reports.len());
    assert!(outcome.orders.iter().all(|o| o.is_closed()), "an order was left open");

    // Ledger, native fills and replay agree for every parent.
    for envelope in &envelopes {
        let own: Vec<OrderAny> = children.iter().filter(|c| c.exec_spawn_id() == Some(envelope.client_order_id()))
            .map(|c| (*c).clone()).collect();
        let report = &reports[&envelope.client_order_id()];
        let filled: u64 = own.iter().map(|c| c.filled_qty().as_decimal().to_u64().unwrap()).sum();
        assert_eq!(report.filled, u128::from(filled));
        assert_eq!(&replay_parent(envelope, &own).unwrap(), report, "replay diverged from live");
    }

    // Children only exist inside a session, after the decision's own open.
    for child in &children {
        let session = session_of(calendar, child.ts_init().as_u64()).expect("child created outside a session");
        let envelope = envelopes.iter().find(|e| Some(e.client_order_id()) == child.exec_spawn_id()).unwrap();
        let sent = envelope.ts_init().as_u64();
        assert!(calendar.completed_at(sent) == Some(session - 1) || session_of(calendar, sent) == Some(session),
            "child outlived its session");
    }

    // Positions rebuilt from fills: never short, never both ETFs, equal to the engine's.
    let (mut held, mut most) = ([0i64; 2], [0i64; 2]);
    for (_, id, side, quantity, _) in fills(outcome) {
        let i = usize::from(id == bear);
        held[i] += if side == OrderSide::Buy { quantity as i64 } else { -(quantity as i64) };
        assert!(held[i] >= 0, "sold short");
        assert!(held[0] == 0 || held[1] == 0, "long both ETFs");
        most[i] = most[i].max(held[i]);
    }
    for (i, id) in [bull, bear].into_iter().enumerate() {
        let position = outcome.engine.kernel().portfolio.borrow().net_position(&id);
        assert_eq!(position, Decimal::from(held[i]), "position differs from fills");
    }
    most
}

#[test]
fn rotation_is_repeatable_and_consistent() {
    let calendar = calendar(DAYS);
    let mut seen = [0usize; 3];
    let mut switches = 0;
    for seed in 1..=4 {
        let mut inputs = inputs(&records(seed, &calendar), &calendar);
        for latency_ms in [0, 400] {
            inputs.latency_ms = latency_ms;
            let outcome = run(&inputs).unwrap();
            check(&outcome, &calendar);
            assert!(final_reports(&outcome).values().all(|r| r.state == ParentState::Completed));
            assert_eq!(outcome.decisions.len(), DAYS - 1);

            let again = run(&inputs).unwrap();
            assert_eq!(outcome.decisions, again.decisions);
            assert_eq!(fills(&outcome), fills(&again));

            for decision in &outcome.decisions {
                match decision.outcome {
                    Ok(target) => seen[target as usize] += 1,
                    Err(skip) => assert_eq!(skip, Skip::NotEnoughHistory),
                }
            }
            // Where both legs ran in one session, the sale finished before the purchase began.
            let mut by_session: BTreeMap<usize, Vec<Fill>> = BTreeMap::new();
            for fill in fills(&outcome) {
                by_session.entry(session_of(&calendar, fill.0).unwrap()).or_default().push(fill);
            }
            for fills in by_session.values() {
                let last_sale = fills.iter().filter(|f| f.2 == OrderSide::Sell).map(|f| f.0).max();
                let first_purchase = fills.iter().filter(|f| f.2 == OrderSide::Buy).map(|f| f.0).min();
                if let (Some(sale), Some(purchase)) = (last_sale, first_purchase) {
                    assert!(sale < purchase);
                    switches += 1;
                }
            }
        }
    }
    println!("targets bull/bear/cash {seen:?}, same-session switches {switches}");
    assert!(seen.iter().all(|n| *n > 0) && switches > 0, "scenario too narrow: {seen:?} {switches}");
}

/// Rules 3 and 5: rewriting or removing the future changes no past decision or fill.
#[test]
fn the_future_never_changes_the_past() {
    let calendar = calendar(DAYS);
    let original = records(2, &calendar);
    let base = run(&inputs(&original, &calendar)).unwrap();
    for cutoff in [20, 35, 50] {
        let mut rewritten = original.clone();
        for r in rewritten.iter_mut().filter(|r| r.session > cutoff) {
            let half = Decimal::new(5, 1);
            (r.open, r.high, r.low, r.close) = (r.open * half, r.high, r.low * half, r.open);
        }
        let truncated: Vec<_> = original.iter().filter(|r| r.session <= cutoff).cloned().collect();
        let end = calendar.get(cutoff).unwrap().close_ns;
        for (name, data) in [("rewritten", rewritten), ("removed", truncated)] {
            let outcome = run(&inputs(&data, &calendar)).unwrap();
            let known = |o: &BacktestOutcome| {
                // The decision for the first changed session uses unchanged data only. The
                // engine stops at the last data, so with the future removed it is never made.
                let last = if name == "removed" { cutoff - 1 } else { cutoff };
                let decisions: Vec<_> = o.decisions.iter().filter(|d| d.cutoff <= last).cloned().collect();
                let fills: Vec<_> = fills(o).into_iter().filter(|f| f.0 < end).collect();
                (decisions, fills)
            };
            assert_eq!(known(&base), known(&outcome), "{name} after {cutoff}");
            assert!(name == "removed" || base.decisions != outcome.decisions, "the change had no effect at all");
        }
    }
}

/// Rule 3 checked independently: each decision equals one made from only the records of
/// earlier sessions.
#[test]
fn decisions_use_exactly_the_closes_up_to_the_cutoff() {
    let calendar = calendar(DAYS);
    let records = records(3, &calendar);
    let inputs = inputs(&records, &calendar);
    let outcome = run(&inputs).unwrap();
    for decision in &outcome.decisions {
        assert_eq!(decision.cutoff + 1, decision.session);
        let session = calendar.get(decision.session).unwrap();
        assert_eq!(decision.decided_ns, session.open_ns - 300 * SEC);
        let mut history = History::new(calendar.clone());
        for record in records.iter().filter(|r| r.session < decision.session) {
            history.record(&daily_bar(record, &calendar, 2).unwrap()).unwrap();
        }
        assert_eq!((decision.outcome, decision.forecast), inputs.config.decide(&history, decision.cutoff));
    }
}

/// Rule 2: arrival order does not matter, and a session without every bar is skipped.
#[test]
fn a_decision_needs_every_bar_before_it_is_made() {
    let calendar = calendar(DAYS);
    let original = records(2, &calendar);
    let base = run(&inputs(&original, &calendar)).unwrap();

    let mut staggered = original.clone();
    staggered.reverse();
    for r in &mut staggered { r.available_ns += u64::from(r.instrument_id == ids()[0]) * 3600 * SEC; }
    assert_eq!(base.decisions, run(&inputs(&staggered, &calendar)).unwrap().decisions);

    let missing = 40;
    for id in ids() {
        let absent: Vec<_> = original.iter().filter(|r| (r.instrument_id, r.session) != (id, missing)).cloned().collect();
        let mut late = original.clone();
        // One minute before the open: after the decision, so too late for it.
        for r in late.iter_mut().filter(|r| (r.instrument_id, r.session) == (id, missing)) {
            r.available_ns = calendar.get(missing + 1).unwrap().open_ns - 60 * SEC;
        }
        for bars in [absent, late] {
            let mut inputs = inputs(&original, &calendar);
            inputs.bars = bars.iter().map(|r| daily_bar(r, &calendar, 2).unwrap()).collect();
            let outcome = run(&inputs).unwrap();
            check(&outcome, &calendar);
            assert_eq!(outcome.decisions[missing].outcome, Err(Skip::MissingBar(id)));
            let session = calendar.get(missing + 1).unwrap();
            assert!(outcome.orders.iter().all(|o| !(session.open_ns - 3600 * SEC..session.close_ns).contains(&o.ts_init().as_u64())),
                "traded in a skipped session");
        }
    }
}

/// Rule 4: quotes from after the close or before the open are never traded on.
#[test]
fn quotes_from_outside_the_session_are_never_traded() {
    let calendar = calendar(DAYS);
    let records = records(2, &calendar);
    let mut inputs = inputs(&records, &calendar);
    // The first quote of every session arrives two minutes late, so an old quote is the
    // latest one when the session opens.
    for q in &mut inputs.quotes {
        if calendar.sessions().iter().any(|s| s.open_ns == q.ts_event.as_u64()) {
            q.ts_event = (q.ts_event.as_u64() + 120 * SEC).into();
            q.ts_init = q.ts_event;
        }
    }
    let base = run(&inputs).unwrap();
    let bait = |id, at: u64| QuoteTick::new(id, Price::from("1.00"), Price::from("1.01"), Quantity::from("10000"),
        Quantity::from("10000"), at.into(), at.into());
    for s in calendar.sessions() {
        for id in [ids()[1], ids()[2]] {
            inputs.quotes.extend([bait(id, s.close_ns + 60 * SEC), bait(id, s.open_ns - 400 * SEC), bait(id, s.open_ns - 30 * SEC)]);
        }
    }
    for latency_ms in [0, 400] {
        inputs.latency_ms = latency_ms;
        let outcome = run(&inputs).unwrap();
        check(&outcome, &calendar);
        assert!(fills(&outcome).len() > 100);
        assert!(fills(&outcome).iter().all(|f| f.4 > Decimal::from(2)), "filled at a quote from outside the session");
        assert_eq!(outcome.decisions, base.decisions);
        if latency_ms == 0 {
            assert_eq!(fills(&outcome), fills(&base));
        }
    }
}

/// A sale that cannot finish blocks the purchase, and nothing stays open overnight.
#[test]
fn an_unfinished_sale_blocks_the_purchase() {
    let calendar = calendar(DAYS);
    let records = records(2, &calendar);
    let normal = run(&inputs(&records, &calendar)).unwrap();
    let mut switches = fills(&normal).into_iter().filter(|f| f.2 == OrderSide::Sell).map(|f| (session_of(&calendar, f.0).unwrap(), f.1));
    let (halted, id) = switches.find(|(session, _)| normal.decisions[session - 1].outcome != Ok(Target::Cash)).unwrap();

    // The ETF to be sold has no quotes that day.
    let mut halt = inputs(&records, &calendar);
    let session = calendar.get(halted).unwrap();
    halt.quotes.retain(|q| q.instrument_id != id || !(session.open_ns..session.close_ns).contains(&q.ts_event.as_u64()));
    let outcome = run(&halt).unwrap();
    check(&outcome, &calendar);
    assert!(fills(&outcome).iter().all(|f| session_of(&calendar, f.0) != Some(halted)), "traded despite the halt");
    let stopped = final_reports(&outcome).into_values().find(|r| r.state == ParentState::Cancelled).unwrap();
    assert_eq!((stopped.filled, stopped.children), (0, 0));

    // A schedule longer than the session: every parent is cancelled part way.
    let mut slow = inputs(&records, &calendar);
    slow.config.execution = [("xi_policy", "twap"), ("xi_horizon_secs", "46800"), ("xi_slices", "20"), ("xi_urgency", "aggressive")]
        .map(|(k, v)| (k.to_owned(), v.to_owned())).to_vec();
    let outcome = run(&slow).unwrap();
    let most = check(&outcome, &calendar);
    let partial = final_reports(&outcome).values()
        .filter(|r| r.state == ParentState::Cancelled && r.filled > 0 && r.filled < u128::from(r.target)).count();
    assert!(partial > 3, "no partial sales reached");
    // The bull ETF is never fully sold, so the bear ETF is never bought although chosen.
    assert!(most[0] > 0 && most[1] == 0);
    assert!(outcome.decisions.iter().any(|d| d.outcome == Ok(Target::Bear)));
    assert!(outcome.decisions.iter().all(|d| d.outcome != Err(Skip::ParentOpen)));
}

/// Costs of a whole backtest are measured from the previous close and explain all the cash
/// spent on trading, including on parents that ended short.
#[test]
fn execution_costs_reconcile_with_the_backtest() {
    let calendar = calendar(DAYS);
    let records = records(2, &calendar);
    let mut inputs = inputs(&records, &calendar);
    inputs.latency_ms = 400;
    let mut slow = inputs.clone();
    slow.config.execution = [("xi_policy", "twap"), ("xi_horizon_secs", "46800"), ("xi_slices", "20"), ("xi_urgency", "aggressive")]
        .map(|(k, v)| (k.to_owned(), v.to_owned())).to_vec();
    for inputs in [inputs, slow] {
        let outcome = run(&inputs).unwrap();
        let costs = analyse(&inputs, &outcome).unwrap();
        assert_eq!(costs.len(), final_reports(&outcome).len());
        let mut waited = 0;
        for report in &costs {
            let session = session_of(&calendar, report.start_ns).unwrap();
            let previous = records.iter().find(|r| (r.instrument_id, r.session) == (report.instrument_id, session - 1)).unwrap();
            assert_eq!(report.decision_price, previous.close);
            assert_eq!(report.children.iter().map(|c| c.filled).sum::<Decimal>(), report.filled);
            waited += usize::from(report.submitted_ns > calendar.get(session).unwrap().open_ns);

            let own: Vec<_> = fills_of(&outcome, report.parent_id);
            let sign = if report.side == OrderSide::Buy { Decimal::ONE } else { -Decimal::ONE };
            let traded: Decimal = own.iter().map(|(quantity, price)| sign * quantity * (price - previous.close)).sum();
            assert_eq!(report.costs.total() - report.costs.opportunity, traded);
            assert_eq!(report.costs.opportunity.is_zero(), report.filled == report.target);
        }
        let policies = summarise(&costs, |r| (r.policy.clone(), r.instrument_id)).unwrap();
        assert!(!policies.is_empty());
        println!("{} parents, {waited} waited for a sale, {:?} bps", costs.len(),
            policies.values().map(|s| s.shortfall_bps().unwrap().round_dp(1)).collect::<Vec<_>>());
        assert!(waited > 0 || costs.iter().any(|r| r.filled < r.target));
    }
}

/// Quantity and price of each fill of one parent.
fn fills_of(outcome: &BacktestOutcome, parent: ClientOrderId) -> Vec<(Decimal, Decimal)> {
    outcome.orders.iter().filter(|o| !o.is_primary() && o.exec_spawn_id() == Some(parent))
        .flat_map(|o| o.events()).filter_map(|e| match e {
            OrderEventAny::Filled(f) => Some((f.last_qty.as_decimal(), f.last_px.as_decimal())),
            _ => None,
        }).collect()
}

#[test]
fn invalid_configurations_are_refused() {
    let calendar = calendar(3);
    let broken: [fn(&mut RotationConfig); 5] = [
        |c| c.bear = c.bull,
        |c| c.allocation = Decimal::from(2),
        |c| c.decide_before_open_secs = 0,
        |c| c.decide_before_open_secs = 86_400,
        |c| c.model.volatility_window = 1,
    ];
    for change in broken {
        let mut config = config(&calendar);
        change(&mut config);
        assert!(xi_strategies::rotation::Rotator::new(config).is_err());
    }
}
