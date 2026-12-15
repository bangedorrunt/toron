---
name: verify-durable-workflow
description: Formally verify Toron durable workflow execution, dependency resolution (needs DAG), park/delay resumption, and operator approval lifecycle in crates/toron-workflow and crates/toron-core/src/index/workflow_effects.rs. Use whenever changing DAG scheduling, node state transitions, park/resume semantics, or approval gates.
---

# Verify Toron Durable Workflow DAG & Approval Lifecycle

This skill formally verifies the durable workflow execution semantics governed by ADR-0032, ADR-0036, and implemented in `crates/toron-workflow` and `crates/toron-core::index::workflow_effects`.

## Properties Verified

### 1. `NeedsPrecedeExecution` (DAG Topological Soundness)
- **Plain statement**: No workflow node can be dispatched, parked, or settled unless all upstream dependencies declared in `needs` have reached `Settled`.
- **Spock invariant**: `State::needs_precede_execution` (`spec/workflow/durable_workflow.spock`).

### 2. `ParkedRequiresWakeBeforeSettled` (Durable Park Invariant)
- **Plain statement**: A parked node (`ParkDecision::Park`) represents an interruption, not completion or failure. It must wake and re-enter execution before settling.
- **Spock invariant**: `State::parked_requires_wake_before_settled` (`spec/workflow/durable_workflow.spock`).

### 3. `AwaitingApprovalRequiresGate` (Human-in-the-Loop Gate)
- **Plain statement**: Operator approval is required for gated steps; unapproved steps cannot settle.
- **Spock invariant**: `State::awaiting_approval_requires_gate` (`spec/workflow/durable_workflow.spock`).

### 4. `TerminalSuccessRequiresAllSettled` & `TerminalFailureHasFailedNode`
- **Plain statement**: A workflow transitions to `Succeeded` if and only if all nodes settled, and to `Failed` only upon a node failure.
- **Spock invariant**: `State::terminal_success_requires_all_settled`, `State::terminal_failure_has_failed_node` (`spec/workflow/durable_workflow.spock`).

## Verification Instructions

Model check the Spock specification:

```bash
spock check spec/workflow/durable_workflow.spock
bash scripts/verify-spock.sh        # every spec in toron
```

bd-82tyn retired the TLA+ model (and its everystate/statechart runs); `spec/workflow/durable_workflow.spock` is the port. Models: `fixed`, `fixed_liveness`. A `bug_*` model must fail on the invariant its `expect =` line names.

Run Rust regression tests:
```bash
mbx test -p toron-workflow --test graph_lifecycle
mbx test -p toron-core --lib workflow_effects::tests
```
