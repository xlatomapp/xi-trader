# Parent execution (M3)

Xi parents are institutional orders whose lifecycle and quantity accounting Xi
owns, executed through ordinary NautilusTrader child orders. Design decision:
`.agent/decisions/ADR-0002.md`.

## Model

| Concern | Owner |
|---|---|
| Parent target, reservations, fills, corrections, lifecycle | Xi `Parent` ledger (`xi_engine::parent`) |
| Child orders, risk checks, matching, positions, PnL | Native engine (unchanged vendor) |
| Hosting, scheduling, event routing | `XiParentAlgorithm`, a native execution algorithm |

A strategy submits a parent as a native order (the *envelope*) addressed to the
algorithm. The envelope is never sent to a venue and keeps its original
quantity. Children are spawned from it, linked by `exec_spawn_id`, and attributed
to the submitting strategy. When the parent ends, the envelope is closed locally
with `OrderCanceled`, which is the only local terminal transition the native model
offers. **Do not infer the outcome from the envelope status.**

## Submitting a parent (Rust)

```rust
let params = IndexMap::from([
    (Ustr::from("xi_slice_qty"), Ustr::from("0.030")),   // required, exact
    (Ustr::from("xi_interval_secs"), Ustr::from("1")),  // optional, default 1
]);
let order = self.order().market(instrument_id, OrderSide::Buy, Quantity::from("0.100"),
    None, None, None, Some(ExecAlgorithmId::from("XI-PARENT")), Some(params), None, None);
self.submit_order(order, None, None, None)?;
```

Register the algorithm with
`XiParentAlgorithm::new(ExecutionAlgorithmConfig { exec_algorithm_id: Some("XI-PARENT".into()), .. })`.
Only `Market` and `Limit` envelopes are supported. An invalid envelope is denied
with `XI_UNSUPPORTED_PARENT_ORDER_TYPE`, `XI_INVALID_SLICE_QTY` (missing, zero or
finer than the instrument precision) or `XI_INVALID_INTERVAL`.

## Observing the outcome

Every parent change is published as a `ParentReport` on the message bus topic
`report_topic(strategy_id)` (`xi.parent.<strategy_id>`):

```rust
msgbus::subscribe_any(report_topic(strategy_id).as_str().into(),
    ShareableMessageHandler::from_typed(|r: &ParentReport| { /* ... */ }), None);
```

`state` is `Active`, `Draining` (no new children; waiting for working children
to end), `Completed` or `Cancelled`; `closed` means the envelope is closed and the
parent will never submit another child. `filled` and `target` are in instrument
quantity atoms (quantity × 10^size_precision).

## Child intent

Each child has exactly one intent, which says why the algorithm created it:

| Intent | Meaning |
|---|---|
| `Make` | Rest passively and wait to be filled |
| `Take` | Cross the spread now |
| `Reprice` | Replace a resting child of the same parent (`replaces`) |
| `FinishUp` | Complete the end of the schedule or a residual |

The ledger holds the intent; the native child carries it as tag
`xi:intent=<code>` (plus `xi:replaces=<child>`). Liquidity side is a fill fact
(`liquidity_side`), and open/close is the parent's position effect. Unwinding is
a strategy or risk decision: submit a new parent or cancel the current one.

## Behaviour

- One working child at a time; a slice every `xi_interval_secs`. Market
  envelopes produce `Take` children, limit envelopes `Make` children at the
  envelope price, and a final residual smaller than a slice is `FinishUp`.
- Cancelling the envelope (strategy `cancel_order`) stops new children and
  cancels working ones; the parent drains to `Cancelled`.
- A child that is denied or rejected cancels the parent; the algorithm does not
  retry. An expired child does not.
- Fill busts and corrections (`OrderFillVoided`) are applied to the ledger. A
  closed parent never trades again; a later correction is reported and any
  shortfall is left to the strategy.
- Parent fills always equal the sum of the native children's fills. Duplicate
  reports are idempotent.

## Replay and recovery

`replay_parent(envelope, children)` rebuilds a parent from the native cache by
applying the children's event history through the same function used live; the
tests assert that replay reproduces the live report exactly. On start, the
algorithm replays every open envelope it owns and resumes it. A parent whose
history cannot be explained (for example a child without an intent tag) is left
untouched and logged for the operator.

## Limitations

- Parent amendment is not supported: native modify of an envelope is denied.
  Cancel and submit a new parent.
- Children share the envelope's instrument and venue.
- The child policy is fixed (no repricing, no pluggable policy, no decision
  snapshot yet).
- Restart recovery is exercised through replay of cached history; a live
  restart against a persisted cache has not been run end to end.
- Python strategies cannot yet submit Xi parents through the facade.

## Validation

```bash
bash scripts/validate-xi-baseline.bash
```
