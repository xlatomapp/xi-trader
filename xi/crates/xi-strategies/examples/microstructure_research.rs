//! Does order flow say anything about the next move? A research example on the shared
//! market signals (M8).
//!
//! ```text
//! cargo run --manifest-path xi/Cargo.toml -p xi-strategies --example microstructure_research
//! ```
//!
//! The market is synthetic and its order flow leads its price by construction, so the
//! result shows the method and nothing about real markets.

use rust_decimal::Decimal;
use xi_engine::microstructure::{Config, forward_moves, sample};
use xi_model::{
    data::{Data, QuoteTick},
    identifiers::InstrumentId,
    types::{Price, Quantity},
};

const SEC: u64 = 1_000_000_000;

fn market(id: InstrumentId) -> Vec<Data> {
    let mut state = 5u64;
    let mut next = |bound: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) % bound
    };
    let (mut bid, mut heavy) = (5_000i64, 0);
    let cents = |v| Price::from_decimal_dp(Decimal::new(v, 2), 2).expect("two decimals");
    (1..20_000u64).map(|i| {
        // Size arrives on one side first; a second later the price tends to follow it.
        if i % 10 == 0 {
            if next(3) > 0 { bid += [1, -1][heavy]; }
            heavy = next(2) as usize;
        }
        let mut sizes = [100 + next(200), 100 + next(200)];
        sizes[heavy] += 300;
        let at = (i * SEC / 10).into();
        Data::Quote(QuoteTick::new(id, cents(bid), cents(bid + 1), Quantity::from(sizes[0]), Quantity::from(sizes[1]), at, at))
    }).collect()
}

fn main() -> anyhow::Result<()> {
    let id = InstrumentId::from("DEMO.XNAS");
    let config = Config { window_ns: SEC, ..Config::default() };
    let samples = sample(id, config, &market(id), SEC / 2)?;
    // Looks one second ahead: used only to judge the feature, never to compute it.
    let moves = forward_moves(&samples, 2);
    let mut rows: Vec<_> = samples.iter().zip(moves).filter(|(s, _)| s.warm)
        .filter_map(|(s, moved)| Some((s.quote_flow, moved?))).collect();
    rows.sort();

    println!("{} samples, grouped by order flow over the last second", rows.len());
    println!("{:>14} {:>22}", "average flow", "average next move (c)");
    for group in rows.chunks(rows.len().div_ceil(5)) {
        let n = Decimal::from(group.len());
        let (flow, moved) = group.iter().fold((Decimal::ZERO, Decimal::ZERO), |(f, m), r| (f + r.0, m + r.1));
        println!("{:>14.0} {:>22.3}", flow / n, moved / n * Decimal::ONE_HUNDRED);
    }
    Ok(())
}
