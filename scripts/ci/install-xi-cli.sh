#!/usr/bin/env bash
# Install the Xi CLI from this source checkout only.
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo install --path crates/cli --bin xi --locked --force --profile "${XI_CLI_PROFILE:-release}" --root "${XI_CLI_ROOT:-$HOME/.local}"
