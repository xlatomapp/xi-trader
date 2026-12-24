//! Institutional parent quantity accounting, independent of the native child OMS.
//! Quantities are positive instrument-defined atoms, never floating point.
//! Native execution adapters must normalize reports before applying them.
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentState { Active, Draining, Completed, Cancelled }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildState { PendingSubmit, Working, PendingCancel, Terminal }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error { InvalidQuantity, DuplicateChild, UnknownChild, UnknownFill, Conflict, NoCapacity, Closed, Overflow }
/// Why the execution algorithm created a child. Exactly one per child, fixed at
/// reservation. Position effect (open/close) belongs to the parent; liquidity side
/// is a fill fact. New intents (for example `Probe` for dark venues) may be added.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChildIntent {
    /// Rest passively and wait to be filled.
    Make,
    /// Cross the spread now.
    Take,
    /// Replace a resting child of the same parent that drifted from the price.
    Reprice { replaces: String },
    /// Complete the end of the schedule or a residual quantity.
    FinishUp,
}
impl ChildIntent {
    /// Stable lowercase code for tags, logs and reports.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Make => "make",
            Self::Take => "take",
            Self::Reprice { .. } => "reprice",
            Self::FinishUp => "finishup",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Child {
    pub quantity: u64,
    pub filled: u64,
    pub state: ChildState,
    pub intent: ChildIntent,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Fill { child: String, quantity: u64, effective: u64 }
#[derive(Debug, Clone, PartialEq, Eq)]
struct Correction { fill_id: String, quantity: u64 }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parent {
    target: u64,
    cancelled: bool,
    children: BTreeMap<String, Child>,
    fills: BTreeMap<String, Fill>,
    corrections: BTreeMap<String, Correction>,
}
impl Parent {
    pub fn new(target: u64) -> Result<Self, Error> {
        if target == 0 { return Err(Error::InvalidQuantity); }
        Ok(Self { target, cancelled: false, children: BTreeMap::new(), fills: BTreeMap::new(), corrections: BTreeMap::new() })
    }
    pub fn target(&self) -> u64 { self.target }
    pub fn filled(&self) -> u128 {
        self.children.values().map(|c| u128::from(c.filled)).sum()
    }
    pub fn reserved(&self) -> u128 {
        self.children.values().filter(|c| c.state != ChildState::Terminal)
            .map(|c| u128::from(c.quantity.saturating_sub(c.filled))).sum()
    }
    pub fn available(&self) -> i128 {
        i128::from(self.target) - self.filled() as i128 - self.reserved() as i128
    }
    pub fn state(&self) -> ParentState {
        let live = self.children.values().any(|c| c.state != ChildState::Terminal);
        if self.filled() >= u128::from(self.target) {
            if live { ParentState::Draining } else { ParentState::Completed }
        } else if self.cancelled {
            if live { ParentState::Draining } else { ParentState::Cancelled }
        } else { ParentState::Active }
    }
    pub fn children(&self) -> impl Iterator<Item = (&str, &Child)> {
        self.children.iter().map(|(id, child)| (id.as_str(), child))
    }
    pub fn child(&self, id: &str) -> Option<&Child> { self.children.get(id) }
    /// Every child is reserved with its intent; a reprice must name an existing child.
    pub fn reserve(&mut self, id: String, quantity: u64, intent: ChildIntent) -> Result<(), Error> {
        if quantity == 0 || id.is_empty() { return Err(Error::InvalidQuantity); }
        if self.children.contains_key(&id) { return Err(Error::DuplicateChild); }
        if let ChildIntent::Reprice { replaces } = &intent
            && !self.children.contains_key(replaces) { return Err(Error::UnknownChild); }
        if self.state() != ParentState::Active { return Err(Error::Closed); }
        if i128::from(quantity) > self.available() { return Err(Error::NoCapacity); }
        self.children.insert(id, Child { quantity, filled: 0, state: ChildState::PendingSubmit, intent });
        Ok(())
    }
    pub fn acknowledge(&mut self, id: &str) -> Result<(), Error> {
        let c = self.children.get_mut(id).ok_or(Error::UnknownChild)?;
        if c.state == ChildState::PendingSubmit { c.state = ChildState::Working; }
        // Duplicate or late acknowledgements never reopen terminal/pending-cancel children.
        Ok(())
    }
    pub fn request_cancel(&mut self, id: &str) -> Result<(), Error> {
        let c = self.children.get_mut(id).ok_or(Error::UnknownChild)?;
        if c.state != ChildState::Terminal { c.state = ChildState::PendingCancel; }
        Ok(())
    }
    /// The venue refused a cancel: the child is still working and may be cancelled again.
    pub fn reject_cancel(&mut self, id: &str) -> Result<(), Error> {
        let c = self.children.get_mut(id).ok_or(Error::UnknownChild)?;
        if c.state == ChildState::PendingCancel { c.state = ChildState::Working; }
        Ok(())
    }
    pub fn confirm_terminal(&mut self, id: &str) -> Result<(), Error> {
        let c = self.children.get_mut(id).ok_or(Error::UnknownChild)?;
        c.state = ChildState::Terminal;
        Ok(())
    }
    pub fn cancel(&mut self) {
        self.cancelled = true;
        for c in self.children.values_mut() {
            if c.state != ChildState::Terminal { c.state = ChildState::PendingCancel; }
        }
    }
    /// Apply an authoritative incremental fill once, including late external facts.
    /// Overfills remain visible as a negative capacity; they never authorize more orders.
    pub fn fill(&mut self, report_id: String, child: &str, quantity: u64) -> Result<bool, Error> {
        if quantity == 0 || report_id.is_empty() { return Err(Error::InvalidQuantity); }
        let report = Fill { child: child.to_owned(), quantity, effective: quantity };
        if self.corrections.contains_key(&report_id) { return Err(Error::Conflict); }
        if let Some(old) = self.fills.get(&report_id) {
            return if old.child == report.child && old.quantity == report.quantity { Ok(false) } else { Err(Error::Conflict) };
        }
        let c = self.children.get_mut(child).ok_or(Error::UnknownChild)?;
        c.filled = c.filled.checked_add(quantity).ok_or(Error::Overflow)?;
        if c.filled >= c.quantity { c.state = ChildState::Terminal; }
        self.fills.insert(report_id, report);
        Ok(true)
    }
    /// Effective quantity of a previously applied fill, after any corrections.
    pub fn fill_effective(&self, report_id: &str) -> Option<u64> {
        self.fills.get(report_id).map(|f| f.effective)
    }
    /// Replace the effective quantity of an existing fill; zero means a bust.
    /// Corrections must arrive in authoritative source order. Terminal children
    /// remain terminal until an explicit reconciliation workflow establishes otherwise.
    pub fn correct_fill(&mut self, report_id: String, fill_id: &str, quantity: u64) -> Result<bool, Error> {
        if report_id.is_empty() { return Err(Error::InvalidQuantity); }
        if self.fills.contains_key(&report_id) { return Err(Error::Conflict); }
        let correction = Correction { fill_id: fill_id.to_owned(), quantity };
        if let Some(old) = self.corrections.get(&report_id) {
            return if old == &correction { Ok(false) } else { Err(Error::Conflict) };
        }
        let fill = self.fills.get_mut(fill_id).ok_or(Error::UnknownFill)?;
        let child = self.children.get_mut(&fill.child).ok_or(Error::UnknownChild)?;
        let updated = child.filled.checked_sub(fill.effective).ok_or(Error::Conflict)?
            .checked_add(quantity).ok_or(Error::Overflow)?;
        child.filled = updated;
        fill.effective = quantity;
        if updated >= child.quantity { child.state = ChildState::Terminal; }
        self.corrections.insert(report_id, correction);
        Ok(true)
    }
    /// Update target after checking all outstanding commitments. Decreasing below
    /// committed quantity requires cancellation and definitive terminal reports first.
    pub fn amend_target(&mut self, target: u64) -> Result<(), Error> {
        if target == 0 { return Err(Error::InvalidQuantity); }
        if self.state() != ParentState::Active { return Err(Error::Closed); }
        if u128::from(target) < self.filled() + self.reserved() { return Err(Error::NoCapacity); }
        self.target = target;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parent() -> Parent { Parent::new(100).unwrap() }
    #[test]
    fn reserve_and_fill_conserve() {
        let mut p = parent();
        p.reserve("a".into(), 60, ChildIntent::Take).unwrap();
        p.reserve("b".into(), 40, ChildIntent::Take).unwrap();
        assert_eq!(p.available(), 0);
        assert_eq!(p.reserve("c".into(), 1, ChildIntent::Take), Err(Error::NoCapacity));
        p.fill("f1".into(), "a", 20).unwrap();
        assert_eq!((p.filled(), p.reserved(), p.available()), (20, 80, 0));
        p.fill("f2".into(), "a", 40).unwrap();
        p.fill("f3".into(), "b", 40).unwrap();
        assert_eq!(p.state(), ParentState::Completed);
    }
    #[test]
    fn pending_cancel_does_not_release() {
        let mut p = parent();
        p.reserve("a".into(), 100, ChildIntent::Take).unwrap();
        p.request_cancel("a").unwrap();
        p.acknowledge("a").unwrap();
        assert_eq!(p.child("a").unwrap().state, ChildState::PendingCancel);
        assert_eq!(p.reserved(), 100);
        p.confirm_terminal("a").unwrap();
        assert_eq!(p.available(), 100);
    }
    #[test]
    fn rejected_cancel_keeps_the_reservation_and_never_reopens_a_terminal_child() {
        let mut p = parent();
        p.reserve("a".into(), 100, ChildIntent::Make).unwrap();
        p.cancel();
        p.reject_cancel("a").unwrap();
        assert_eq!(p.child("a").unwrap().state, ChildState::Working);
        assert_eq!((p.state(), p.reserved()), (ParentState::Draining, 100));
        p.confirm_terminal("a").unwrap();
        p.reject_cancel("a").unwrap();
        assert_eq!(p.state(), ParentState::Cancelled);
    }
    #[test]
    fn late_fill_is_a_fact_and_duplicates_are_idempotent() {
        let mut p = parent();
        p.reserve("a".into(), 100, ChildIntent::Take).unwrap();
        p.confirm_terminal("a").unwrap();
        p.reserve("b".into(), 100, ChildIntent::Take).unwrap();
        assert_eq!(p.fill("f".into(), "a", 10), Ok(true));
        assert_eq!(p.fill("f".into(), "a", 10), Ok(false));
        assert_eq!(p.fill("f".into(), "a", 11), Err(Error::Conflict));
        assert_eq!(p.available(), -10);
        assert_eq!(p.reserve("c".into(), 1, ChildIntent::Take), Err(Error::NoCapacity));
    }
    #[test]
    fn parent_cancel_drains_until_confirmation() {
        let mut p = parent();
        p.reserve("a".into(), 100, ChildIntent::Take).unwrap();
        p.cancel();
        assert_eq!(p.state(), ParentState::Draining);
        assert_eq!(p.reserve("b".into(), 1, ChildIntent::Take), Err(Error::Closed));
        p.fill("f".into(), "a", 10).unwrap();
        p.confirm_terminal("a").unwrap();
        assert_eq!(p.state(), ParentState::Cancelled);
        assert_eq!(p.filled(), 10);
    }
    #[test]
    fn correction_and_bust_preserve_original_report_identity() {
        let mut p = parent();
        p.reserve("a".into(), 100, ChildIntent::Take).unwrap();
        p.fill("f".into(), "a", 100).unwrap();
        assert_eq!(p.state(), ParentState::Completed);
        assert_eq!(p.correct_fill("c1".into(), "f", 80), Ok(true));
        assert_eq!(p.available(), 20);
        assert_eq!(p.fill("f".into(), "a", 100), Ok(false));
        assert_eq!(p.correct_fill("c1".into(), "f", 80), Ok(false));
        assert_eq!(p.correct_fill("c1".into(), "f", 81), Err(Error::Conflict));
        assert_eq!(p.correct_fill("c2".into(), "f", 0), Ok(true));
        assert_eq!(p.filled(), 0);
        assert_eq!(p.child("a").unwrap().state, ChildState::Terminal);
    }
    #[test]
    fn correction_to_working_child_restores_reservation() {
        let mut p = parent();
        p.reserve("a".into(), 100, ChildIntent::Take).unwrap();
        p.fill("f".into(), "a", 60).unwrap();
        p.correct_fill("c".into(), "f", 40).unwrap();
        assert_eq!((p.filled(), p.reserved(), p.available()), (40, 60, 0));
    }
    #[test]
    fn amendments_respect_commitments() {
        let mut p = parent();
        p.reserve("a".into(), 60, ChildIntent::Take).unwrap();
        assert_eq!(p.amend_target(59), Err(Error::NoCapacity));
        p.amend_target(80).unwrap();
        assert_eq!(p.available(), 20);
        p.cancel();
        assert_eq!(p.amend_target(100), Err(Error::Closed));
    }
    #[test]
    fn intent_is_recorded_and_reprice_must_name_a_known_child() {
        let mut p = parent();
        p.reserve("a".into(), 40, ChildIntent::Make).unwrap();
        let ghost = ChildIntent::Reprice { replaces: "missing".into() };
        assert_eq!(p.reserve("b".into(), 40, ghost), Err(Error::UnknownChild));
        let own = ChildIntent::Reprice { replaces: "b".into() };
        assert_eq!(p.reserve("b".into(), 40, own), Err(Error::UnknownChild));
        p.request_cancel("a").unwrap();
        // A replaced child keeps its reservation until terminal, so a reprice cannot over-commit.
        let reprice = ChildIntent::Reprice { replaces: "a".into() };
        assert_eq!(p.reserve("b".into(), 61, reprice.clone()), Err(Error::NoCapacity));
        p.reserve("b".into(), 60, reprice.clone()).unwrap();
        assert_eq!(p.reserve("c".into(), 1, ChildIntent::FinishUp), Err(Error::NoCapacity));
        assert_eq!(p.child("a").unwrap().intent, ChildIntent::Make);
        assert_eq!(p.child("b").unwrap().intent, reprice);
        assert_eq!(p.child("b").unwrap().intent.code(), "reprice");
    }
    /// Deterministic randomized sequences of reports and commands. Every operation must
    /// either fail leaving the ledger unchanged, or preserve the conservation invariants.
    #[test]
    fn randomized_sequences_preserve_invariants() {
        struct Lcg(u64);
        impl Lcg {
            fn next(&mut self, bound: u64) -> u64 {
                self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (self.0 >> 33) % bound
            }
        }
        for seed in 0..300u64 {
            let mut rng = Lcg(seed);
            let target = 1 + rng.next(200);
            let mut p = Parent::new(target).unwrap();
            let mut fills: BTreeMap<String, u64> = BTreeMap::new();
            let mut next_child = 0u64;
            for step in 0..120 {
                let before = p.clone();
                let ids: Vec<String> = p.children().map(|(id, _)| id.to_owned()).collect();
                let pick = |rng: &mut Lcg| if ids.is_empty() { "none".to_owned() }
                    else { ids[rng.next(ids.len() as u64) as usize].clone() };
                let result: Result<(), Error> = match rng.next(10) {
                    0 | 1 => {
                        let q = 1 + rng.next(target);
                        let committed = p.filled() + p.reserved();
                        let id = format!("c{next_child}");
                        let r = p.reserve(id, q, ChildIntent::Take);
                        if r.is_ok() {
                            next_child += 1;
                            assert_eq!(before.state(), ParentState::Active, "seed {seed} step {step}");
                            assert!(committed + u128::from(q) <= u128::from(target), "seed {seed}");
                        }
                        r
                    }
                    2 => p.acknowledge(&pick(&mut rng)),
                    3 => p.request_cancel(&pick(&mut rng)),
                    4 => p.confirm_terminal(&pick(&mut rng)),
                    9 => p.reject_cancel(&pick(&mut rng)),
                    5 | 6 => {
                        let child = pick(&mut rng);
                        let q = 1 + rng.next(target / 2 + 1);
                        let report = format!("f{step}");
                        p.fill(report.clone(), &child, q).map(|_| { fills.insert(report, q); })
                    }
                    7 => match fills.iter().nth(rng.next(fills.len() as u64 + 1) as usize) {
                        // Replaying an applied fill is idempotent.
                        Some((id, _)) => {
                            let original = p.fills.get(id).unwrap().clone();
                            assert_eq!(p.fill(id.clone(), &original.child, original.quantity), Ok(false));
                            assert_eq!(p, before, "seed {seed}: duplicate changed state");
                            Ok(())
                        }
                        None => { p.cancel(); Ok(()) }
                    },
                    _ => match fills.keys().nth(rng.next(fills.len() as u64 + 1) as usize).cloned() {
                        Some(id) => {
                            let q = rng.next(target / 2 + 1);
                            p.correct_fill(format!("x{step}"), &id, q).map(|_| { fills.insert(id, q); })
                        }
                        None => Ok(()),
                    },
                };
                if result.is_err() {
                    assert_eq!(p, before, "seed {seed} step {step}: failed operation mutated state");
                }
                // Parent fill is exactly the sum of effective child fills: no double counting.
                assert_eq!(p.filled(), fills.values().map(|q| u128::from(*q)).sum::<u128>(), "seed {seed}");
                let live = p.children().any(|(_, c)| c.state != ChildState::Terminal);
                match p.state() {
                    ParentState::Completed => assert!(!live && p.filled() >= u128::from(target)),
                    ParentState::Cancelled => assert!(!live && p.cancelled),
                    ParentState::Draining => assert!(live),
                    ParentState::Active => assert!(!p.cancelled && p.filled() < u128::from(target)),
                }
                if p.state() != ParentState::Active {
                    assert_eq!(p.clone().reserve("late".into(), 1, ChildIntent::Take), Err(Error::Closed));
                }
            }
        }
    }
    #[test]
    fn invalid_reports_leave_state_unchanged() {
        let mut p = parent();
        p.reserve("a".into(), 100, ChildIntent::Take).unwrap();
        let before = p.clone();
        assert_eq!(p.fill("f".into(), "missing", 1), Err(Error::UnknownChild));
        assert_eq!(p.fill("f".into(), "a", 0), Err(Error::InvalidQuantity));
        assert_eq!(p, before);
    }
}
