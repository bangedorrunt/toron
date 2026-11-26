---- MODULE SubscriptionOwnership ----
\* Ownership check on events/poll and events/stream (bd-events-owner-check-tbvh9).
\* Rust correspondence (toron):
\*   events/poll owner check      crates/toron-mcp/src/events/mod.rs      principal_owns
\*   events/stream owner check    crates/toron-mcp/src/events_stream.rs   stream_intercept
EXTENDS Naturals

CONSTANTS Pins, Subs, Bug
\* Bug \in {"none", "no-poll-owner-check", "no-stream-owner-check"}

Principals == Pins \cup {"Operator"}

VARIABLES owner, reads

vars == <<owner, reads>>

Owns(caller, subOwner) ==
    caller = "Operator" \/ caller = subOwner

Init ==
    /\ owner = [s \in Subs |-> IF s = "subA" THEN "PinA" ELSE "PinB"]
    /\ reads = {}

Poll(caller, s) ==
    /\ caller \in Principals
    /\ s \in Subs
    /\ IF Bug = "no-poll-owner-check" \/ Owns(caller, owner[s])
       THEN reads' = reads \cup {[op |-> "poll", caller |-> caller, owner |-> owner[s]]}
       ELSE UNCHANGED reads
    /\ UNCHANGED owner

Stream(caller, s) ==
    /\ caller \in Principals
    /\ s \in Subs
    /\ IF Bug = "no-stream-owner-check" \/ Owns(caller, owner[s])
       THEN reads' = reads \cup {[op |-> "stream", caller |-> caller, owner |-> owner[s]]}
       ELSE UNCHANGED reads
    /\ UNCHANGED owner

Next ==
    \E c \in Principals, s \in Subs : Poll(c, s) \/ Stream(c, s)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ DOMAIN owner = Subs
    /\ \A s \in Subs : owner[s] \in Pins

NoCrossPinRead ==
    \A r \in reads :
        r.caller = "Operator" \/ r.caller = r.owner

====
