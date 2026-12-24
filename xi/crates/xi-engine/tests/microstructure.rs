//! Market microstructure features (M8 EC-001): known values, an independent
//! recalculation from raw data, and freedom from look-ahead.

use std::num::NonZeroUsize;

use rust_decimal::Decimal;
use xi_engine::microstructure::{
    Bucket, Config, Depth, Microstructure, MidRange, Snapshot, TradeFlow, TradeImpact, forward_moves, sample,
};
use xi_model::{
    data::{BookOrder, Data, HasTsInit, OrderBookDelta, QuoteTick, TradeTick},
    enums::{AggressorSide, BookAction, BookType, OrderSide},
    identifiers::{InstrumentId, TradeId},
    orderbook::OrderBook,
    types::{Price, Quantity},
};

const CONFIG: Config = Config { window_ns: 100, bucket_ns: 40, buckets: 6, impact_ns: 25 };

fn id() -> InstrumentId {
    InstrumentId::from("TQQQ.NASDAQ")
}

fn cents(value: i64) -> Price {
    Price::from_decimal_dp(Decimal::new(value, 2), 2).unwrap()
}

fn d(value: &str) -> Decimal {
    value.parse().unwrap()
}

fn quote(at: u64, bid: i64, ask: i64, bid_size: u64, ask_size: u64) -> Data {
    Data::Quote(QuoteTick::new(id(), cents(bid), cents(ask), bid_size.into(), ask_size.into(), at.into(), at.into()))
}

fn trade(at: u64, price: i64, size: u64, side: AggressorSide) -> Data {
    Data::Trade(TradeTick::new(id(), cents(price), size.into(), side, TradeId::new(format!("T{at}")), at.into(), at.into()))
}

fn followed(config: Config, data: &[Data]) -> Microstructure {
    let mut features = Microstructure::new(id(), config).unwrap();
    for item in data {
        assert!(features.on_data(item));
    }
    features
}

/// The worked example in docs/MICROSTRUCTURE.md.
fn example() -> Vec<Data> {
    vec![
        quote(1_000, 1_000, 1_002, 300, 100),
        trade(1_010, 1_002, 50, AggressorSide::Buy),
        quote(1_020, 1_001, 1_005, 200, 200),
        trade(1_030, 1_001, 20, AggressorSide::NoAggressor),
        quote(1_050, 1_001, 1_003, 100, 300),
    ]
}

#[test]
fn features_match_hand_calculation() {
    let mut features = followed(CONFIG, &example());
    let s = features.snapshot(1_060).unwrap();
    let touch = s.touch.unwrap();
    assert_eq!((touch.spread(), touch.mid(), touch.imbalance()), (d("0.02"), d("10.02"), d("-0.5")));
    // (10.01 x 300 + 10.03 x 100) / 400: pulled towards the thinner bid.
    assert_eq!(touch.microprice(), d("10.015"));
    // 0.02 for 20 ns, 0.04 for 30 ns, 0.02 for 10 ns.
    assert_eq!(s.average_spread, Some(d("1.8") / d("60")));
    // The second trade names no aggressor; 10.01 is below the mid of 10.03.
    assert_eq!(s.traded, TradeFlow { buy: d("50"), sell: d("20"), unsigned: d("0"), value: d("701.20"), trades: 2 });
    assert_eq!(s.traded.imbalance(), Some(d("30") / d("70")));
    // Bid up: +200, ask up: +100. Then bid size 200 to 100: -100, ask down: -300.
    assert_eq!(s.quote_flow, d("-100"));
    // The buy at 10.02 paid 0.01 over its mid of 10.01. At 1035 the mid was 10.03.
    // The sell paid 0.02; at 1055 the mid had moved 0.01 its way.
    let impact = s.impact.unwrap();
    assert_eq!(impact, TradeImpact {
        volume: d("70"), paid: d("0.9") / d("70"), moved: d("1.2") / d("70"),
    });
    assert_eq!(impact.kept(), impact.paid - impact.moved);
    assert!(!s.warm && s.quote_age_ns() == Some(10));

    // One bucket has ended: 1000 to 1040.
    assert_eq!(features.buckets().cloned().collect::<Vec<_>>(), [Bucket {
        start_ns: 1_000, end_ns: 1_040,
        mid: Some(MidRange { open: d("10.01"), high: d("10.03"), low: d("10.01"), close: d("10.03") }),
        spread: Some(d("0.03")),
        traded: s.traded,
        quote_flow: d("300"),
    }]);
    // Net buying of 30 went with a move of 0.02.
    assert_eq!(s.impact_slope, Some(d("0.6") / d("900")));
}

