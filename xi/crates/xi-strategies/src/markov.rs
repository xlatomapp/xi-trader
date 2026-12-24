//! Three-state Markov model of daily returns.
//!
//! A day is `Up` or `Down` when its log return exceeds a multiple of the volatility of the
//! days before it, otherwise `Flat`. Transition probabilities are smoothed counts over the
//! closes supplied. [`Model::forecast`] is a pure function of those closes and everything
//! is re-estimated on each call, so it can only use what the caller passes: pass closes up
//! to the decision's cutoff and nothing later.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Down,
    Flat,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Model {
    /// Returns used to estimate volatility, all from before the day being labelled.
    pub volatility_window: usize,
    /// Multiple of volatility a return must exceed to count as up or down.
    pub threshold: f64,
    /// Pseudo-count added to every transition.
    pub smoothing: f64,
    /// Transitions required before forecasting at all.
    pub min_transitions: usize,
}

impl Default for Model {
    fn default() -> Self {
        Self { volatility_window: 20, threshold: 0.5, smoothing: 1.0, min_transitions: 60 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Forecast {
    /// State of the last session supplied.
    pub state: State,
    /// Probability of the next session being down, flat and up.
    pub next: [f64; 3],
}

impl Forecast {
    /// Probability of up minus probability of down.
    #[must_use]
    pub fn edge(&self) -> f64 {
        self.next[State::Up as usize] - self.next[State::Down as usize]
    }
}

impl Model {
    /// # Errors
    ///
    /// Returns an error if a parameter makes the model meaningless.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(self.volatility_window >= 2, "volatility_window must be at least 2");
        anyhow::ensure!(self.threshold.is_finite() && self.threshold >= 0.0, "threshold must be non-negative");
        anyhow::ensure!(self.smoothing.is_finite() && self.smoothing > 0.0, "smoothing must be positive");
        Ok(())
    }

    /// Label sessions from `(session, close)` pairs in session order. A return spans two
    /// consecutive sessions; a gap leaves days unlabelled until the window refills.
    #[must_use]
    pub fn states(&self, closes: &[(usize, f64)]) -> Vec<(usize, State)> {
        let mut window: Vec<f64> = Vec::new();
        let mut states = Vec::new();
        for pair in closes.windows(2) {
            let ((before, from), (session, to)) = (pair[0], pair[1]);
            let value = (to / from).ln();
            if session != before + 1 || !value.is_finite() {
                window.clear();
                continue;
            }
            if window.len() >= self.volatility_window {
                let recent = &window[window.len() - self.volatility_window..];
                let n = recent.len() as f64;
                let mean = recent.iter().sum::<f64>() / n;
                let deviation = (recent.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
                let bound = self.threshold * deviation;
                states.push((session, if value > bound {
                    State::Up
                } else if value < -bound {
                    State::Down
                } else {
                    State::Flat
                }));
            }
            window.push(value);
        }
        states
    }

    /// Forecast the session after `cutoff`, or `None` if `cutoff` itself has no state or
    /// there is too little history.
    #[must_use]
    pub fn forecast(&self, closes: &[(usize, f64)], cutoff: usize) -> Option<Forecast> {
        let states = self.states(closes);
        let (_, state) = *states.last().filter(|(session, _)| *session == cutoff)?;
        let mut counts = [[0usize; 3]; 3];
        let mut transitions = 0;
        for pair in states.windows(2).filter(|p| p[1].0 == p[0].0 + 1) {
            counts[pair[0].1 as usize][pair[1].1 as usize] += 1;
            transitions += 1;
        }
        if transitions < self.min_transitions {
            return None;
        }
        let row = counts[state as usize];
        let total = row.iter().sum::<usize>() as f64 + 3.0 * self.smoothing;
        Some(Forecast { state, next: row.map(|n| (n as f64 + self.smoothing) / total) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: Model = Model { volatility_window: 2, threshold: 0.0, smoothing: 1.0, min_transitions: 1 };

    fn closes(returns: &[f64]) -> Vec<(usize, f64)> {
        let mut price = 100.0;
        std::iter::once(100.0).chain(returns.iter().map(|r| { price *= r.exp(); price })).enumerate().collect()
    }

    #[test]
    fn known_transition_probabilities() {
        // The first two returns only seed volatility. States: Up Up Down Up Up.
        let closes = closes(&[0.01, -0.01, 0.02, 0.01, -0.03, 0.02, 0.01]);
        let states: Vec<State> = MODEL.states(&closes).into_iter().map(|(_, s)| s).collect();
        assert_eq!(states, [State::Up, State::Up, State::Down, State::Up, State::Up]);
        // From Up: Up twice, Down once, smoothed by one each over 3 + 3.
        let forecast = MODEL.forecast(&closes, 7).unwrap();
        assert_eq!(forecast.state, State::Up);
        assert_eq!(forecast.next, [2.0 / 6.0, 1.0 / 6.0, 3.0 / 6.0]);
        assert!((forecast.edge() - 1.0 / 6.0).abs() < 1e-12);
    }

    #[test]
    fn small_moves_are_flat_and_the_days_own_return_does_not_set_its_threshold() {
        let model = Model { threshold: 1.0, ..MODEL };
        // Deviation of (+1%, -1%) is 1.41%: 1.4% is flat, 1.5% is up.
        assert_eq!(model.states(&closes(&[0.01, -0.01, 0.014]))[0].1, State::Flat);
        assert_eq!(model.states(&closes(&[0.01, -0.01, 0.015]))[0].1, State::Up);
        assert_eq!(model.states(&closes(&[0.01, -0.01, -0.015]))[0].1, State::Down);
    }

    #[test]
    fn no_forecast_without_the_cutoff_session_or_enough_history() {
        let closes = closes(&[0.01, -0.01, 0.02, 0.01, -0.03, 0.02, 0.01]);
        assert!(MODEL.forecast(&closes, 8).is_none());
        assert!(Model { min_transitions: 5, ..MODEL }.forecast(&closes, 7).is_none());
        assert!(MODEL.forecast(&[], 0).is_none());
        // A gap leaves the days after it unlabelled until volatility can be estimated.
        let gapped: Vec<_> = closes.into_iter().filter(|(session, _)| *session != 6).collect();
        assert!(MODEL.forecast(&gapped, 7).is_none());
    }

    #[test]
    fn labels_never_depend_on_later_closes() {
        let closes = closes(&[0.01, -0.02, 0.015, 0.03, -0.01, 0.02, -0.04, 0.01, 0.02, -0.01]);
        let all = MODEL.states(&closes);
        for end in 0..=closes.len() {
            let known = MODEL.states(&closes[..end]);
            assert_eq!(known, all[..known.len()]);
        }
    }
}
