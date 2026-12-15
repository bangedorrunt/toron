---
name: verify-inbox-at-send
description: Formal Spock verification that mail written into the inbox log at send survives bus eviction and stays single-row on retry (bd-mail-log-at-send-i6reu).
---

# Verify Inbox At Send (`InboxAtSend`)

Checked with Spock:

```bash
spock check spec/mailbox/inbox_at_send.spock
bash scripts/verify-spock.sh        # every spec in toron
```

bd-82tyn retired the TLA+ model (and its everystate/statechart runs); `spec/mailbox/inbox_at_send.spock` is the port. Models: `fixed`, `bug_publish_first`, `bug_no_rumor_key`. A `bug_*` model must fail on the invariant its `expect =` line names.

## Invariants

- `NoLostLocalMail`: once a send's first effect lands, the local recipient's mail is readable from the inbox log or a bus replay, whatever the bus evicts. Holds only when the append lands before the publish.
- `NoDuplicate`: one log row per rumor — a retry after a crash or a copy-on-read replay appends nothing. Holds only when the append is keyed by the rumor id.

## Bug models

- `bug_publish_first` — publish before append; a crash plus a bus eviction loses the mail (`NoLostLocalMail`).
- `bug_no_rumor_key` — append keyed by anything but the rumor id; a replay writes a second row (`NoDuplicate`).