#[test]
fn nothing_is_known_early() {
    // Impact of the buy at 1010 is due at 1035, and may still change at 1035 itself.
    let data = &example()[..3];
    let at = |now| followed(CONFIG, data).snapshot(now).unwrap();
    assert_eq!((at(1_034).impact, at(1_035).impact), (None, None));
    assert_eq!(at(1_036).impact.unwrap().moved, d("0.02"));
    // A bucket is hidden until its end.
    let mut features = followed(CONFIG, data);
    features.snapshot(1_039).unwrap();
    assert_eq!(features.buckets().count(), 0);
    features.snapshot(1_040).unwrap();
    assert_eq!(features.buckets().count(), 1);
    // The past cannot be asked about, since the answer would include what came after.
    assert!(features.snapshot(1_039).is_err());
}

/// Data that took 60 ns to arrive counts from its arrival, however old it is.
#[test]
fn time_is_when_data_arrived_not_when_it_happened() {
    let mut data = example();
    for item in &mut data {
        match item {
            Data::Quote(q) => q.ts_event = (q.ts_init.as_u64() - 60).into(),
            Data::Trade(t) => t.ts_event = (t.ts_init.as_u64() - 60).into(),
            _ => unreachable!(),
        }
    }
    let delayed = followed(CONFIG, &data).snapshot(1_060).unwrap();
    let mut prompt = followed(CONFIG, &example()).snapshot(1_060).unwrap();
    assert_eq!((prompt.quote_age_ns(), delayed.quote_age_ns()), (Some(10), Some(70)));
    prompt.touch.as_mut().unwrap().event_ns -= 60;
    assert_eq!(delayed, prompt);
}

#[test]
fn late_foreign_and_unusable_input_is_not_used() {
    let mut features = followed(CONFIG, &example());
    let Data::Quote(mut stale) = quote(1_049, 900, 901, 1, 1) else { unreachable!() };
    stale.ts_init = 1_060.into();
    assert!(!features.on_quote(&stale));
    let Data::Quote(mut foreign) = quote(1_060, 900, 901, 1, 1) else { unreachable!() };
    foreign.instrument_id = InstrumentId::from("SQQQ.NASDAQ");
    assert!(!features.on_quote(&foreign));
    let Data::Trade(mut late) = trade(1_029, 900, 5, AggressorSide::Sell) else { unreachable!() };
    late.ts_init = 1_060.into();
    assert!(!features.on_trade(&late));
    let expected = followed(CONFIG, &example()).snapshot(1_060).unwrap();
    assert_eq!(features.snapshot(1_060).unwrap(), expected);

    // A one-sided or crossed quote removes the price rather than keeping the old one.
    for bad in [quote(1_070, 1_001, 1_003, 0, 300), quote(1_070, 1_004, 1_003, 10, 10)] {
        let mut features = features.clone();
        assert!(features.on_data(&bad));
        let s = features.snapshot(1_070).unwrap();
        assert_eq!((s.touch, s.quote_flow), (None, expected.quote_flow));
    }

    // A new session forgets the old one, but not that its input has been seen.
    features.reset();
    let s = features.snapshot(1_080).unwrap();
    assert_eq!((s.touch, s.traded, s.quote_flow, s.warm), (None, TradeFlow::default(), Decimal::ZERO, false));
    assert!(!features.on_data(&quote(1_049, 900, 901, 1, 1)));
    for zero in [Config { window_ns: 0, ..CONFIG }, Config { bucket_ns: 0, ..CONFIG },
        Config { buckets: 0, ..CONFIG }, Config { impact_ns: 0, ..CONFIG }] {
        assert!(Microstructure::new(id(), zero).is_err());
    }
}

