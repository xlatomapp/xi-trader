# M0 Iteration 2 — baseline cleanup

User requested that obsolete upstream-only materials be removed before M0 acceptance. This is part of M0, not a separate feature milestone. Original source provenance and LGPL notices remain. The original upload is the historical reference, rather than retaining redundant source copies in this distribution.

Removed: v2 migration guide, upstream release history, upstream CLA and AI policy, duplicate upstream reference directory (including inactive workflows and logos), upstream release publishing/recovery scripts and corresponding script-test invocations. See `validation/m0-cleanup-removed.json` for exact paths. Replaced misleading upstream installation, release and security instructions with source-only Xi instructions. No Xi distribution endpoint is claimed. The CLI installer now builds from local source. Docker notebook base no longer defaults to upstream image/digest. Existing domain behavior is untouched.

Retained: all crates, Python sources and inherited engine tests, data fixtures, examples, dependency locks, licenses and external venue protocol identifiers. The upstream engineering sync lock, pre-commit fragments and sync/render scripts are removed; the shared pinned tool catalog remains for actual build/security tooling. Its legacy path is not a runtime dependency. The inherited runtime security design is retained. Actual catalog migration support and venue migration fixtures are not obsolete project migration documentation.

Validation: original source lock/feature/fixture equivalence and syntax pass, stable Rust formatting check passes (nightly formatting settings are ignored by stable). Cargo check and test still fail at dependency resolution (missing ahash); uv sync fails at required version mismatch. No executable trading tests ran. See `validation/m0-iteration2-*.log`.

Remaining EC-007 work: review remaining inherited developer tooling, benchmark and integration instructions, deployment defaults, package metadata, and upstream-specific external publishing references. Keep required build/test dependencies. Do not weaken executable acceptance gates. EC-004 and EC-005 remain blocked by dependency availability. No live or internal testing readiness.

Run `python scripts/validate-xi-cleanup.py /path/to/xi-trading-m0-iteration1.zip` to verify protected files, symlinks and removed paths.
