---
template: roadmap
template_version: 2.0.0
template_digest: "938b804e31855ad2d8e66c8a04f659b8750c6c3dbe1480242264f7cc5c1732ba"
project_owned: true
record_contract: roadmap
record_schema_version: 1
status: current
current_milestone: MILESTONE-0009
---

# Project Roadmap

## Product outcome

Independent Rust-native, Python-friendly quantitative trading and institutional execution platform on a pinned local reference engine, with Xi-owned differentiated functionality and selective progressive replacement.

## Ordering principles

- Deliver runnable workflows and differentiated features before standalone infrastructure or hardening.
- Reuse the original engine, data model, runtime, adapters, simulation and accounting unless a concrete requirement justifies extension or replacement.
- Introduce Xi-owned contracts at real substitution boundaries; use static dispatch on hot paths, explicit ports and dependency injection where beneficial. No duplicate authoritative engine or gratuitous wrappers.
- Each execution feature includes essential correctness, risk, replay and accounting checks; broader performance, packaging and release validation is deferred. Live trading requires appropriate safety and deployment acceptance.
- Milestone-only squash merges. Keep optional infrastructure optional. Preserve applicable existing Xi Execution business contracts.

## Milestones

### MILESTONE-0001 — M0 — Verified vendored foundation

- **Status:** completed
- **Outcome:** Exact local source and working Rust/Python facades; clean workspace.
- **Why now:** Completed prerequisite.
- **Depends on:** none

#### Scope

Preserve original engine, no rebranding.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [x] EC-001: Source fingerprint, locked graph, native/Python smoke and clean-tree promotion passed.

#### Evidence

Runs 48949257751, 48957925576, 48963309162, 48963812440, 48981180412; squash eb4ee719.

#### Next milestone

MILESTONE-0002

### MILESTONE-0002 — M1 — Local packaging and installation

- **Status:** completed
- **Outcome:** Developer can build and install locally and run example.
- **Why now:** Completed prerequisite.
- **Depends on:** MILESTONE-0001

#### Scope

No public distribution infrastructure.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [x] EC-001: Local wheel installation, example and builder checks passed.

#### Evidence

Runs 48981765352, 48983513364; squash f18261bc.

#### Next milestone

MILESTONE-0003

### MILESTONE-0003 — M2 — Executable strategy workflow and extension boundaries

- **Status:** completed
- **Outcome:** Run representative historical strategy through Xi API, with deterministic order/fill/position/PnL output and documented extension points.
- **Why now:** Highest-priority next step: establish usable strategy workflow before institutional extensions.
- **Depends on:** MILESTONE-0002

#### Scope

Reuse native strategy, clock, bus, cache, simulation and accounting. Add only contracts required by the workflow; custom data adapter example. No duplicate runtime.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [x] EC-001: 1. Runnable Python strategy/backtest example using pinned engine and local fixture. 2. Repeat runs compare normalized results. 3. Document ownership and demonstrate one meaningful custom data or strategy extension, with targeted tests. 4. Document Rust/Python usage and limitations.

#### Evidence

Runs 48985535086 and 49066291898; eight final tests passed.

#### Next milestone

MILESTONE-0004

### MILESTONE-0004 — M3 — Institutional parent-child order management

- **Status:** completed (CI run 50583021790; squash-merged at d777e191)
- **Outcome:** Xi-owned institutional parent lifecycle integrated with inherited child execution.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0003

#### Scope

Port applicable Xi Execution contracts, not old runtime; authoritative parent state, quantity conservation, cancel/replace, fill corrections/busts, idempotency, recovery.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [x] EC-001: Parent-child workflow through simulated gateway; invariant tests and replay; no double counting of inherited child state.

#### Evidence

Local validation 2026-12-20 passed and CI run 50583021790 passed (see MILESTONE-0004 and ADR-0002; docs/PARENT_EXECUTION.md).

#### Next milestone

MILESTONE-0006 (MILESTONE-0005 deferred)

### MILESTONE-0005 — M4 — Allocation, netting and coordination

- **Status:** deferred (user decision 2026-12-20: no current need for multi-account allocation or netting; revisit if one parent must trade for several accounts, strategies or clients)
- **Outcome:** Shared order coordination across accounts, strategies and clients.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0004

#### Scope

