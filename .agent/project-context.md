---
template: project-context
template_version: 3.0.0
template_digest: "022c5865d77e8048aa8ff3c599f77ce91ccf3e3a169c4f110ab3628e4fb516ff"
project_owned: true
record_contract: project-context
record_schema_version: 1
status: current
---

# Project Context: Xi Trading

## Purpose

A full-stack quantitative trading and institutional execution platform with an independently maintained Rust-native core and Python SDK.

## Users and stakeholders

- Quantitative researchers, execution developers and operators.

## Architecture summary

The initial source is the user-supplied NautilusTrader develop snapshot. The inherited workspace is modular and contains Rust domain models, data, trading, execution, risk, portfolio, backtest, live and venue adapters. Python wraps Rust through PyO3. M0 renames the baseline without intentional trading behavior changes; no runtime acceptance has yet occurred. Xi Execution M3 Iteration 12 is a separate reference for later parent-order and allocation migration.

## Important boundaries

- Independent Xi identity; upstream provenance and LGPL obligations retained.
- No live venue credentials or publication in M0.
- Preserve captured fixture data and exact financial arithmetic.

## Supported platforms and environments

- Inherited Rust 1.100.1, Python 3.13–3.15, uv >=0.13,<0.14. Platform support remains unverified for Xi.

## Canonical commands

- Static migration validation
- Full baseline validation
- GetDone lock and project validation

## Non-negotiable constraints

- Do not weaken tests or lower dependency requirements to conceal failures.
- Record verified evidence and preserve archives each iteration.
- ML tracking remains optional; no mandatory MLflow.

## Current priorities

1. Complete M0 native and Python compilation/tests.
2. Establish deterministic simulation evidence before migrating Xi-specific features.

## Known risks

- Blocked dependencies and untested rename effects; inherited upstream operational and vendor-specific behavior requires review.
