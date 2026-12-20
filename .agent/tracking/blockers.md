---
template: blocker-register
template_version: 2.0.0
template_digest: "dade8d1382774ff710499f9f5c756577fc697e9b57ea3a068bd5aae04a6ca62a"
project_owned: true
record_contract: blocker-register
record_schema_version: 1
status: current
---

# Blocker Register

| ID | Blocked work | Cause | Owner | Unblock condition | Next check | Status |
|---|---|---|---|---|---|---|
| BLOCKER-0001 | EC-004 | Missing registry crates; DNS unavailable | development environment | Complete Cargo cache/vendor or network | next session | resolved (M0 accepted; native build and tests pass) |
| BLOCKER-0002 | EC-005 | uv 0.10.0 below >=0.13,<0.14; no compiled extension | development environment | Compatible uv and locked native/Python build dependencies | next session | resolved (M0 accepted; native build and tests pass) |
