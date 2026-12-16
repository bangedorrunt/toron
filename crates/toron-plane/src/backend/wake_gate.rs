// governed-by: ADR-0045
//! The wake gate: when an automatic wake note may be typed into a pane.
//!
//! A wake note is text plus Enter. Typed into an agent that is `blocked` on a
//! permission, question or sign-in dialog, that Enter can answer the dialog:
//! approve a tool call, pick a default, accept a prompt. So a wake goes only
//! to an agent that reports `idle` or `done`. `blocked` is refused at once
//! (the dialog is the human's, however long it stays up); `working` and
//! `unknown` wait out a short bound and then refuse as busy. Both refusals are
//! deferrals for the caller: nothing was typed, the work is still waiting.
//!
//! The operator's own `prompt` keeps its wider gate (it may answer a dialog on
//! purpose). Only [`super::Backend::wake_prompt`] uses this one.

use toron_core::pane_types::{AgentStatus, BackendError, BackendErrorCode};

/// What the gate says about one status reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeGate {
    /// The agent is at an empty prompt: the note may be typed.
    Send,
    /// The agent is mid-turn or unread: wait for the next reading.
    Wait,
    /// The agent is in a dialog: never type, refuse now.
    Refuse,
}

/// The pure decision. Exhaustive on purpose: a new status must pick a side.
pub const fn wake_gate(status: AgentStatus) -> WakeGate {
    match status {
        AgentStatus::Idle | AgentStatus::Done => WakeGate::Send,
        AgentStatus::Working | AgentStatus::Unknown => WakeGate::Wait,
        AgentStatus::Blocked => WakeGate::Refuse,
    }
}

/// The error a refused wake returns. `AgentBlocked` for a dialog,
/// `AgentNotIdle` for a turn that did not end within the bound. Callers treat
/// both as a deferral.
pub fn wake_refusal(target: &str, status: AgentStatus) -> BackendError {
    match status {
        AgentStatus::Blocked => BackendError::new(
            BackendErrorCode::AgentBlocked,
            format!(
                "wake refused: {target} is blocked on a dialog (permission, question or sign-in); nothing was typed"
            ),
        ),
        other => BackendError::new(
            BackendErrorCode::AgentNotIdle,
            format!(
                "wake refused: {target} status {} is not at a prompt; nothing was typed",
                other.as_str()
            ),
        ),
    }
}

/// True for the two refusal codes a wake caller must treat as "try later".
pub fn is_wake_deferral(err: &BackendError) -> bool {
    matches!(
        err.code(),
        BackendErrorCode::AgentBlocked | BackendErrorCode::AgentNotIdle
    ) || matches!(err.code(), BackendErrorCode::Other(code) if code == "busy")
}

/// Drive the gate over a status source: read, wait while `Wait`, refuse on
/// `Refuse` or when the bound runs out, and read once more right before the
/// send so a turn that started meanwhile is caught. `send` runs only after a
/// fresh `Send` reading and gets that reading, so a backend that can gate on
/// its own side (hc's `if`) checks the same status in the same step as the
/// typing. rex has no such condition, so there the window is one round trip.
pub fn gated_send<T>(
    target: &str,
    wait: std::time::Duration,
    poll: std::time::Duration,
    mut status: impl FnMut() -> Result<AgentStatus, BackendError>,
    send: impl FnOnce(AgentStatus) -> Result<T, BackendError>,
) -> Result<T, BackendError> {
    let deadline = std::time::Instant::now() + wait;
    let mut reading = status()?;
    loop {
        match wake_gate(reading) {
            WakeGate::Refuse => return Err(wake_refusal(target, reading)),
            WakeGate::Send => {
                // Re-check immediately before typing.
                let fresh = status()?;
                match wake_gate(fresh) {
                    WakeGate::Send => return send(fresh),
                    WakeGate::Refuse => return Err(wake_refusal(target, fresh)),
                    WakeGate::Wait => reading = fresh,
                }
            }
            WakeGate::Wait => {}
        }
        if std::time::Instant::now() >= deadline {
            return Err(wake_refusal(target, reading));
        }
        std::thread::sleep(poll);
        reading = status()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::time::Duration;

    fn run(readings: &[AgentStatus]) -> (Result<&'static str, BackendError>, usize) {
        let seq = RefCell::new(readings.iter().copied());
        let last = *readings.last().expect("readings");
        let reads = RefCell::new(0usize);
        let out = gated_send(
            "pane-1",
            Duration::from_millis(30),
            Duration::from_millis(1),
            || {
                *reads.borrow_mut() += 1;
                Ok(seq.borrow_mut().next().unwrap_or(last))
            },
            |_| Ok("sent"),
        );
        (out, reads.into_inner())
    }

    /// The safety property: a wake never types into a dialog. Mutation: map
    /// `Blocked` to `Send` (today's rex prompt gate) and this fails.
    #[test]
    fn a_blocked_agent_is_never_typed_into() {
        assert_eq!(wake_gate(AgentStatus::Blocked), WakeGate::Refuse);
        let (out, _) = run(&[AgentStatus::Blocked]);
        let err = out.expect_err("refused");
        assert_eq!(*err.code(), BackendErrorCode::AgentBlocked);
        assert!(is_wake_deferral(&err));
    }

    #[test]
    fn idle_and_done_are_the_only_send_states() {
        for s in [
            AgentStatus::Idle,
            AgentStatus::Done,
            AgentStatus::Working,
            AgentStatus::Blocked,
            AgentStatus::Unknown,
        ] {
            assert_eq!(
                wake_gate(s) == WakeGate::Send,
                matches!(s, AgentStatus::Idle | AgentStatus::Done),
                "{s:?}"
            );
        }
    }

    /// A dialog that opens between the first reading and the send is caught
    /// by the re-check. Mutation: drop the re-check and this types.
    #[test]
    fn a_dialog_opening_just_before_the_send_is_caught() {
        let (out, reads) = run(&[AgentStatus::Idle, AgentStatus::Blocked]);
        assert_eq!(
            *out.expect_err("refused").code(),
            BackendErrorCode::AgentBlocked
        );
        assert_eq!(reads, 2);
    }

    #[test]
    fn a_turn_that_ends_within_the_bound_gets_the_note() {
        let (out, _) = run(&[
            AgentStatus::Working,
            AgentStatus::Working,
            AgentStatus::Idle,
            AgentStatus::Idle,
        ]);
        assert_eq!(out.expect("sent"), "sent");
    }

    #[test]
    fn a_turn_that_outlasts_the_bound_is_a_busy_deferral() {
        let (out, _) = run(&[AgentStatus::Working]);
        let err = out.expect_err("busy");
        assert_eq!(*err.code(), BackendErrorCode::AgentNotIdle);
        assert!(is_wake_deferral(&err));
    }

    #[test]
    fn a_turn_that_ends_in_a_dialog_is_refused_without_waiting_out_the_bound() {
        let (out, reads) = run(&[AgentStatus::Working, AgentStatus::Blocked]);
        assert_eq!(
            *out.expect_err("refused").code(),
            BackendErrorCode::AgentBlocked
        );
        assert_eq!(reads, 2);
    }
}
