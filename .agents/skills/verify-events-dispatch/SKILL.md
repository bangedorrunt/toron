---
name: verify-events-dispatch
description: Formal Spock verification of MCP Events dispatch filtering and gift-wrap pubkey resolution (bd-events-dispatch-gmauw).
---

# Verify Events Dispatch (`EventsDispatch`)

Checked with Spock:

```bash
spock check spec/events/events_dispatch.spock
bash scripts/verify-spock.sh        # every spec in toron
```

bd-82tyn retired the TLA+ model (and its everystate/statechart runs); `spec/events/events_dispatch.spock` is the port. Models: `fixed`, `bug_wrong_name`, `bug_wrong_project`, `bug_wrong_importance`, `bug_cross_pin`, `bug_no_pubkey_resolve`. A `bug_*` model must fail on the invariant its `expect =` line names.

## Invariants

- `MatchingEventName`: a delivered hint matches the subscription's event name (`match_subscription` in `crates/toron-core/src/events/dispatcher.rs`).
- `MatchingProject`: a delivered hint matches the subscription's `arguments.project`.
- `MatchingImportance`: an importance-filtered `mail.addressed` subscription receives only matching urgency.
- `OwnPinDelivery`: a pin subscription receives only events resolved to its own pin.
- `NoUnresolvedLeak`: unresolved pubkeys do not leak into pin/project-scoped subscriptions.
