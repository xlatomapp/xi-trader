# 2026-12-24 — M8 market microstructure

The user chose M8 before real-data work, because execution algorithms and strategies can both use it. Implemented on `m8/microstructure`, on top of M7: `xi_engine::microstructure`, signals in `PolicyView`, the `pressure` policy, `xi_strategies::pressure` and a research example.

- A managed book subscription sees only later updates, so a policy has no book signal until the feed sends a snapshot.
- Validation results and mutation checks are in MILESTONE-0009.
- Build caution: a second copy of the workspace sharing `xi/target` can leave a stale library that Cargo reuses. The first full validation failed that way; it passed after a forced rebuild of the Xi crates.
