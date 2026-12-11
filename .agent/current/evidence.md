---
template: evidence-manifest
template_version: 1.0.0
template_digest: "2787d570257f4ffbf8add20f62aa21227a4aea1a6723583e8928b5e71e09f79b"
project_owned: true
record_contract: evidence-manifest
record_schema_version: 1
status: incomplete
task_id: TASK-0001
---

# Evidence Manifest

## Task

TASK-0001 — Baseline migration.

## Acceptance evidence

| Criterion ID | Status | Evidence |
|---|---|---|
| AC-001 | pass | upstream/PROVENANCE.json; static-migration.log |
| AC-002 | pass | validation/static-migration.log |
| AC-003 | fail | validation/cargo-check.log and cargo-test.log |
| AC-004 | fail | validation/python-build.log and python-test-collection.log |
| AC-005 | not-run | partial cleanup evidence: validation/m0-iteration2-cleanup.log; final audit pending |

## Quality gate evidence

| Gate | Status | Command or artefact | Result |
|---|---|---|---|
| Manifest and dependency graph | pass | validation/static-migration.log | 51 packages, 906 lock records |
| Syntax | pass | validation/m0-iteration2-static.log | post-cleanup syntax and graph |
| Removed paths and protected tree | pass | validation/m0-iteration2-cleanup.log | protected source and tests unchanged |
| Fixtures and license | pass | validation/static-migration.log | 1363 fixtures and license unchanged |
| Compilation | fail | validation/cargo-check.log | exit 101 |
| Native tests | fail | validation/cargo-test.log | exit 101 |
| Python build | fail | validation/python-build.log | exit 2 |
| Python test collection | fail | validation/python-test-collection.log | exit 4 |

## Checks not run

- Executable trading and full feature/platform tests, blocked by dependency prerequisites.

## Waivers

- None.

## Residual risk

- Native and Python runtime behavior unvalidated.
