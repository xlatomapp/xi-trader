---
template: milestone-plan
template_version: 2.0.0
template_digest: "737b1e57a6469c8843d3ed28294d21fe5a61750b2222084a7eaac19644fa392f"
project_owned: true
record_contract: milestone-plan
record_schema_version: 1
id: MILESTONE-0001
status: active
---

# Milestone: M0 — Source migration and validated baseline

## Intended outcome

An independently named, buildable and test-validated source baseline.

## Why this milestone matters

All future development depends on verified inherited behavior. No higher-priority unfinished work precedes M0.

## Scope

- Source acquisition, provenance, renaming, static and executable verification, packaging.

## Non-goals

- New trading behavior, live execution and publishing.

## Deliverables

- Xi source archive, migration report, evidence and GetDone records.

## Dependencies

- Complete locked Cargo registry and compatible uv/maturin/Python environment.

## Risks

- Renaming effects may remain after static validation; resolve via unchanged inherited tests.

## Ordered implementation sequence

1. Preserve source and rename.
2. Verify static graph, syntax and licensing.
3. Compile and run Rust/Python tests and deterministic backtest.
4. Package and verify acceptance.

## Exit criteria

- [x] EC-001: Uploaded source provenance and license preserved.
- [x] EC-002: Independent Rust/Python/CLI namespaces and source tree established.
- [x] EC-003: Static manifest, feature, lock and syntax gates pass.
- [ ] EC-004: Rust workspace compilation and executable native test gates pass.
- [ ] EC-005: Python native extension build, tests and deterministic backtest pass.
- [x] EC-006: Verified source archive and continuation records delivered.
- [ ] EC-007: Upstream-only migration, branding, documentation and publication tooling removed; retained build/test dependencies audited.

## Evidence

- EC-001, EC-002, EC-003, EC-006: docs/XI_BASELINE_MIGRATION.md and validation logs.
- EC-004, EC-005: blocked, see cargo and Python build logs.

- EC-007: partial; docs/XI_M0_CLEANUP.md and validation/m0-cleanup-removed.json.

## Implementation progress estimate

Weighted engineering estimate (not acceptance evidence): EC-001 100% × 10%; EC-002 95% × 20%; EC-003 95% × 10%; EC-004 55% × 20%; EC-005 25% × 15%; EC-006 100% × 10%; EC-007 98% × 15%. Total 77.95%, rounded to 78%. Verified exit criteria remain 4/7. Local tool catalog and resolver tests passed (36 general pins, 10 Cargo pins, 4 rejection checks); matching committed blob hashes verified. Strict repository-wide namespace audit, current branch compilation and executable baseline validation remain pending. Cleanup estimate is subjective pending fresh inventory.

## Remaining work

- EC-004, EC-005 and EC-007.

## Next milestone

MILESTONE-0002
