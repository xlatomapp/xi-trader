---
template: milestone-plan
template_version: 2.0.0
template_digest: "737b1e57a6469c8843d3ed28294d21fe5a61750b2222084a7eaac19644fa392f"
project_owned: true
record_contract: milestone-plan
record_schema_version: 1
id: MILESTONE-0001
status: active
---

# Milestone: M0 — Source migration and validated baseline

## Intended outcome

Independent Xi interfaces over an exact locally vendored reference engine.

## Why this milestone matters

M0 remains the highest-priority unfinished milestone. The full-source rename is superseded by the user's vendor integration decision.

## Scope

Pinned source retention, separate Xi Rust and Python facades, original licensing, reproducible builds, functional independence and executable validation.

## Non-goals

Cosmetic rebranding, new trading behavior, public release, strategy migration tooling.

## Deliverables

Verified vendor tree, Xi facade workspace, source archive, provenance, explicit patch policy and executable acceptance evidence.

## Dependencies

Pinned local source and compatible toolchain and locked third-party dependencies.

## Risks

Workspace feature unification, dependency lock resolution, Python native class identity and wheel distribution, binary licensing and upstream snapshot retrieval. No duplicate active engine.

## Ordered implementation sequence

1. Verify exact source and stage vendor plus facade.
2. Validate graph and lockfiles; replace superseded root.
3. Compile and test inherited native engine and Xi facade.
4. Build local native wheel; test Python facade and deterministic backtest.
5. Verify packaging, source replacement and acceptance before squash merge.

## Exit criteria

- [x] EC-001: Local and remote vendored tree matches supplied snapshot including modes, licensing and provenance.
- [ ] EC-002: Separate Xi public interfaces and buildable local dependency graph.
- [x] EC-003: Locked dependency resolution and static acceptance.
- [ ] EC-004: Original Rust and Xi tests pass.
- [ ] EC-005: Local native Python wheel, facade tests and deterministic simulation pass.
- [ ] EC-006: Offline source retention, patch/update procedure and source archive validated.
- [ ] EC-007: Superseded active engine removed; functional independence and licensing packaging acceptance.

## Evidence

Local prototype verifies 5,895 source entries and passes TOML/Python syntax and three negative-path checks. Remote import passed: run 48949257751, commit 204db6d, 5,895 exact staged file entries. Graph resolution passed: run 48950919341. Lock acceptance run 48957925576 retained 163 registry records, zero additions and 12 local engine crates; lock commit 7ae2383. Native Xi facade test command passed in run 48963309162 (38.88s Cargo test profile). Full original suite and Python execution pending. See docs/XI_VENDORED_FOUNDATION.md. Earlier rename evidence is historical, not current acceptance.

## Implementation progress estimate

Rebaselined after architecture change: 2/7 revised acceptance criteria verified; do not carry over prior percentages. Source graph, locked resolution and native facade compilation verified; full inherited suite and Python integration remain unverified. Candidate staging utility and eight regression tests implemented; execution pending.

## Remaining work

Complete revised criteria; no merge until milestone completion.

## Next milestone

MILESTONE-0002
