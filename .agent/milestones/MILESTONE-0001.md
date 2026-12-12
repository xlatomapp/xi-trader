---
template: milestone-plan
template_version: 2.0.0
template_digest: "737b1e57a6469c8843d3ed28294d21fe5a61750b2222084a7eaac19644fa392f"
project_owned: true
record_contract: milestone-plan
record_schema_version: 1
id: MILESTONE-0001
status: completed
---

# Milestone: M0 — Verified vendored foundation

## Intended outcome

Clean independent Xi workspace over the exact pinned original engine.

## Why this milestone matters

User approved streamlined M0 to enable feature delivery.

## Scope

Original source retention, working Rust/Python facades, clean active workspace.

## Non-goals

Upstream recertification, advanced packaging, upgrade automation, performance benchmarks.

## Deliverables

Local vendor tree, Xi crates and Python package in xi/, lockfile, smoke CI.

## Dependencies

Pinned toolchain and third-party dependencies.

## Risks

Full inherited regression and distribution compliance deferred; not a live-trading release.

## Ordered implementation sequence

Preserve vendor; promote facades; smoke test.

## Exit criteria

- [x] EC-001: Exact pinned local original source retained.
- [x] EC-002: Rust and Python facades build and pass identity smoke tests.
- [x] EC-003: Clean separate workspace, obsolete rebranding removed, CI corrected.

## Evidence

Source import 48949257751; lock 48957925576; Rust 48963309162; Python 48963812440; clean-tree verification and push passed in run 48981180412, commit 5e3d748. CI cleanup completed through commit 9dd7f54.

## Remaining work

M1 packaging; M2 extension contracts; full regression and performance validation at appropriate milestone boundaries; upstream upgrade automation when needed.

## Next milestone

MILESTONE-0002
