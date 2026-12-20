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

M3 (MILESTONE-0004) exit criterion passes locally on `m3/parent-execution`
(`bash scripts/validate-xi-baseline.bash`, 2026-12-20). Next: with the user's approval,
push the branch so `.github/m3-acceptance.json` triggers the M3 CI engine job; on a
passing run record the run ID in MILESTONE-0004, mark it completed and squash merge.
Then start M4 per roadmap.
