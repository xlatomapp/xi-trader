# M0 — Xi Trading baseline migration (2026-12-11)

## Source and decision

The user provided a GitHub ZIP labelled `develop`, whose ZIP comment is `163e3df71ddc28b79b516b57b68e852bf09eb025`. The exact archive SHA-256, source versions and crate map are in `upstream/PROVENANCE.json`. The remote master revision was not verified. This iteration uses the supplied bytes, not a different upstream release. We retain the upstream LGPL-3.0 license, copyright notices and original policy documents. The root Rust facade is `xi-trader` to avoid collision with the `xi-trading` algorithm crate; the Python distribution is `xi-trading` and native module `xi_trading._libxi`. The workspace contains 51 packages, 49 renamed local crates and 2 retained upstream stub-generation packages; the provenance map includes an additional independently built package. No engine feature was intentionally added or removed.

Iteration 1 archived upstream GitHub workflows and pre-commit configuration; Iteration 2 removed those copies. The original uploaded snapshot retains the historical reference. No repository has been pushed or published. Original upstream logos are not active branding. External vendor IDs, historical storage/fixture paths and links were preserved where applicable. Before any real trading, audit partner-specific broker/referral/fee identifiers, credential handling and venue terms; no live trading readiness is claimed. Inherited docs, historical benchmarks, release scripts, native ABI/plugin compatibility and operational automation require additional review. Existing Xi Execution M3 Iteration 12 remains a separate migration reference; its tests have not been integrated.

## Actual evidence

| Gate | Result | Evidence |
|---|---|---|
| Original Cargo manifest graph | Pass (no-deps only) | `validation/upstream-metadata.json` |
| Renamed Cargo manifest graph | Pass (no-deps only) | `validation/migrated-metadata.json` |
| Static graph/feature comparison | Pass: 51 packages | `validation/static-migration.log` |
| Cargo lockfile | Pass: all 906 package records equivalent after name mapping, third-party checksums intact | same |
| Python/stub and TOML syntax | Pass: 500 Python/stub files, 77 TOML files | same |
| Original license and data fixtures | Pass: license and 1,363 data files byte-identical | same |
| Rust formatting | Format application succeeded; stable toolchain warns about nightly-only rules; final standalone check evidence may be incomplete | `validation/rustfmt-apply.log`, `validation/rustfmt-check.log` |
| Cargo check/build/test | Blocked before compilation (exit 101: missing `ahash`) | `validation/cargo-{check,build,test}.log` |
| Python dependency sync and native build | Blocked (exit 2: installed uv 0.10.0 below required >=0.13,<0.14) | `validation/python-sync.log`, `validation/python-build.log` |
| Python test collection | Blocked (exit 4: `xi_trading._libxi` not built) | `validation/python-test-collection.log` |
| Backtest and live workflows | Not executed | native build required |

Toolchain available: Rust/Cargo 1.100.1 and Python 3.13.5. Missing registry cache and inability to resolve `index.crates.io` affected the unmodified upstream source as well. No trading test is reported as passed. Do not lower the upstream requirements, remove optional functionality, or change dependency versions to hide these environmental failures. The offline static validator is a check of the migration, not a guarantee that the Rust engine compiles or the trading system works.

## Next deterministic step

Provide an internet-enabled development environment or an offline Cargo vendor directory/cache with the complete locked dependency graph, compatible uv, maturin and pinned Python test dependencies. Run `bash scripts/validate-xi-baseline.bash` and repair any actual rename-related errors without weakening tests. Then validate a deterministic simulated order/backtest with identical expected outcomes and perform the inherited feature/platform CI matrix. Review dormant upstream publication and operational scripts before enabling Xi-specific automation. M0 stays active until all acceptance gates pass.
