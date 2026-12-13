# MILESTONE-0003 — M2 executable strategy workflow and extension boundaries

Status: active

## Priority

M0 and M1 are complete; M2 is the highest-priority unfinished milestone. Deliver a runnable trading/research workflow rather than an abstract architecture redesign.

## Scope

Use pinned local engine and Xi public interfaces. Provide representative historical strategy, local fixture, backtest runner, normalized results, deterministic repeatability check and one meaningful extension example. Document supported Rust and Python interfaces and component ownership. Reuse existing engine, order types, clocks, buses, cache, persistence, risk and adapters. Introduce new Xi contracts only when required by the demonstrated workflow.

## Exit criteria

- [x] EC-001: Representative Python strategy and backtest run using local data through Xi APIs.
- [ ] EC-002: Repeat executions agree on normalized orders, fills, positions and PnL; essential risk and accounting behavior preserved.
- [x] EC-003: One concrete custom data or strategy extension demonstrated with targeted tests; ownership and substitution boundaries documented.
- [ ] EC-004: Usable documentation of Rust and Python interfaces and limitations; milestone acceptance and squash merge.

## Non-goals

Reimplement inherited runtime or build speculative generic ports, public distribution, live trading, broad performance certification.

## Next

M3 institutional parent-child execution. Reuse applicable Xi Execution business contracts with inherited child-order execution; validate source materials before porting.

## Evidence

Run 48985535086 passed all seven tests and native round trip. CSV and memory sources yielded identical economic outcomes. Buy 1000 at 1.10002; sell 1000 at 1.10100; final flat, realized 0.98 USD. Documentation: docs/STRATEGY_WORKFLOW.md. Essential negative risk case remains pending before EC-002 and final acceptance.