Allocation policies, deterministic rounding, netting, attribution, corrections, audit trail; extend existing execution state.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [ ] EC-001: Conservation and deterministic allocation across partial fills, corrections and replay.

#### Evidence

Pending implementation and acceptance.

#### Next milestone

MILESTONE-0006

### MILESTONE-0006 — M5 — Advanced execution algorithms

- **Status:** completed (CI run 51575164276; squash-merged at bc2eb424)
- **Outcome:** Usable institutional execution policies.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0004 (M4 deferred)

#### Scope

Reuse inherited algorithm hooks and the M3 parent ledger and child intents; pluggable child policy, repricing and a per-child decision record; deliver TWAP/VWAP/POV/adaptive scheduling only where absent or insufficient; configurable urgency and limits.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [x] EC-001: Deterministic simulation comparing algorithms, participation/scheduling and cancellation contracts.

#### Evidence

Local validation 2026-12-22 passed (MILESTONE-0006, ADR-0003, docs/PARENT_EXECUTION.md). CI run 51575164276 passed.

#### Next milestone

MILESTONE-0018 (MILESTONE-0007 deferred)

### MILESTONE-0018 — M5.1 — Reference strategy and look-ahead controls

- **Status:** completed (CI run 51580728749; squash-merged at 82a2e131)
- **Outcome:** A TQQQ/SQQQ Markov state rotation strategy runs through Xi parents with enforced look-ahead controls.
- **Why now:** Exercise the parent and policy work with a realistic strategy before extending execution further.
- **Depends on:** MILESTONE-0006

#### Scope

Rust strategy, sell-before-buy rotation, bar timestamp and quote freshness checks, synthetic test data. Details and rules in MILESTONE-0018.

#### Non-goals

No profitability claim; no live trading; no Python parent submission.

#### Exit criteria

- [x] EC-001: Deterministic rotation backtest with ledger, fills and positions in agreement.
- [x] EC-002: Look-ahead rules tested; removing each control fails a test.
- [x] EC-003: Xi parents submitted before the open wait for a quote from after it.
- [x] EC-004: Data assumptions and limitations documented.

#### Evidence

Local validation 2026-12-24 passed (MILESTONE-0018, docs/REFERENCE_STRATEGY.md). CI run 51580728749 passed.

#### Next milestone

MILESTONE-0008

### MILESTONE-0007 — M6 — Liquidity-aware smart order routing

- **Status:** deferred (user decision 2026-12-23: not needed immediately; revisit when a second venue is needed)
- **Outcome:** Multi-venue execution decisions.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0006

#### Scope

Reuse venue connectors and books; routing policy, fees, liquidity, availability, constraints and child lifecycle.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [ ] EC-001: Simulated multi-venue routing under partial fills, rejects, stale quotes and venue outages.

#### Evidence

Pending implementation and acceptance.

#### Next milestone

MILESTONE-0008

### MILESTONE-0008 — M7 — Execution analytics and TCA

- **Status:** verifying (local pass; CI confirmation and merge pending)
- **Outcome:** Measure and explain execution quality.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0018 (M6 deferred)

#### Scope

Parent/child attribution, arrival/VWAP benchmarks, implementation shortfall, fees, slippage, reporting APIs.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [x] EC-001: Reproducible calculations on known fixtures and execution reports.

#### Evidence

Local validation 2026-12-24 passed (MILESTONE-0008, docs/EXECUTION_ANALYTICS.md). CI run pending.

#### Next milestone

MILESTONE-0009

### MILESTONE-0009 — M8 — Market microstructure analytics

- **Status:** verifying (local pass; CI confirmation and merge pending)
- **Outcome:** Reusable order-flow and liquidity features for execution/research.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0008

#### Scope

Spread, depth, imbalance, trade flow, impact and time-bucket metrics; consume inherited market data.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [x] EC-001: Causal features, deterministic replay, known-value tests, execution/research example.

#### Evidence

Local validation 2026-12-24 passed (MILESTONE-0009, docs/MICROSTRUCTURE.md). CI run pending.

#### Next milestone

MILESTONE-0010

### MILESTONE-0010 — M9 — Quantitative research workflows

- **Status:** proposed
- **Outcome:** Practical research-to-backtest workflow.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0009

#### Scope

