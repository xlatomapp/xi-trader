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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Child {
    pub quantity: u64,
    pub filled: u64,
    pub state: ChildState,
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
    pub fn reserve(&mut self, id: String, quantity: u64) -> Result<(), Error> {
        if quantity == 0 || id.is_empty() { return Err(Error::InvalidQuantity); }
        if self.children.contains_key(&id) { return Err(Error::DuplicateChild); }
        if self.state() != ParentState::Active { return Err(Error::Closed); }
        if i128::from(quantity) > self.available() { return Err(Error::NoCapacity); }
        self.children.insert(id, Child { quantity, filled: 0, state: ChildState::PendingSubmit });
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
        p.reserve("a".into(), 60).unwrap();
        p.reserve("b".into(), 40).unwrap();
        assert_eq!(p.available(), 0);
        assert_eq!(p.reserve("c".into(), 1), Err(Error::NoCapacity));
        p.fill("f1".into(), "a", 20).unwrap();
        assert_eq!((p.filled(), p.reserved(), p.available()), (20, 80, 0));
        p.fill("f2".into(), "a", 40).unwrap();
        p.fill("f3".into(), "b", 40).unwrap();
        assert_eq!(p.state(), ParentState::Completed);
    }
    #[test]
    fn pending_cancel_does_not_release() {
        let mut p = parent();
        p.reserve("a".into(), 100).unwrap();
        p.request_cancel("a").unwrap();
        p.acknowledge("a").unwrap();
        assert_eq!(p.child("a").unwrap().state, ChildState::PendingCancel);
        assert_eq!(p.reserved(), 100);
        p.confirm_terminal("a").unwrap();
        assert_eq!(p.available(), 100);
    }
    #[test]
    fn late_fill_is_a_fact_and_duplicates_are_idempotent() {
        let mut p = parent();
        p.reserve("a".into(), 100).unwrap();
        p.confirm_terminal("a").unwrap();
        p.reserve("b".into(), 100).unwrap();
        assert_eq!(p.fill("f".into(), "a", 10), Ok(true));
        assert_eq!(p.fill("f".into(), "a", 10), Ok(false));
        assert_eq!(p.fill("f".into(), "a", 11), Err(Error::Conflict));
        assert_eq!(p.available(), -10);
        assert_eq!(p.reserve("c".into(), 1), Err(Error::NoCapacity));
    }
    #[test]
    fn parent_cancel_drains_until_confirmation() {
        let mut p = parent();
        p.reserve("a".into(), 100).unwrap();
        p.cancel();
        assert_eq!(p.state(), ParentState::Draining);
        assert_eq!(p.reserve("b".into(), 1), Err(Error::Closed));
        p.fill("f".into(), "a", 10).unwrap();
        p.confirm_terminal("a").unwrap();
        assert_eq!(p.state(), ParentState::Cancelled);
        assert_eq!(p.filled(), 10);
    }
    #[test]
    fn correction_and_bust_preserve_original_report_identity() {
        let mut p = parent();
        p.reserve("a".into(), 100).unwrap();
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
        p.reserve("a".into(), 100).unwrap();
        p.fill("f".into(), "a", 60).unwrap();
        p.correct_fill("c".into(), "f", 40).unwrap();
        assert_eq!((p.filled(), p.reserved(), p.available()), (40, 60, 0));
    }
    #[test]
    fn amendments_respect_commitments() {
        let mut p = parent();
        p.reserve("a".into(), 60).unwrap();
        assert_eq!(p.amend_target(59), Err(Error::NoCapacity));
        p.amend_target(80).unwrap();
        assert_eq!(p.available(), 20);
        p.cancel();
        assert_eq!(p.amend_target(100), Err(Error::Closed));
    }
    #[test]
    fn invalid_reports_leave_state_unchanged() {
        let mut p = parent();
        p.reserve("a".into(), 100).unwrap();
        let before = p.clone();
        assert_eq!(p.fill("f".into(), "missing", 1), Err(Error::UnknownChild));
        assert_eq!(p.fill("f".into(), "a", 0), Err(Error::InvalidQuantity));
        assert_eq!(p, before);
    }
}
