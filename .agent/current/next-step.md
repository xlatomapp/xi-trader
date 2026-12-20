---
template: next-step
template_version: 3.0.0
template_digest: "b88835ce70ef09490ad55db0e910dc05ff721384d6ccad8d45eafedd7654aaf5"
project_owned: true
record_contract: next-step
record_schema_version: 1
id: NEXT-0004
status: active
milestone_id: MILESTONE-0004
advances_exit_criteria: [EC-001]
---

# Next Deterministic Step

M3 accepted: CI run 50583021790 passed on commit 0899320c. Next: with the user's approval,
squash merge `m3/parent-execution` into `main` and push `main`. Then start M5
(MILESTONE-0006, advanced execution algorithms) on a new branch; M4 is deferred by user
decision. M5 begins with a pluggable child policy over the M3 parent ledger, repricing
and a per-child decision record, then scheduling policies (TWAP/VWAP/POV/adaptive)
compared in deterministic simulation.
