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

Validate independent Xi integration over the exact pinned local vendor. Full-source rebranding is superseded.

## Why this is next

M0 remains highest priority. Vendor import verified by run 48949257751 and commit 204db6d. All other revised criteria remain open.

## Preconditions

- Preserve vendor contents and original license; changes only as documented patches.
- No live credentials or intermediate merge.

## Inputs

- docs/XI_VENDORED_FOUNDATION.md
- scripts/bootstrap-vendor.py
- xi/Cargo.toml
- vendor/nautilus/Cargo.lock

## Ordered actions

1. Inspect graph validation run triggered by d2af4769ac230a7101a4e4a4862cac7207d4de44.
2. Correct workspace resolution, preserve original dependency versions where feasible, commit validated Xi lockfile.
3. Validate native facade compilation and type identity; test original engine.
4. Build original native Python wheel from local vendor; validate facade imports and identity without registry fallback.
5. Remove superseded root implementation, configure final workspace and milestone CI; retain history on m0/identity-completion.
6. Validate deterministic simulation, source replacement and licensing materials; only squash merge when M0 acceptance complete.

## Expected outputs

Pinned source evidence, resolved local graph, executable tests, local wheel, deterministic simulation and release-independent source retention.

## Acceptance criteria

- [x] NS-001: Exact vendor import verified.
- [ ] NS-002: Local dependency graph and lock validated.
- [ ] NS-003: Rust and Python executable checks pass.
- [ ] NS-004: Superseded active engine removed and functional independence verified.

## Validation

Use read-only vendor validation workflow via explicit request file. Full baseline CI remains reserved for milestone acceptance or main merge.

## Stop conditions

Fail closed on source mismatch, registry fallback for reference engine, graph errors or failed tests.

## Out of scope

Cosmetic renames, new trading features, strategy migration tooling and public distribution.
