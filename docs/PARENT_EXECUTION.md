# Parent execution (M3, M5, M8)

Xi parents are institutional orders whose lifecycle and quantity accounting Xi
owns, executed through ordinary NautilusTrader child orders. Design decisions:
`.agent/decisions/ADR-0002.md` and `ADR-0003.md`.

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
Only `Market` and `Limit` envelopes are supported, with a quantity at the
instrument's size precision and a multiple of its size increment. An invalid
envelope is denied with an `XI_...` reason; an unknown `xi_` parameter is denied too,
so a misspelling is never ignored.

## Policies

`xi_policy` chooses how the parent is worked (ADR-0003). `xi_interval_secs`
(default 1) is how often the policy is asked.

| Policy | Schedule | Required parameters |
|---|---|---|
| `slice` (default) | Fixed slices, one at a time | `xi_slice_qty` |
| `twap` | Equal quantity per bucket | `xi_horizon_secs`, `xi_slices` |
| `vwap` | Buckets weighted by a curve you supply | `xi_horizon_secs`, `xi_volume_curve` (`"4,3,2,3,4"`) |
| `pov` | Share of volume traded since the start | `xi_participation_bps`, and `xi_max_behind_qty` when neutral |
| `adaptive` | `twap`, running ahead when size is offered | `xi_horizon_secs`, `xi_slices`, `xi_opportunity_qty` |
| `pressure` | `twap`, running ahead when the market presses against it | `xi_horizon_secs`, `xi_slices` |

`xi_start_at_ns` (any policy, UNIX nanoseconds) is the earliest time to trade, for a
parent submitted before its session opens. The policy is not asked until that time has
passed **and** a quote from that time or later has arrived, so the parent cannot trade on
the previous session's last price or on a pre-market quote. Schedules and `pov` volume
are measured from it. **Without it a parent starts at once on the latest quote, however
old**, so set it whenever you submit outside trading hours.

Options for every policy except `slice`:

| Parameter | Meaning | Default |
|---|---|---|
| `xi_urgency` | `passive`: rest until the horizon, then take the remainder. `neutral`: rest, but take what is overdue. `aggressive`: take what is due | `neutral` |
| `xi_max_behind_qty` | How far behind schedule `neutral` may fall | largest bucket |
| `xi_max_child_qty` | Largest child, also after a restart or a gap | none |
| `xi_reprice_ticks` | How far the market must move away before a resting child is repriced | 1 |

`adaptive` also takes liquidity when the far side shows at least
`xi_opportunity_qty` and the spread is at most `xi_tight_ticks` (default 1), up to
`xi_max_ahead_bps` of the target ahead of schedule (default 1000).

`pressure` also takes liquidity when resting size and signed trades both lean against the
parent (towards buying for a buyer) by at least `xi_signal_bps` (default 3000, out of
10000), up to `xi_max_ahead_bps` ahead of schedule (default 1000). Trades are counted over
`xi_signal_secs` (default 30). Resting size is the touch, or the best `xi_depth_levels`
levels if you set it, which needs an order book feed. Until a whole window has been
followed, or when a signal is missing, it is plain `twap`. See
[MICROSTRUCTURE.md](MICROSTRUCTURE.md).

A child never commits more than is due (plus the `adaptive` or `pressure` allowance) and is never
priced beyond the parent limit. At the horizon the remainder is taken; if the limit
does not allow that, or the remainder is below the instrument minimum, the parent
ends `Cancelled` with its shortfall in the report. `pov` has no horizon and runs
until filled or cancelled. These policies refuse post-only, IOC and FOK envelopes.

`XiParentAlgorithm::register_policy` adds your own `ChildPolicy`: a pure function
from a `PolicyView` to a `Decision`. The algorithm still enforces the parent's capacity
and limit.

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

- One working child at a time. Taking liquidity is `Take`, resting is `Make`, a
  resting replacement after the market moved away is `Reprice`, and the sweep at the
  horizon (or a final residual slice) is `FinishUp`.
- To reprice or cross, the working child is cancelled first and replaced only once
  the cancel is confirmed, so the two can never both fill. A refused cancel is retried.
- `ParentReport::decisions` holds what the policy saw for each child: policy and
  version, time, bid, ask, filled, due, market volume and, for policies that use market
  signals, the pressure seen. It is mirrored in the child's
  `xi:decision=` tag.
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
- Policies are asked on a timer, not on every quote, and work one child at a time.
- `vwap` follows the curve you supply; Xi does not build one from history.
- After a restart `pov` counts volume from its filled quantity, so volume traded while
  it was down is ignored.
- `pov` counts all printed volume, which on a live feed includes its own fills.
- After a restart market signals start empty, so `pressure` is `twap` for one window.
- With `xi_depth_levels` the algorithm subscribes to managed L2 book deltas. If another
  component already manages that book differently, such as from depth snapshots, the
  native engine logs a refusal and the policy reads the book that component keeps.
- Restart recovery is exercised through replay of cached history; a live
  restart against a persisted cache has not been run end to end.
- Python strategies cannot yet submit Xi parents through the facade.

## Validation

```bash
bash scripts/validate-xi-baseline.bash
```
