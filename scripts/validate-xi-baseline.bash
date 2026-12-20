#!/usr/bin/env bash
# Authoritative Xi validation (AGENTS.md): verifies the pinned vendor tree, then
# compiles and executes the Xi Rust workspace, including the native backtest
# parent-execution tests, and the dependency-free parent ledger tests.
#
# Usage: bash scripts/validate-xi-baseline.bash [evidence-dir]
# Set XI_CARGO_OFFLINE=1 to resolve crates from the local cache only.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
evidence="${1:-${root}/target/xi-validation}"
mkdir -p "${evidence}"
manifest="${root}/xi/Cargo.toml"
cargo_flags=(--manifest-path "${manifest}" --locked)
if [[ "${XI_CARGO_OFFLINE:-0}" == "1" ]]; then
  cargo_flags+=(--offline)
fi

step() {
  local name="$1"
  shift
  echo "== ${name}"
  if "$@" >"${evidence}/${name}.log" 2>&1; then
    echo "   pass (${evidence}/${name}.log)"
  else
    local status=$?
    tail -n 40 "${evidence}/${name}.log"
    echo "   FAIL ${name} (exit ${status})"
    exit "${status}"
  fi
}

step vendor python3 "${root}/scripts/verify-vendor.py"
step clippy cargo clippy "${cargo_flags[@]}" --workspace --all-targets
step tests cargo test "${cargo_flags[@]}" --workspace
step ledger-standalone bash -c "rustc --edition=2024 --test '${root}/xi/crates/xi-engine/src/parent.rs' \
  -o '${evidence}/parent-ledger-tests' && '${evidence}/parent-ledger-tests'"

grep -h "^test result" "${evidence}/tests.log" "${evidence}/ledger-standalone.log"
echo "Xi baseline validation passed"
