---
template: next-step
template_version: 3.0.0
template_digest: "b88835ce70ef09490ad55db0e910dc05ff721384d6ccad8d45eafedd7654aaf5"
project_owned: true
record_contract: next-step
record_schema_version: 1
id: NEXT-0009
status: active
milestone_id: MILESTONE-0009
advances_exit_criteria: [EC-001]
---

# Next Deterministic Step

M5.1 is squash-merged at 82a2e131. M7 (MILESTONE-0008) passes locally on
`m7/execution-analytics`. Next: confirm its CI run, record it, and with the user's approval
squash merge it. M8 (MILESTONE-0009) passes locally on `m8/microstructure`, on top of M7:
confirm its CI run, then rebase and squash merge it the same way after M7.
