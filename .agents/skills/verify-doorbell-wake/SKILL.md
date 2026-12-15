---
name: verify-doorbell-wake
description: Formally verify Toron's level-triggered doorbell wake decision, backoff, suppression, and escalation state machine in crates/toron-core/src/wake.rs. Use whenever changing wake logic, ring count bounds, pane state checks, or escalation thresholds.
---

# Verify Toron Doorbell Wake Level-Triggered State Machine

This skill formally verifies the level-triggered wake protocol governed by ADR-0041 and implemented in `crates/toron-core/src/wake.rs`.

## Properties Verified

### 1. `BoundedWake` (ADR-0041 P6)
- **Plain statement**: The recipient cannot be rung indefinitely without cursor progress; rings are capped at `MAX_RINGS`.
- **Spock invariant**: `State::bounded_wake` (`spec/doorbell/doorbell_wake.spock`).

### 2. `NoRingWhenCaughtUp`
- **Plain statement**: If the recipient's cursor has caught up to the inbox head watermark (`head <= cursor`), no wake line is ever emitted.
- **Spock invariant**: `State::no_ring_when_caught_up` (`spec/doorbell/doorbell_wake.spock`).

### 3. `NoRingWhenUnbound` & `UnboundNeverRings`
- **Plain statement**: If binding is unverified, stale generation, or pane is gone, ringing is inhibited and the decision is `Unbound`.
- **Spock invariant**: `State::no_ring_when_unbound`, `State::unbound_never_rings` (`spec/doorbell/doorbell_wake.spock`).

### 4. `NoRingWhenBusy`
- **Plain statement**: A pane mid-turn (`Working` or `Blocked`) is never typed into for normal urgency, avoiding terminal input collisions.
- **Spock invariant**: `State::no_ring_when_busy` (`spec/doorbell/doorbell_wake.spock`).

### 5. `DeafAgentEscalates` & `NoRingWhenEscalated`
- **Plain statement**: When `rings >= MaxRings` without cursor advancement, the decision transitions strictly to `Escalate` (emitting `deaf{r, wm}` and notifying supervisor).
- **Spock invariant**: `State::deaf_agent_escalates`, `State::no_ring_when_escalated` (`spec/doorbell/doorbell_wake.spock`).

## Verification Instructions

Model check the Spock specification:

```bash
spock check spec/doorbell/doorbell_wake.spock
bash scripts/verify-spock.sh        # every spec in toron
```

bd-82tyn retired the TLA+ model (and its everystate/statechart runs); `spec/doorbell/doorbell_wake.spock` is the port. Models: `fixed`. A `bug_*` model must fail on the invariant its `expect =` line names.

Run Rust unit and property tests:
```bash
mbx test -p toron-core --lib wake::tests
```
