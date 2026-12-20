//! Convert native order-level events to Xi parent reports.
//! One bridge is scoped to a single parent, instrument and strategy.
//! Position-level split fills must not be passed to this adapter.
use xi_model::{
    events::order::any::OrderEventAny,
    identifiers::{InstrumentId, StrategyId},
    enums::OrderSide,
    types::Quantity,
};
use super::parent_execution::ChildReport;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeError { WrongScope, InvalidQuantity, UnknownChild, Conflict, Unsupported }

pub struct NativeReportBridge {
    instrument: InstrumentId,
    strategy: StrategyId,
    side: OrderSide,
    precision: u8,
    children: BTreeMap<String, String>,
}
impl NativeReportBridge {
    pub fn new(instrument: InstrumentId, strategy: StrategyId, side: OrderSide, precision: u8) -> Self {
        Self { instrument, strategy, side, precision, children: BTreeMap::new() }
    }
    /// Bind the native client order ID before submitting the child.
    /// Duplicate bindings are refused, including attempts to reuse a Xi child ID.
    pub fn bind(&mut self, native_id: String, child: String) -> Result<(), BridgeError> {
        if native_id.is_empty() || child.is_empty() || self.children.contains_key(&native_id)
            || self.children.values().any(|existing| existing == &child) {
            return Err(BridgeError::Conflict);
        }
        self.children.insert(native_id, child);
        Ok(())
    }
    pub fn native_id(&self, child: &str) -> Option<&str> {
        self.children.iter().find(|(_, value)| value.as_str() == child)
            .map(|(key, _)| key.as_str())
    }

    /// Convert a native fixed-point quantity to instrument atoms, without floating point.
    /// Reject excessive precision rather than silently truncating.
    pub fn atoms(&self, quantity: Quantity) -> Result<u64, BridgeError> {
        if quantity.is_undefined() { return Err(BridgeError::InvalidQuantity); }
        // Decimal conversion retains the native fixed-point value, not a formatted display.
        decimal_atoms(&quantity.as_decimal().to_string(), self.precision)
    }
    /// Accept only authoritative order-level events in the configured scope.
    /// Void events require explicit reconciliation of remaining quantity and
    /// reopened order status; do not silently interpret them as a full bust.
    pub fn translate(&self, event: &OrderEventAny) -> Result<Option<ChildReport>, BridgeError> {
        if event.instrument_id() != self.instrument || event.strategy_id() != self.strategy {
            return Err(BridgeError::WrongScope);
        }
        let native_id = event.client_order_id().to_string();
        let child = self.children.get(&native_id).ok_or(BridgeError::UnknownChild)?.clone();
        match event {
            OrderEventAny::Accepted(_) => Ok(Some(ChildReport::Accepted { child })),
            OrderEventAny::Denied(_) | OrderEventAny::Rejected(_) |
            OrderEventAny::Canceled(_) | OrderEventAny::Expired(_) =>
                Ok(Some(ChildReport::Terminal { child })),
            OrderEventAny::Filled(fill) => {
                if fill.order_side != self.side { return Err(BridgeError::WrongScope); }
                let quantity = self.atoms(fill.last_qty)?;
                if quantity == 0 { return Err(BridgeError::InvalidQuantity); }
                // Scope the venue trade identity by account, instrument and native child.
                // Length-prefix every field to prevent delimiter collisions.
                let fields = [fill.account_id.to_string(), self.instrument.to_string(),
                    native_id, fill.trade_id.to_string()];
                let report_id = fields.iter().map(|s| format!("{}:{}", s.len(), s)).collect::<Vec<_>>().join("");
                Ok(Some(ChildReport::Fill { report_id, child, quantity }))
            }
            OrderEventAny::FillVoided(_) | OrderEventAny::Updated(_) =>
                Err(BridgeError::Unsupported),
            _ => Ok(None),
        }
    }
}

