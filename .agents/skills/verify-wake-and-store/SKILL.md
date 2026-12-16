---
name: verify-wake-and-store
description: Formally verify toron's ADR-0049 wake (one push per mail, the typed fallback note) and the one-writer store lock. Use whenever changing crates/toron-mcp/src/wake.rs, events_stream.rs cursor resume, toron_core::fallback, or crates/toron-mcp/src/serve_lock.rs.
---

# Verify the wake and the single store writer (`toron`)

Replaces `verify-doorbell-wake`: the doorbell ring it modelled was deleted
when toron serve became the only wake decider (ADR-0049).

## Properties

| Property | Model | Code |
|---|---|---|
| A redelivered mail never rings twice; a checkpointed mail always rang | `spec/wake/one_ring.spock` (`one_ring_per_mail`, `checkpointed_mail_rang`) | `events_stream.rs` resume from `Last-Event-ID`; the mcp-events core seen set (its own `spec/seen_ids.spock`) |
| No typed note while an adapter covers fresh mail; one note per window | `spec/wake/fallback_order.spock` (`never_typed_needlessly`, `one_note_per_window`) | `toron_core::fallback::decide`, `wake.rs` tick and `/v1/wake`, flywheel `wake_orders.rs` re-check |
| One serve per data dir, and a serve never writes beside a command that opened the store in-process | `spec/store/single_writer.spock` (`one_serve`, `serve_writes_alone`) | `serve_lock::acquire` (exclusive lock, waits for shared holders), `serve_lock::refuse_if_served` (shared lock kept until the command exits) |

Each model has `bug_*` fixtures that must fail on their named invariant:
seen set lost on restart, checkpoint before push, no re-check before typing,
no window, the old probe-and-drop check, and pid-text-only locking.

## Run

```bash
spock check spec/wake spec/store
bash scripts/verify-spock.sh
cargo test -p toron-mcp --lib serve_lock
```

## Limits

- Two mails, two serves, two commands: enough to reach every bug fixture.
- `single_writer` covers openers that go through `command_mailbox`. Commands
  that call `demo_mailbox` directly beside a running serve (role pin,
  project ensure, plane, receipt, the loopback TUI) are outside the lock
  and outside this proof; they should reach the serve over its address.
