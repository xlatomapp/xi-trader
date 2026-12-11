---
template: invariant-register
template_version: 1.0.0
template_digest: "a3082d617e3b1ed122a5785f4244c7576a4f2ee7b5b690c225620ab0e0513245"
project_owned: true
record_contract: invariant-register
record_schema_version: 1
status: current
---

# System Invariants

## Invariants

| ID | Invariant | Scope | Enforcement | Review trigger | Status |
|---|---|---|---|---|---|
| INV-0001 | Retain source provenance and LGPL licensing | entire repository | static migration gate and notice review | distribution or source update | active |
| INV-0002 | No runtime acceptance without actual compilation and tests | M0 and future milestones | full baseline gate | code or dependency changes | active |
| INV-0003 | Preserve exact financial quantities and existing accounting contracts | domain and execution | inherited and Xi behavioral tests | domain changes | active |
| INV-0004 | Do not run live trading or publish during M0 | operations | no credentials and inactive upstream workflows | deployment | active |
