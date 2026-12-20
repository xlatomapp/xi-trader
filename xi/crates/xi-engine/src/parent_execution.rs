//! Parent execution coordination. The gateway owns child order transport;
//! the ledger owns parent commitments. Submission uncertainty must not release capacity.
use super::parent::{Parent, Error as LedgerError, ChildIntent, ChildState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildRequest {
    pub id: String,
    pub quantity: u64,
    pub intent: ChildIntent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dispatch {
    Sent,
    DefinitelyNotSent,
    Unknown,
}

/// Implementations must distinguish definite local failure from ambiguous transport failure.
/// A successful dispatch is not an exchange acknowledgment.
pub trait ChildGateway {
    fn submit(&mut self, request: &ChildRequest) -> Dispatch;
    fn cancel(&mut self, child_id: &str) -> Dispatch;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChildReport {
    Accepted { child: String },
    Terminal { child: String },
    Fill { report_id: String, child: String, quantity: u64 },
    Correction { report_id: String, fill_id: String, quantity: u64 },
}

pub struct ParentExecution<G> {
    ledger: Parent,
    gateway: G,
}
impl<G: ChildGateway> ParentExecution<G> {
    pub fn new(ledger: Parent, gateway: G) -> Self { Self { ledger, gateway } }
    pub fn ledger(&self) -> &Parent { &self.ledger }
    pub fn gateway(&self) -> &G { &self.gateway }

    /// Recover ownership after a callback-scoped gateway has finished.
    /// No ledger state or outstanding reservation is discarded.
    pub fn into_parts(self) -> (Parent, G) {
        (self.ledger, self.gateway)
    }


    /// Reserve before calling the gateway. An ambiguous submission is retained.
    pub fn submit(&mut self, request: ChildRequest) -> Result<Dispatch, LedgerError> {
        self.ledger.reserve(request.id.clone(), request.quantity, request.intent.clone())?;
        let outcome = self.gateway.submit(&request);
        if outcome == Dispatch::DefinitelyNotSent {
            self.ledger.confirm_terminal(&request.id)?;
        }
        Ok(outcome)
    }

    /// A cancel request never releases the outstanding reservation.
    /// Retry is explicit and only safe with an idempotent gateway.
    pub fn cancel_child(&mut self, id: &str) -> Result<Option<Dispatch>, LedgerError> {
        let state = self.ledger.child(id).ok_or(LedgerError::UnknownChild)?.state;
        if state == ChildState::Terminal || state == ChildState::PendingCancel {
            return Ok(None);
        }
        self.ledger.request_cancel(id)?;
        Ok(Some(self.gateway.cancel(id)))
    }

    /// Stop new parent submissions before dispatching child cancellations.
    pub fn cancel_parent(&mut self) -> Vec<(String, Dispatch)> {
        let ids: Vec<_> = self.ledger.children()
            .filter(|(_, child)| matches!(child.state, ChildState::PendingSubmit | ChildState::Working))
            .map(|(id, _)| id.to_owned()).collect();
        self.ledger.cancel();
        ids.into_iter().map(|id| {
            let result = self.gateway.cancel(&id);
            (id, result)
        }).collect()
    }

    /// Reports are external facts; apply even when the parent is closed.
    pub fn report(&mut self, report: ChildReport) -> Result<(), LedgerError> {
        match report {
            ChildReport::Accepted { child } => self.ledger.acknowledge(&child),
            ChildReport::Terminal { child } => self.ledger.confirm_terminal(&child),
            ChildReport::Fill { report_id, child, quantity } =>
                self.ledger.fill(report_id, &child, quantity).map(|_| ()),
            ChildReport::Correction { report_id, fill_id, quantity } =>
                self.ledger.correct_fill(report_id, &fill_id, quantity).map(|_| ()),
        }
    }

    /// Retry only after the caller has reconciled the previous attempt and
    /// established that cancellation is still required and safe to repeat.
    pub fn retry_cancel_after_reconciliation(&mut self, id: &str) -> Result<Dispatch, LedgerError> {
        let child = self.ledger.child(id).ok_or(LedgerError::UnknownChild)?;
        if child.state != ChildState::PendingCancel { return Err(LedgerError::Conflict); }
        Ok(self.gateway.cancel(id))
    }

    pub fn amend_target(&mut self, quantity: u64) -> Result<(), LedgerError> {
        self.ledger.amend_target(quantity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::parent::ParentState;
    struct SimGateway {
        outcome: Dispatch,
        submissions: Vec<ChildRequest>,
        cancellations: Vec<String>,
    }
    impl ChildGateway for SimGateway {
        fn submit(&mut self, request: &ChildRequest) -> Dispatch {
            self.submissions.push(request.clone());
            self.outcome
        }
        fn cancel(&mut self, id: &str) -> Dispatch {
            self.cancellations.push(id.to_owned());
            self.outcome
        }
    }
    fn setup(outcome: Dispatch) -> ParentExecution<SimGateway> {
        ParentExecution::new(Parent::new(100).unwrap(), SimGateway {
            outcome, submissions: vec![], cancellations: vec![],
        })
    }
    fn request(id: &str, quantity: u64) -> ChildRequest {
        ChildRequest { id: id.into(), quantity, intent: ChildIntent::Take }
    }
    #[test]
    fn submit_checks_capacity_before_gateway() {
        let mut p = setup(Dispatch::Sent);
        p.submit(request("a", 60)).unwrap();
        assert_eq!(p.submit(request("b", 41)), Err(LedgerError::NoCapacity));
        assert_eq!(p.gateway().submissions.len(), 1);
        assert_eq!(p.ledger().reserved(), 60);
        assert_eq!(p.ledger().child("a").unwrap().state, ChildState::PendingSubmit);
    }
    #[test]
    fn ambiguous_submit_retains_capacity() {
        let mut p = setup(Dispatch::Unknown);
        assert_eq!(p.submit(request("a", 100)), Ok(Dispatch::Unknown));
        assert_eq!(p.ledger().available(), 0);
        assert_eq!(p.submit(request("b", 1)), Err(LedgerError::NoCapacity));
    }
    #[test]
    fn definite_local_failure_releases_capacity() {
        let mut p = setup(Dispatch::DefinitelyNotSent);
        p.submit(request("a", 100)).unwrap();
        assert_eq!(p.ledger().available(), 100);
        assert_eq!(p.ledger().child("a").unwrap().state, ChildState::Terminal);
    }
    #[test]
    fn cancel_drains_and_late_fill_is_retained() {
        let mut p = setup(Dispatch::Sent);
        p.submit(request("a", 100)).unwrap();
        p.report(ChildReport::Accepted { child: "a".into() }).unwrap();
        assert_eq!(p.cancel_parent(), vec![("a".into(), Dispatch::Sent)]);
        assert_eq!(p.cancel_parent(), vec![]);
        assert_eq!(p.ledger().state(), ParentState::Draining);
        assert_eq!(p.ledger().reserved(), 100);
        p.report(ChildReport::Fill { report_id: "f".into(), child: "a".into(), quantity: 20 }).unwrap();
        p.report(ChildReport::Terminal { child: "a".into() }).unwrap();
        assert_eq!(p.ledger().state(), ParentState::Cancelled);
        assert_eq!(p.ledger().filled(), 20);
    }
    #[test]
    fn explicit_cancel_retry_retains_reservation() {
        let mut p = setup(Dispatch::Unknown);
        p.submit(request("a", 100)).unwrap();
        assert_eq!(p.retry_cancel_after_reconciliation("a"), Err(LedgerError::Conflict));
        p.cancel_child("a").unwrap();
        assert_eq!(p.retry_cancel_after_reconciliation("a"), Ok(Dispatch::Unknown));
        assert_eq!(p.ledger().reserved(), 100);
        p.report(ChildReport::Terminal { child: "a".into() }).unwrap();
        assert_eq!(p.retry_cancel_after_reconciliation("a"), Err(LedgerError::Conflict));
    }
    #[test]
    fn cancel_dispatch_does_not_release_or_repeat() {
        let mut p = setup(Dispatch::Unknown);
        p.submit(request("a", 100)).unwrap();
        assert_eq!(p.cancel_child("a"), Ok(Some(Dispatch::Unknown)));
        assert_eq!(p.cancel_child("a"), Ok(None));
        assert_eq!(p.ledger().reserved(), 100);
        assert_eq!(p.gateway().cancellations.len(), 1);
    }
}
