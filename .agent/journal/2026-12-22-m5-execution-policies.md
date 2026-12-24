# 2026-12-22 — M5 execution policies

Implemented MILESTONE-0006 on `m5/execution-policies` (ADR-0003): `policy.rs`, the policy-driven `parent_algorithm.rs`, `Parent::reject_cancel`, and `tests/execution_policies.rs`. The M3 end-to-end tests pass unmodified.

- Found and fixed an M3 defect: a refused cancel stranded the parent in draining.
- Envelopes must now use the instrument's size precision, and unknown `xi_` parameters are denied.
- Validation results and mutation checks are in MILESTONE-0006. Nothing committed or pushed at the time of writing.