/// Everything from the raw data by brute force, sharing no code with the module.
fn recalculate(c: Config, data: &[Data], now: u64) -> (Snapshot, Vec<Bucket>) {
    type Q = (u64, Decimal, Decimal, Decimal, Decimal);
    let seen: Vec<&Data> = data.iter().filter(|x| x.ts_init().as_u64() <= now).collect();
    let raw = |q: &QuoteTick| -> Q { (q.ts_init.as_u64(), q.bid_price.as_decimal(), q.ask_price.as_decimal(),
        q.bid_size.as_decimal(), q.ask_size.as_decimal()) };
    let quotes: Vec<Q> = seen.iter().filter_map(|x| if let Data::Quote(q) = x { Some(raw(q)) } else { None }).collect();
    let two = Decimal::TWO;
    let mid = |q: &Q| (q.1 + q.2) / two;
    // Order flow of each quote after the first.
    let flows: Vec<(u64, Decimal)> = quotes.windows(2).map(|w| {
        let (a, b) = (w[0], w[1]);
        let bid = if b.1 > a.1 { b.3 } else if b.1 < a.1 { -a.3 } else { b.3 - a.3 };
        let ask = if b.2 < a.2 { b.4 } else if b.2 > a.2 { -a.4 } else { b.4 - a.4 };
        (b.0, bid - ask)
    }).collect();
    // (time, sign, size, price, mid before it)
    let mut trades = Vec::new();
    let mut last: Option<Q> = None;
    for x in &seen {
        match x {
            Data::Quote(q) => last = Some(raw(q)),
            Data::Trade(t) => {
                let (price, m) = (t.price.as_decimal(), last.as_ref().map(mid));
                let sign = match t.aggressor_side {
                    AggressorSide::Buy => 1,
                    AggressorSide::Sell => -1,
                    AggressorSide::NoAggressor => m.map_or(0, |m| (price > m) as i64 - (price < m) as i64),
                };
                trades.push((t.ts_init.as_u64(), Decimal::from(sign), t.size.as_decimal(), price, m));
            }
            _ => unreachable!(),
        }
    }
    // Spread weighted over [from, to), one nanosecond at a time.
    let spread = |from: u64, to: u64| {
        let each: Vec<Decimal> = (from..to)
            .filter_map(|t| quotes.iter().rev().find(|q| q.0 <= t).map(|q| q.2 - q.1)).collect();
        (!each.is_empty()).then(|| each.iter().copied().sum::<Decimal>() / Decimal::from(each.len()))
    };
    let traded = |inside: &dyn Fn(u64) -> bool| {
        let mut f = TradeFlow::default();
        for (at, sign, size, price, _) in &trades {
            if inside(*at) {
                if *sign == Decimal::ONE { f.buy += size } else if sign.is_zero() { f.unsigned += size } else { f.sell += size }
                f.value += size * price;
                f.trades += 1;
            }
        }
        f
    };
    let start = now.saturating_sub(c.window_ns);
    let mut impact = [Decimal::ZERO; 3];
    for (at, sign, size, price, m) in &trades {
        let due = at + c.impact_ns;
        if let (Some(m), false, true) = (m, sign.is_zero(), due < now && due > start) {
            let later = mid(quotes.iter().rev().find(|q| q.0 <= due).unwrap());
            impact[0] += size;
            impact[1] += size * sign * (price - m);
            impact[2] += size * sign * (later - m);
        }
    }
    let mut buckets = Vec::new();
    let mut slope = [Decimal::ZERO; 2];
    for k in 0..now / c.bucket_ns {
        let (from, to) = (k * c.bucket_ns, (k + 1) * c.bucket_ns);
        if from + c.bucket_ns * c.buckets < now || !seen.iter().any(|x| (from..to).contains(&x.ts_init().as_u64())) {
            continue;
        }
        let before = quotes.iter().rev().find(|q| q.0 < from);
        let mids: Vec<Decimal> = before.into_iter().chain(quotes.iter().filter(|q| (from..to).contains(&q.0))).map(mid).collect();
        let range = (!mids.is_empty()).then(|| MidRange {
            open: mids[0], close: mids[mids.len() - 1],
            high: *mids.iter().max().unwrap(), low: *mids.iter().min().unwrap(),
        });
        let traded = traded(&|at| (from..to).contains(&at));
        if let Some(r) = range {
            slope[0] += (traded.buy - traded.sell) * (r.close - r.open);
            slope[1] += (traded.buy - traded.sell) * (traded.buy - traded.sell);
        }
        buckets.push(Bucket {
            start_ns: from, end_ns: to, mid: range, spread: spread(from, to), traded,
            quote_flow: flows.iter().filter(|f| (from..to).contains(&f.0)).map(|f| f.1).sum(),
        });
    }
    let touch = quotes.last().map(|q| xi_engine::microstructure::Touch {
        bid: q.1, ask: q.2, bid_size: q.3, ask_size: q.4, event_ns: q.0,
    });
    (Snapshot {
        at_ns: now,
        warm: seen.first().is_some_and(|x| x.ts_init().as_u64() + c.window_ns <= now),
        touch,
        average_spread: spread(start, now),
        traded: traded(&|at| at > start),
        quote_flow: flows.iter().filter(|f| f.0 > start).map(|f| f.1).sum(),
        impact: (!impact[0].is_zero()).then(|| TradeImpact {
            volume: impact[0], paid: impact[1] / impact[0], moved: impact[2] / impact[0],
        }),
        impact_slope: (!slope[1].is_zero()).then(|| slope[0] / slope[1]),
    }, buckets)
}

