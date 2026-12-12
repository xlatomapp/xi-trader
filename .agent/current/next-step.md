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
3. Keep all implementation commits on the milestone branch. Do not merge at iteration boundaries. Open and squash merge only when the milestone implementation scope is complete; full CI runs after the milestone merge or manual dispatch. Inspect exact commit SHA and failure logs on continuation.
4. Run deterministic backtest and compare results to inherited expectations.
5. Consolidated tools.toml and removed inherited engineering catalog; local focused checks passed. Complete remaining retained-tooling and documentation audit (EC-007); reconcile catalog metadata readers/writers, plugin ABI, remaining adapter callers, and documentation against the inventory from run 48914407645. Follow docs/XI_IDENTITY_COMPATIBILITY.md; do not delete functional tests or protocol compatibility.
6. Record evidence and update criteria after CI succeeds. Failed validation blocks verified milestone acceptance and release. Corrections stay on the milestone branch until a coherent milestone-completion batch is ready.

## Lightweight audit

Use `.github/workflows/xi-namespace-audit.yml` manually with strict mode enabled against the milestone branch. It performs standard-library checks only, with no Rust compilation or project dependency installation. Retrieve namespace-evidence artifacts and exact commit SHA before further cleanup. New workflow dispatch requires the workflow to exist on the default branch; do not merge an incomplete milestone merely to register it. Until registered, use local static checks or an explicitly approved alternative. The connector currently exposes run inspection but not workflow dispatch. Full CI policy remains unchanged.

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
