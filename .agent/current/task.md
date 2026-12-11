---
template: current-task
template_version: 2.0.0
template_digest: "179af91e65608fbfd07b28126ed729856e6524410956892a698b3f40e902e695"
project_owned: true
record_contract: current-task
record_schema_version: 1
id: TASK-0001
status: blocked
milestone_id: MILESTONE-0001
---

# Current Task

## Objective

Complete M0 baseline migration and prove the renamed source compiles and tests pass.

## Current behaviour

Names and static checks migrated; actual builds blocked by missing dependencies and incompatible uv.

## Desired behaviour

Renamed source compiles; all inherited test gates and deterministic simulation pass.

## Scope

- Native and Python identity, compile and test validation.

## Out of scope

- New features, live execution, publication.

## Dependencies

- Rust registry cache or network, uv >=0.13,<0.14 and locked build/test dependencies.

## Risks

- Runtime rename defects remain unverified. Do not waive gates.

## Acceptance criteria

- [x] AC-001: Source provenance, license and namespace checks pass.
- [x] AC-002: Static migration gate passes.
- [ ] AC-003: Native build and tests pass.
- [ ] AC-004: Python build, tests and deterministic backtest pass.

- [ ] AC-005: Upstream-only cleanup and retained tooling audit pass.

## Validation

```bash
bash scripts/validate-xi-baseline.bash
```