/// Random market whose gaps range from simultaneous input to longer than the window.
fn random_market(seed: u64, length: usize) -> Vec<Data> {
    let mut state = seed.wrapping_add(1);
    let mut next = |bound: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) % bound
    };
    let (mut at, mut bid) = (1_000, 1_000i64);
    (0..length).map(|_| {
        at += match next(20) { 0 => 60 + next(300), 1..=5 => 0, _ => next(25) };
        if next(2) == 0 {
            bid += next(5) as i64 - 2;
            quote(at, bid, bid + next(4) as i64, 1 + next(500), 1 + next(500))
        } else {
            let side = [AggressorSide::Buy, AggressorSide::Sell, AggressorSide::NoAggressor][next(3) as usize];
            trade(at, bid + next(4) as i64, 1 + next(300), side)
        }
    }).collect()
}

/// Results of `==` on `Decimal` ignore scale, so this compares values exactly.
#[test]
fn features_equal_an_independent_recalculation_whatever_is_asked_when() {
    let (mut impacts, mut slopes, mut buckets_seen) = (0, 0, 0);
    for seed in 0..40 {
        let data = random_market(seed, 120);
        let end = data.last().unwrap().ts_init().as_u64();
        let mut features = Microstructure::new(id(), CONFIG).unwrap();
        let mut fed = 0;
        let mut now = 990;
        while now < end + 400 {
            now += 1 + (now * 7 + seed) % 23;
            while fed < data.len() && data[fed].ts_init().as_u64() <= now {
                assert!(features.on_data(&data[fed]));
                fed += 1;
            }
            let (expected, buckets) = recalculate(CONFIG, &data, now);
            // Asked at every step here, and only once below: asking must not matter.
            assert_eq!(features.snapshot(now).unwrap(), expected, "seed {seed} at {now}");
            assert_eq!(features.buckets().cloned().collect::<Vec<_>>(), buckets, "seed {seed} at {now}");
            if now % 5 == 0 {
                assert_eq!(followed(CONFIG, &data[..fed]).snapshot(now).unwrap(), expected, "seed {seed} at {now}");
            }
            impacts += usize::from(expected.impact.is_some());
            slopes += usize::from(expected.impact_slope.is_some());
            buckets_seen += buckets.len();
        }
    }
    assert!(impacts > 100 && slopes > 100 && buckets_seen > 100);
}

