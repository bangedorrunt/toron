#!/usr/bin/env bash
# Spock protocol models under spec/ (bd-82tyn.6): every model checked
# against its expectation (fixed models hold, bug_* fixtures fail on
# their pinned invariant).
#
#   bash scripts/verify-spock.sh
#
# Install the pinned checker once:
#   cargo install --locked spock-cli --version 0.18.0
# Override the binary with FLYWHEEL_SPOCK=/path/to/spock.
set -euo pipefail
cd "$(dirname "$0")/.."

SPOCK="${FLYWHEEL_SPOCK:-$(command -v spock || true)}"
[ -n "$SPOCK" ] && [ -x "$SPOCK" ] ||
  { echo "verify-spock: spock not found. Install it: cargo install --locked spock-cli --version 0.18.0" >&2; exit 1; }

"$SPOCK" check spec/ --quiet
# Unbounded models only: proving the bounded check models above is
# expensive and pointless (spock check already dispatches these three
# to prove via their unbound consts/types; this step makes it explicit).
"$SPOCK" prove spec/doorbell/wake_prove.spock spec/delivery/delivery_phase.spock spec/journal/log_append.spock --quiet --timeout 120
