#!/usr/bin/env bash
set -euo pipefail

# Extract a tool version from Xi Trader's local tools.toml
#
# Usage: tool-version.sh <tool-name>
# Example: tool-version.sh prek  ->  0.5.3

if (($# != 1)); then
  echo "Usage: tool-version.sh <tool-name>" >&2
  exit 2
fi

TOOL_NAME=$1

if [[ ! "$TOOL_NAME" =~ ^[a-z0-9][a-z0-9_-]*$ ]]; then
  echo "Error: Invalid tool name: $TOOL_NAME" >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

LOCAL_TOOLS_TOML="${REPO_ROOT}/tools.toml"

if [[ ! -f "$LOCAL_TOOLS_TOML" ]]; then
  echo "Error: local tools catalog not found at $LOCAL_TOOLS_TOML" >&2
  exit 1
fi

read_version() {
  local catalog=$1

  awk -v section="[$TOOL_NAME]" '
    $0 == section { in_section=1; next }
    /^\[/ { in_section=0 }
    in_section && /^version[[:space:]]*=/ {
      gsub(/.*=[[:space:]]*"/, "")
      gsub(/".*/, "")
      print
      exit
    }
  ' "$catalog"
}

VERSION=$(read_version "$LOCAL_TOOLS_TOML")

if [[ -z "$VERSION" ]]; then
  echo "Error: Could not find version for [$TOOL_NAME] in tools.toml" >&2
  exit 1
fi

if [[ ! "$VERSION" =~ ^([0-9]+\.[0-9]+\.[0-9]+(\.[0-9]+)*(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?(\+[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?|nightly-[0-9]{4}-[0-9]{2}-[0-9]{2})$ ]]; then
  echo "Error: Invalid version for [$TOOL_NAME]: $VERSION" >&2
  exit 1
fi

printf '%s' "$VERSION"
