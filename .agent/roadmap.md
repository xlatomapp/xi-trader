---
template: roadmap
template_version: 2.0.0
template_digest: "938b804e31855ad2d8e66c8a04f659b8750c6c3dbe1480242264f7cc5c1732ba"
project_owned: true
record_contract: roadmap
record_schema_version: 1
status: current
current_milestone: MILESTONE-0001
---

# Project Roadmap

## Product outcome

An independent Rust-native, Python-friendly full-stack quantitative trading and execution platform, derived from the user-supplied upstream snapshot.

## Ordering principles

1. Validate M0 before changing trading behavior.
2. Preserve existing Xi Execution business contracts and reuse inherited infrastructure.
3. Keep optional infrastructure optional; focus on user-facing execution and research capabilities.

## Milestones


### MILESTONE-0001 — M0 — Source migration and validated baseline

- **Status:** active
- **Outcome:** Establish independent, buildable and tested Xi baseline.
- **Why now:** Required before any feature work.
- **Depends on:** none

#### Scope

- Establish independent, buildable and tested Xi baseline.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [x] EC-001: Uploaded source provenance and license preserved.
- [x] EC-002: Independent Rust/Python/CLI namespaces and source tree established.
- [x] EC-003: Static manifest, feature, lock and syntax gates pass.
- [ ] EC-004: Rust workspace compilation and executable native test gates pass.
- [ ] EC-005: Python native extension build, tests and deterministic backtest pass.
- [x] EC-006: Verified source archive and continuation records delivered.
- [ ] EC-007: Upstream-only migration, branding, documentation and publication tooling removed; retained build/test dependencies audited.

#### Evidence

- EC-001: docs/XI_BASELINE_MIGRATION.md; validation logs and archive
- EC-002: docs/XI_BASELINE_MIGRATION.md; validation logs and archive
- EC-003: docs/XI_BASELINE_MIGRATION.md; validation logs and archive
- EC-004: not available
- EC-005: not available
- EC-006: docs/XI_BASELINE_MIGRATION.md; validation logs and archive

- EC-007: partial; docs/XI_M0_CLEANUP.md and validation/m0-cleanup-removed.json.

#### Next milestone

MILESTONE-0002


### MILESTONE-0002 — M1 — Build and packaging integration

- **Status:** proposed
- **Outcome:** Reproducible Rust/Python packages and Xi-owned CI.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0001

#### Scope

- Reproducible Rust/Python packages and Xi-owned CI.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Reproducible Rust/Python packages and Xi-owned CI..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0003


### MILESTONE-0003 — M2 — Architecture and scope review

- **Status:** proposed
- **Outcome:** Identify authoritative ownership boundaries and remove redundant infrastructure.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0002

#### Scope

- Identify authoritative ownership boundaries and remove redundant infrastructure.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Identify authoritative ownership boundaries and remove redundant infrastructure..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0004


### MILESTONE-0004 — M3 — Parent order management

- **Status:** proposed
- **Outcome:** Migrate Xi parent lifecycle and quantity conservation contracts.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0003

#### Scope

- Migrate Xi parent lifecycle and quantity conservation contracts.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Migrate Xi parent lifecycle and quantity conservation contracts..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0005


### MILESTONE-0005 — M4 — Allocations, netting and coordination

- **Status:** proposed
- **Outcome:** Implement deterministic shared-order accounting.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0004

#### Scope

- Implement deterministic shared-order accounting.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Implement deterministic shared-order accounting..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0006


### MILESTONE-0006 — M5 — Advanced execution algorithms

- **Status:** proposed
- **Outcome:** VWAP, POV, adaptive execution and extensibility.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0005

#### Scope

- VWAP, POV, adaptive execution and extensibility.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: VWAP, POV, adaptive execution and extensibility..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0007


### MILESTONE-0007 — M6 — Smart order routing

- **Status:** proposed
- **Outcome:** Venue selection and liquidity-aware routing.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0006

#### Scope

- Venue selection and liquidity-aware routing.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Venue selection and liquidity-aware routing..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0008


### MILESTONE-0008 — M7 — Execution analytics and TCA

- **Status:** proposed
- **Outcome:** Execution quality and cost measurements.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0007

#### Scope

- Execution quality and cost measurements.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Execution quality and cost measurements..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0009


### MILESTONE-0009 — M8 — Market microstructure

- **Status:** proposed
- **Outcome:** Reusable liquidity and order-flow analytics.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0008

#### Scope

- Reusable liquidity and order-flow analytics.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Reusable liquidity and order-flow analytics..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0010


### MILESTONE-0010 — M9 — Quantitative research

- **Status:** proposed
- **Outcome:** Reusable data and research interfaces.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0009

#### Scope

- Reusable data and research interfaces.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Reusable data and research interfaces..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0011


### MILESTONE-0011 — M10 — Portfolio optimization

- **Status:** proposed
- **Outcome:** Portfolio constraints and construction.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0010

#### Scope

- Portfolio constraints and construction.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Portfolio constraints and construction..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0012


### MILESTONE-0012 — M11 — Machine learning

- **Status:** proposed
- **Outcome:** Optional model and tracker interfaces.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0011

#### Scope

- Optional model and tracker interfaces.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Optional model and tracker interfaces..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0013


### MILESTONE-0013 — M12 — Advanced risk

- **Status:** proposed
- **Outcome:** Risk policy and scenarios.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0012

#### Scope

- Risk policy and scenarios.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Risk policy and scenarios..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0014


### MILESTONE-0014 — M13 — Data sources and gateways

- **Status:** proposed
- **Outcome:** Custom repositories and venue integrations.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0013

#### Scope

- Custom repositories and venue integrations.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Custom repositories and venue integrations..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0015


### MILESTONE-0015 — M14 — Standalone execution service

- **Status:** proposed
- **Outcome:** EMS interface for external systems.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0014

#### Scope

- EMS interface for external systems.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: EMS interface for external systems..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0016


### MILESTONE-0016 — M15 — GUI and operations

- **Status:** proposed
- **Outcome:** Monitoring and operator controls.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0015

#### Scope

- Monitoring and operator controls.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Monitoring and operator controls..

#### Evidence

- EC-001: not available

#### Next milestone

MILESTONE-0017


### MILESTONE-0017 — M16 — Performance and release acceptance

- **Status:** proposed
- **Outcome:** Measured correctness, performance and packaging readiness.
- **Why now:** Proposed sequence; finalize after baseline acceptance.
- **Depends on:** MILESTONE-0016

#### Scope

- Measured correctness, performance and packaging readiness.

#### Non-goals

- Unrelated feature work or live trading before acceptance.

#### Exit criteria

- [ ] EC-001: Measured correctness, performance and packaging readiness..

#### Evidence

- EC-001: not available

#### Next milestone

none


## Deferred work

- All new trading features — await M0 acceptance.
- Live deployment and distribution — await appropriate safety, license and release reviews.
