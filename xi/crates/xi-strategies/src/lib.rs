//! Internal reference strategies that exercise the platform end to end (M5.1).
//!
//! They exist to test parents, policies and look-ahead controls. Their results are not
//! evidence of profitability.

pub mod backtest;
pub mod daily;
pub mod markov;
pub mod pressure;
pub mod rotation;
