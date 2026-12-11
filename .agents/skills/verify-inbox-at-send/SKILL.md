---
name: verify-inbox-at-send
description: Formal TLA+ verification that mail written into the inbox log at send survives bus eviction and stays single-row on retry (bd-mail-log-at-send-i6reu).
---

# Verify Inbox At Send (`InboxAtSend`)

Checked with `everystate` 0.4.1 via `FLYWHEEL_FORMAL_MODELS_DIR=...`:

```bash
FLYWHEEL_FORMAL_MODELS_DIR=/Users/bangedorrunt/workspace/toron/.agents/skills/verify-inbox-at-send/models \
  bash /Users/bangedorrunt/workspace/flywheel/scripts/verify-formal.sh
```

## Invariants

- `NoLostLocalMail`: once a send's first effect lands, the local recipient's mail is readable from the inbox log or a bus replay, whatever the bus evicts. Holds only when the append lands before the publish.
- `NoDuplicate`: one log row per rumor — a retry after a crash or a copy-on-read replay appends nothing. Holds only when the append is keyed by the rumor id.

## Broken fixtures

- `InboxAtSend.broken-publish-first.cfg` — publish before append; a crash plus a bus eviction loses the mail (`NoLostLocalMail`).
- `InboxAtSend.broken-no-rumor-key.cfg` — append keyed by anything but the rumor id; a replay writes a second row (`NoDuplicate`).
