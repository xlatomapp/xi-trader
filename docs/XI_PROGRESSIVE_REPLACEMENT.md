# Progressive replacement of inherited components

NautilusTrader is the initial pinned, locally vendored foundation, not a permanent architectural constraint. Retain working inherited components unless a concrete functional, architectural, performance or maintenance requirement justifies replacement. Prefer re-exports, extension traits and composition before patches or rewrites. Keep required vendor changes explicit and reproducible.

Xi-owned feature milestones should define stable contracts at meaningful substitution boundaries, especially repositories, feeds, clocks, execution gateways, persistence and risk. Use dependency injection and static dispatch in hot paths; avoid gratuitous wrappers, allocations and conversions. Re-exports deliberately expose upstream type identity and therefore carry API coupling; introduce Xi-owned types or contracts selectively when independent evolution is required, with explicit compatibility and migration decisions.

Replacement requires shared behavioral contract tests, deterministic replay, accounting invariants where applicable, performance comparisons and a deliberate cutover plan. Avoid duplicate authoritative engines. No target percentage of in-house code, fixed replacement order or automatic rewrite mandate. Prioritize differentiated functionality and evidence of need.

This is a future architectural policy, not additional M0 implementation scope. M0 establishes the verified vendored foundation. Preserve the milestone-only squash merge policy and existing strategy portability roadmap.