pub(crate) fn decimal_atoms(value: &str, precision: u8) -> Result<u64, BridgeError> {
    let (whole, fractional) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty() || !whole.bytes().chain(fractional.bytes()).all(|b| b.is_ascii_digit()) {
        return Err(BridgeError::InvalidQuantity);
    }
    let precision = usize::from(precision);
    let mut result = whole.parse::<u64>().map_err(|_| BridgeError::InvalidQuantity)?;
    for i in 0..precision {
        let digit = fractional.as_bytes().get(i).map_or(0, |b| u64::from(*b - b'0'));
        result = result.checked_mul(10).and_then(|n| n.checked_add(digit))
            .ok_or(BridgeError::InvalidQuantity)?;
    }
    if fractional.as_bytes().get(precision..).is_some_and(|s| s.iter().any(|b| *b != b'0')) {
        return Err(BridgeError::InvalidQuantity);
    }
    Ok(result)
}



/// Native command gateway borrowing the strategy only for a single operation.
/// A caller retains the ledger and bridge between event-loop callbacks.
pub struct NativeChildGateway<'a, S, F> {
    strategy: &'a mut S,
    bridge: &'a mut NativeReportBridge,
    factory: F,
    client_id: Option<xi_model::identifiers::ClientId>,
}

impl<'a, S, F> NativeChildGateway<'a, S, F> {
    pub fn new(
        strategy: &'a mut S,
        bridge: &'a mut NativeReportBridge,
        factory: F,
        client_id: Option<xi_model::identifiers::ClientId>,
    ) -> Self {
        Self { strategy, bridge, factory, client_id }
    }
}

impl<S, F> super::parent_execution::ChildGateway for NativeChildGateway<'_, S, F>
where
    S: nautilus_trading::strategy::Strategy + nautilus_trading::strategy::StrategyNative,
    F: FnMut(&S, &super::parent_execution::ChildRequest) -> Option<xi_model::orders::OrderAny>,
{
    fn submit(&mut self, request: &super::parent_execution::ChildRequest)
        -> super::parent_execution::Dispatch
    {
        use super::parent_execution::Dispatch;
        use xi_model::{enums::OrderStatus, orders::Order};
        // Factory is construction only; it must not dispatch or mutate the OMS.
        let Some(order) = (self.factory)(self.strategy, request) else {
            return Dispatch::DefinitelyNotSent;
        };
        if order.instrument_id() != self.bridge.instrument
            || order.strategy_id() != self.bridge.strategy
            || order.order_side() != self.bridge.side
            || order.status() != OrderStatus::Initialized
            || self.bridge.atoms(order.quantity()) != Ok(request.quantity)
            || request.quantity == 0
        {
            return Dispatch::DefinitelyNotSent;
        }
        if self.bridge.bind(order.client_order_id().to_string(), request.id.clone()).is_err() {
            return Dispatch::DefinitelyNotSent;
        }
        // Native errors may occur after cache insertion or command dispatch.
        // Keep both the binding and reservation until authoritative reconciliation.
        match self.strategy.submit_order(order, None, self.client_id, None) {
            Ok(()) => Dispatch::Sent,
            Err(_) => Dispatch::Unknown,
        }
    }

    fn cancel(&mut self, child_id: &str) -> super::parent_execution::Dispatch {
        use super::parent_execution::Dispatch;
        use xi_model::identifiers::ClientOrderId;
        let Some(native_id) = self.bridge.native_id(child_id) else {
            return Dispatch::DefinitelyNotSent;
        };
        let Ok(id) = ClientOrderId::new_checked(native_id) else {
            return Dispatch::DefinitelyNotSent;
        };
        match self.strategy.cancel_order(id, self.client_id, None) {
            Ok(()) => Dispatch::Sent,
            Err(_) => Dispatch::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_atoms_never_round() {
        assert_eq!(decimal_atoms("1.250", 2), Ok(125));
        assert_eq!(decimal_atoms("1.251", 2), Err(BridgeError::InvalidQuantity));
        assert_eq!(decimal_atoms("1000", 0), Ok(1000));
        assert_eq!(decimal_atoms("-1", 0), Err(BridgeError::InvalidQuantity));
        assert_eq!(decimal_atoms("18446744073709551615", 1), Err(BridgeError::InvalidQuantity));
    }
}
