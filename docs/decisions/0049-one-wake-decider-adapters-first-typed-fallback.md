<!-- governed-by: ADR-0039, ADR-0041 -->
# ADR-0049: One Wake Decider in toron Serve; Adapters First, a Typed Note Only on toron's Order

- **Status:** Accepted 2026-12-15 (operator word: "now based on your insight, fully implement the plan"; architecture proposal revision 4, step 4 and decision 4)
- **Supersedes:** the doorbell and the flywheel `InboxHost` as wake deciders; ADR-0041's `should_ring` ring loop (typing the wake line as the primary path).

## Decision

1. **One decider.** `toron serve` alone decides when a seat is woken. Every
   wake-worthy fact is mail on the seat's comms log (`toron next`).
2. **Adapters deliver first.** Each seat runs an in-seat mcp-events adapter
   connected to `events/stream` with its own token. That connection is how
   toron knows the seat can be reached. An adapter that says it cannot push
   (`"push": false` on the stream request) counts as no adapter.
3. **A typed note is the fallback, on toron's order.** The pure rule is
   `toron_core::fallback::decide`:
   - nothing past the seat's cursor: nothing;
   - an adapter is connected (or was within the last 20 s, also counted from
     the serve's own start) and the oldest unread is under 10 minutes old:
     the adapter has it;
   - otherwise at most one order per seat per 10 minutes, carrying the count.
   Orders live in the serve and are re-derived from the store after a
   restart.
4. **flywheel only carries the order out.** Its daemon takes open orders
   from `/v1/wake`, asks again whether each still stands, types the note
   only into a pane that reports idle or done with an empty input line, and
   reports `delivered` or `deferred`. A deferred order is offered again
   30 s later. flywheel makes no wake decision of its own.
5. **The note is a pointer:** `[wake from toron] when you are free, run toron
   next (N new)`. Picking the work up is the ack, so a late or doubled note
   never repeats work.
6. **Push, not poll.** A stored delivery wakes the open event streams at
   once (`events::store::appended`); the 200 ms poll is gone.
7. **The serve supervises its crews** (`toron_mcp::supervise`, rules in
   `toron_core::supervise`). Every 30 s it posts operator mail, once per
   episode: to the captain for a seat blocked 10 minutes or more, a
   `[request-release]` unanswered past the 15-minute tier window, and a
   `[fork] <bead>: <question>` mail; to both holders for overlapping
   exclusive leases. A send with `audience=human`, a `corr` and no verdict
   is copied to the captain as `[human] question <corr>`. Notes drawn from
   mail are also checked against the store, so a restart does not post them
   twice (`spec/wake/supervise_episode.spock`). Seat respawn and bead reclaim
   stay in flywheel's swarm loop, which spawns the seats.

## Consequences

- The doorbell, its owner host, the `InboxHost` arbiter, the mail wake, the
  daemon events pump and the cron wake healing in flywheel are deleted, with
  `should_ring`, `InboxProgram` and their models.
- `wake.sock` and its sidecar (ADR-0036) are deleted: nothing consumes them.
- `/v1/wake` is operator-only (the flywheel daemon); seats cannot see or
  answer orders.
- A seat with no adapter gets its first note within about 25 s of new mail
  (grace plus one decider tick).
