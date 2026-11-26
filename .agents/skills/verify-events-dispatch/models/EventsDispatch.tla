---- MODULE EventsDispatch ----
\* Formal model of MCP Events dispatch filtering and gift-wrap pubkey resolution
\* (bd-events-dispatch-gmauw).
\* Rust correspondence (toron):
\*   resolve_fact_with    crates/toron-core/src/events/dispatcher.rs
\*   match_subscription   crates/toron-core/src/events/dispatcher.rs
\*   plan_dispatch        crates/toron-core/src/events/dispatcher.rs
EXTENDS Naturals

CONSTANTS Pins, Projects, EventNames, Importances, Pubkeys, Subs, Bug
\* Bug \in {"none", "wrong-name", "wrong-project", "wrong-importance", "cross-pin", "no-pubkey-resolve"}

VARIABLES delivered

vars == <<delivered>>

\* Roster: (pin, project) is per-project keypair (ADR-0037)
Roster == [pk \in Pubkeys |->
    IF pk = "pkA_fly" THEN [pin |-> "PinA", project |-> "flywheel"]
    ELSE IF pk = "pkA_tor" THEN [pin |-> "PinA", project |-> "toron"]
    ELSE [pin |-> "PinB", project |-> "flywheel"]]

\* Subscriptions covering name, project, and optional importance filters
SubSpec(s) ==
    IF s = "subMailFly" THEN [principal |-> "PinA", name |-> "mail.addressed", project |-> "flywheel", importance |-> "any"]
    ELSE IF s = "subUrgent" THEN [principal |-> "PinA", name |-> "mail.addressed", project |-> "flywheel", importance |-> "urgent"]
    ELSE [principal |-> "PinA", name |-> "reservation.conflict", project |-> "flywheel", importance |-> "any"]

Init == delivered = {}

\* Dispatch a gift-wrap kind-1059 event carrying outer p=pk (no t tag) and urgency imp
DispatchGiftWrap(pk, evName, imp) ==
    /\ pk \in Pubkeys
    /\ evName \in EventNames
    /\ imp \in Importances
    /\ LET resolved == IF Bug = "no-pubkey-resolve"
                       THEN [pin |-> pk, project |-> "none"]
                       ELSE Roster[pk]
           pin == resolved.pin
           proj == resolved.project
       IN delivered' = delivered \cup {
            [sub |-> s, recipient |-> pin, eventName |-> evName, project |-> proj, importance |-> imp]
            : s \in { s2 \in Subs :
                LET spec == SubSpec(s2) IN
                /\ (Bug \in {"cross-pin", "no-pubkey-resolve"} \/ spec.principal = pin)
                /\ (Bug = "wrong-name" \/ spec.name = evName)
                /\ (Bug \in {"wrong-project", "no-pubkey-resolve"} \/ spec.project = proj)
                /\ (Bug = "wrong-importance" \/ spec.importance = "any" \/ spec.importance = imp)
            }
          }

Next ==
    \E pk \in Pubkeys, evName \in EventNames, imp \in Importances :
        DispatchGiftWrap(pk, evName, imp)

Spec == Init /\ [][Next]_vars

TypeOK ==
    \A d \in delivered :
        /\ d.sub \in Subs
        /\ d.eventName \in EventNames
        /\ d.importance \in Importances

MatchingEventName ==
    \A d \in delivered : d.eventName = SubSpec(d.sub).name

MatchingProject ==
    \A d \in delivered : d.project = SubSpec(d.sub).project

MatchingImportance ==
    \A d \in delivered :
        SubSpec(d.sub).importance = "any" \/ d.importance = SubSpec(d.sub).importance

OwnPinDelivery ==
    \A d \in delivered : d.recipient = SubSpec(d.sub).principal

NoUnresolvedLeak ==
    \A d \in delivered : d.recipient \in Pins /\ d.project \in Projects

====
