---
template: next-step
template_version: 3.0.0
template_digest: "b88835ce70ef09490ad55db0e910dc05ff721384d6ccad8d45eafedd7654aaf5"
project_owned: true
record_contract: next-step
record_schema_version: 1
id: NEXT-0006
status: active
milestone_id: MILESTONE-0006
advances_exit_criteria: [EC-001]
---

# Next Deterministic Step

M5 (MILESTONE-0006) passes locally on `m5/execution-policies`. Next: with the user's
approval, commit and push so `.github/m5-acceptance.json` triggers the M5 CI job; on a
passing run record its ID in MILESTONE-0006 and squash merge into `main`. Then M5.1
(MILESTONE-0018), the reference strategy and look-ahead controls. M6 is deferred.
