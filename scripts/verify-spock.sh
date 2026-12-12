#!/usr/bin/env bash
# Spock protocol models under spec/ (bd-82tyn.6): every model checked
# against its expectation (fixed models hold, bug_* fixtures fail on
# their pinned invariant).
#
#   bash scripts/verify-spock.sh
#
# Install the pinned checker once:
#   cargo install --locked spock-cli
# Override the binary with FLYWHEEL_SPOCK=/path/to/spock.
set -euo pipefail
cd "$(dirname "$0")/.."

SPOCK="${FLYWHEEL_SPOCK:-$(command -v spock || true)}"
[ -n "$SPOCK" ] && [ -x "$SPOCK" ] ||
  { echo "verify-spock: spock not found. Install it: cargo install --locked spock-cli" >&2; exit 1; }

exec "$SPOCK" check spec/ --quiet
