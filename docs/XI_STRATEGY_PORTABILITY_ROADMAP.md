# Strategy portability — future roadmap

Status: planned, not M0 scope. Schedule after the inherited baseline is validated,
during packaging and architecture planning (M1/M2 or a later dedicated milestone).

Goal: existing strategies from NautilusTrader should require as little source
change as practical, without making Xi Trader depend on the reference package.

- Preserve strategy-facing callbacks, configuration and order APIs where practical.
- Version the public strategy contract and document intentional differences.
- Provide an optional deterministic source migration CLI with dry-run, separate
  output, explicit versioned rename mappings and unsupported-API diagnostics.
- Compare representative Python and Rust strategies using identical data and
  configuration, checking orders, fills, positions, PnL and event sequences.
- Publish migration examples and a tested compatibility matrix.
- Keep native plugin ABI, persistence formats and venue-specific compatibility
  explicit; never promise drop-in binary or stored-data compatibility.
- No runtime upstream dependency or fake upstream import package.

Acceptance: converted representative strategies compile or import and execute
successfully, with reproducible behavioral comparisons and documented divergences.
Do not start implementation before M0 baseline acceptance. Exact source versions
and supported interfaces must be established from actual executable evidence.