#[test]
fn samples_use_only_earlier_data_and_are_repeatable() {
    let data = random_market(3, 200);
    let samples = sample(id(), CONFIG, &data, 50).unwrap();
    assert!(samples.len() > 20);
    assert!(samples.windows(2).all(|w| w[1].at_ns - w[0].at_ns == 50));
    for s in &samples {
        assert_eq!(*s, recalculate(CONFIG, &data, s.at_ns).0);
    }
    assert_eq!(samples, sample(id(), CONFIG, &data, 50).unwrap());
    // Cutting the future off changes no earlier sample.
    let cut = sample(id(), CONFIG, &data[..90], 50).unwrap();
    assert!(cut.len() > 5 && cut[..] == samples[..cut.len()]);

    let moves = forward_moves(&samples, 2);
    let mids: Vec<_> = samples.iter().map(|s| s.touch.map(|t| t.mid())).collect();
    assert_eq!(moves.len(), samples.len());
    assert_eq!(&moves[moves.len() - 2..], [None, None]);
    assert!((0..moves.len() - 2).all(|i| moves[i] == mids[i + 2].zip(mids[i]).map(|(later, now)| later - now)));

    let unordered = [quote(1_010, 1_000, 1_001, 1, 1), quote(1_000, 1_000, 1_001, 1, 1)];
    assert!(sample(id(), CONFIG, &unordered, 50).is_err());
    assert!(sample(id(), CONFIG, &data, 0).is_err());
}

#[test]
fn depth_matches_hand_calculation() {
    let mut book = OrderBook::new(id(), BookType::L2_MBP);
    let levels = [(OrderSide::Buy, 1_000, 100), (OrderSide::Buy, 999, 300), (OrderSide::Buy, 990, 900),
        (OrderSide::Sell, 1_002, 50), (OrderSide::Sell, 1_004, 150), (OrderSide::Sell, 1_020, 900)];
    for (i, (side, price, size)) in levels.into_iter().enumerate() {
        let order = BookOrder::new(side, cents(price), Quantity::from(size), i as u64);
        book.apply_delta(&OrderBookDelta::new(id(), BookAction::Add, order, 0, i as u64, 77.into(), 78.into())).unwrap();
    }
    let depth = Depth::from_book(&book, NonZeroUsize::new(2).unwrap());
    assert_eq!(depth.event_ns, 77);
    assert_eq!(depth.bids, [(d("10.00"), d("100")), (d("9.99"), d("300"))]);
    assert_eq!(depth.sizes(), (d("400"), d("200")));
    assert_eq!(depth.imbalance(), Some(d("200") / d("600")));
    // Buying 100: 50 at 10.02 and 50 at 10.04 is 10.03, against a mid of 10.01.
    assert_eq!(depth.cost(OrderSide::Buy, d("100")), Some(d("0.02")));
    // Selling 400: 100 at 10.00 and 300 at 9.99 is 9.9925.
    assert_eq!(depth.cost(OrderSide::Sell, d("400")), Some(d("0.0175")));
    assert_eq!(depth.cost(OrderSide::Buy, d("201")), None, "beyond the levels read");
    assert_eq!(depth.cost(OrderSide::Buy, d("0")), None);
    let empty = Depth { asks: vec![], ..depth };
    assert_eq!((empty.imbalance(), empty.cost(OrderSide::Sell, d("1"))), (None, None));
}