Parameterized experiments, data access, point-in-time features, result comparison, reproducible datasets; reuse simulation.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [ ] EC-001: Representative research experiment with temporal leakage protection and reproducible results.

#### Evidence

Pending implementation and acceptance.

#### Next milestone

MILESTONE-0011

### MILESTONE-0011 — M10 — Portfolio construction and optimization

- **Status:** proposed
- **Outcome:** Target portfolios and executable rebalancing.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0010

#### Scope

Constraints, objectives, target weights, turnover and cost controls; reuse existing portfolio accounting.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [ ] EC-001: Known optimization cases, constrained rebalance with execution integration.

#### Evidence

Pending implementation and acceptance.

#### Next milestone

MILESTONE-0012

### MILESTONE-0012 — M11 — Optional machine learning integration

- **Status:** proposed
- **Outcome:** Pluggable model training and inference.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0011

#### Scope

Optional trackers including MLflow, local/no tracker supported; model artifacts and time-aware evaluation.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [ ] EC-001: Reproducible example with no tracker and optional tracker adapter; no mandatory service.

#### Evidence

Pending implementation and acceptance.

#### Next milestone

MILESTONE-0013

### MILESTONE-0013 — M12 — Advanced risk policy and scenarios

- **Status:** proposed
- **Outcome:** Xi-specific cross-strategy/portfolio risk and scenarios.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0012

#### Scope

Reuse existing pre-trade checks; add aggregate exposures, scenarios, limits and kill controls; essential risk gates already required in earlier execution milestones.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [ ] EC-001: Limit enforcement, stress scenarios, fail-closed behavior and audited decisions.

#### Evidence

Pending implementation and acceptance.

#### Next milestone

MILESTONE-0014

### MILESTONE-0014 — M13 — Additional data sources and venue gateways

- **Status:** proposed
- **Outcome:** Fill concrete integration gaps.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0013

#### Scope

Existing adapters first; custom repository/feed/gateway contracts only as needed; historical/live parity and reconciliation.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [ ] EC-001: Representative custom data source and requested venue integration with mock/paper acceptance; no real orders required.

#### Evidence

Pending implementation and acceptance.

#### Next milestone

MILESTONE-0015

### MILESTONE-0015 — M14 — Standalone institutional execution service

- **Status:** proposed
- **Outcome:** External clients can use Xi EMS independently of strategy runtime.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0014

#### Scope

Versioned API, idempotent commands, subscriptions, authentication and recovery; keep network outside hot path.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [ ] EC-001: External client submits and observes simulated parent lifecycle; failure/reconnect tests.

#### Evidence

Pending implementation and acceptance.

#### Next milestone

MILESTONE-0016

### MILESTONE-0016 — M15 — GUI and operator workflows

- **Status:** proposed
- **Outcome:** Usable monitoring and operator control.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0015

#### Scope

Orders, allocations, executions, risk, TCA and research results; safe controls and audit.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [ ] EC-001: Operator completes representative paper workflow, including stop/cancel and status monitoring.

#### Evidence

Pending implementation and acceptance.

#### Next milestone

MILESTONE-0017

### MILESTONE-0017 — M16 — Performance, deployment and release acceptance

- **Status:** proposed
- **Outcome:** Measured production readiness for intended supported modes.
- **Why now:** Deliver differentiated functionality after required preceding capabilities; reuse inherited components.
- **Depends on:** MILESTONE-0016

#### Scope

Benchmarks, regression, recovery drills, deployment/platform packaging, LGPL distribution materials, safety review; no unmeasured latency claims.

#### Non-goals

No speculative rewrite of inherited functionality; no unrelated infrastructure expansion.

#### Exit criteria

- [ ] EC-001: Defined workloads and measured latency/throughput; supported platform smoke; recovery and release evidence; explicit live readiness decision.

#### Evidence

Pending implementation and acceptance.

#### Next milestone

none

## Deferred or conditional work

- Upstream upgrade automation only when a concrete upgrade is needed.
- Strategy portability: retain upstream-compatible APIs while vendor is present; deterministic conversion and behavioral parity tooling when meaningful API divergence requires it. No fake upstream package or automatic rewrite mandate.
- In-house replacements triggered by demonstrated functional, architectural, performance or maintenance needs, not a percentage target.
- Public distribution and comprehensive release validation in M16; essential safety and correctness remain within feature milestones.
