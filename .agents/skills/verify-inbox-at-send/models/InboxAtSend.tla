---- MODULE InboxAtSend ----
\* Formal model of R1: send writes the mail into the local recipient's inbox
\* log, keyed by the rumor id, so an evicting bus cannot lose unread local
\* mail (bd-mail-log-at-send-i6reu).
\* Rust correspondence (toron):
\*   send_message            crates/toron-core/src/mailbox/messaging.rs
\*   ingest_delivered_mail   crates/toron-core/src/mailbox/messaging.rs
\*   mail_ingest_claim, has_log_row, append_envelope  crates/toron-core/src/inbox.rs
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Bug
\* Bug \in {"none", "publish-first", "no-rumor-key"}

VARIABLES
    phase,      \* {"idle", "half", "done", "crashed"}: one send's two effects
    key,        \* Nat: the claim key this attempt appended under (0 = rumor id)
    next_key,   \* Nat: fresh-key source when the rumor id is not the key
    log,        \* set of Nat: the local recipient's inbox-log rows
    bus,        \* set of Nat: the gift wraps the bus still holds
    committed,  \* BOOLEAN: the send's first effect happened
    writes      \* Nat: writes performed (bounds Replay)

vars == <<phase, key, next_key, log, bus, committed, writes>>

KeyFor(n) == IF Bug = "no-rumor-key" THEN n ELSE 0

Init ==
    /\ phase = "idle"
    /\ key = 0
    /\ next_key = 1
    /\ log = {}
    /\ bus = {}
    /\ committed = FALSE
    /\ writes = 0

\* First effect. Fixed: append to the log. publish-first: put it on the bus.
Send ==
    /\ phase = "idle"
    /\ LET k == KeyFor(next_key) IN
        /\ key' = k
        /\ log' = IF Bug = "publish-first" THEN log ELSE log \union {k}
        /\ bus' = IF Bug = "publish-first" THEN bus \union {k} ELSE bus
    /\ committed' = TRUE
    /\ phase' = "half"
    /\ next_key' = next_key + 1
    /\ writes' = writes + 1

\* Second effect, idempotent on the claim key.
Finish ==
    /\ phase = "half"
    /\ log' = IF Bug = "publish-first" THEN log \union {key} ELSE log
    /\ bus' = IF Bug = "publish-first" THEN bus ELSE bus \union {key}
    /\ phase' = "done"
    /\ UNCHANGED <<key, next_key, committed, writes>>

Crash ==
    /\ phase = "half"
    /\ phase' = "crashed"
    /\ UNCHANGED <<key, next_key, log, bus, committed, writes>>

\* Retry after a crash: the claim table keys the append.
Retry ==
    /\ phase = "crashed"
    /\ LET k == KeyFor(next_key) IN
        /\ key' = k
        /\ log' = log \union {k}
        /\ bus' = bus \union {k}
    /\ phase' = "done"
    /\ next_key' = next_key + 1
    /\ writes' = writes + 1
    /\ UNCHANGED committed

\* Copy-on-read backfill: a bus replay appends what the log lacks. Keyed by
\* the rumor id, it appends nothing.
Replay ==
    /\ committed
    /\ next_key <= 4
    /\ writes < 4
    /\ LET k == KeyFor(next_key) IN
        /\ log' = log \union {k}
    /\ next_key' = next_key + 1
    /\ writes' = writes + 1
    /\ UNCHANGED <<phase, key, bus, committed>>

\* The bus cap evicts the oldest, rumor wraps included.
Evict ==
    /\ bus /= {}
    /\ bus' = {}
    /\ UNCHANGED <<phase, key, next_key, log, committed, writes>>

Next ==
    \/ Send \/ Finish \/ Crash \/ Retry \/ Replay \/ Evict

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"idle", "half", "done", "crashed"}
    /\ key \in Nat
    /\ next_key \in Nat
    /\ log \subseteq Nat
    /\ bus \subseteq Nat
    /\ committed \in BOOLEAN
    /\ writes \in Nat

\* A local recipient's mail stays readable from the log or a bus replay,
\* whatever the bus evicts.
NoLostLocalMail ==
    committed => Cardinality(log) > 0 \/ Cardinality(bus) > 0

\* A retry or a replay appends nothing: one row per rumor.
NoDuplicate ==
    Cardinality(log) <= 1

====
