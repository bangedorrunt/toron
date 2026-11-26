---
name: verify-events-dispatch
description: Formal TLA+ verification of MCP Events dispatch filtering and gift-wrap pubkey resolution (bd-events-dispatch-gmauw).
---

# Verify Events Dispatch (`EventsDispatch`)

Checked with `everystate` 0.4.1 via `FLYWHEEL_FORMAL_MODELS_DIR=crates/...`:

```bash
FLYWHEEL_FORMAL_MODELS_DIR=/Users/bangedorrunt/workspace/toron/.agents/skills/verify-events-dispatch/models \
  bash /Users/bangedorrunt/workspace/flywheel/scripts/verify-formal.sh
```

## Invariants

- `MatchingEventName`: a delivered hint matches the subscription's event name (`match_subscription` in `crates/toron-core/src/events/dispatcher.rs`).
- `MatchingProject`: a delivered hint matches the subscription's `arguments.project`.
- `MatchingImportance`: an importance-filtered `mail.addressed` subscription receives only matching urgency.
- `OwnPinDelivery`: a pin subscription receives only events resolved to its own pin.
- `NoUnresolvedLeak`: unresolved pubkeys do not leak into pin/project-scoped subscriptions.
