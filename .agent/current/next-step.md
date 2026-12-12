---
template: next-step
template_version: 3.0.0
template_digest: "b88835ce70ef09490ad55db0e910dc05ff721384d6ccad8d45eafedd7654aaf5"
project_owned: true
record_contract: next-step
record_schema_version: 1
id: NEXT-0001
status: active
milestone_id: MILESTONE-0001
advances_exit_criteria: [EC-004, EC-005, EC-007]
---

# Next Deterministic Step

## Objective

Run the complete native and Python build/test gates against the migrated baseline on GitHub Actions; complete the Xi Trader rename without breaking persisted identity or venue contracts.

## Why this is next

EC-004, EC-005 and EC-007 are the remaining M0 exit criteria; no higher-priority work exists. All feature milestones depend on M0.

## Preconditions

- Complete locked Rust/Python dependencies available, compatible uv and maturin installed.
- No live venue credentials.

## Inputs

- docs/XI_BASELINE_MIGRATION.md
- upstream/PROVENANCE.json
- scripts/validate-xi-baseline.bash
- validation/ logs

## Ordered actions

1. Verify GetDone composition and prerequisite versions. Namespace migration run 48900350982 passed (3221 changed files); confirm resulting source and remaining naming audit. Native validation uses process-isolated nextest, not shared-process cargo test.
2. Resolve locked dependencies without changing versions or disabling tests.
3. Batch implementation commits on a branch, perform available static checks, open a PR and squash merge without waiting for full CI. Full CI runs on pushes to main or manual dispatch. On continuation inspect the exact merged SHA and failed job logs.
4. Run deterministic backtest and compare results to inherited expectations.
5. Complete retained-tooling and documentation audit (EC-007); do not delete functional tests or protocol compatibility.
6. Record evidence and update criteria after main CI succeeds. Failed main CI requires corrective branch work; it blocks milestone acceptance and release, not ordinary squash merges.

## Expected outputs

- Actual compile and test logs, deterministic simulation evidence, source archive.

## Acceptance criteria

- [ ] NS-001: Cargo build and native tests pass.
- [ ] NS-002: Python extension builds and inherited tests pass.
- [ ] NS-003: Deterministic simulation passes.
- [ ] NS-004: Upstream-only cleanup audit passes.

## Validation

```bash
getdone-lock --project-root .
bash scripts/validate-xi-baseline.bash
```

## Stop conditions

- Failed CI gates block milestone acceptance and release. Never run with live credentials; investigate failed accounting tests before acceptance.

## Out of scope

- New execution functionality, live trading, public releases.
