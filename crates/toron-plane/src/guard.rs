//! Guarded pane input (bd-plane-guarded-send-4tgwf).
//!
//! This is the pure decision only. The caller reads the plane's
//! `program_status` record (OSC 7501) and its input box first, then asks
//! whether one write may land. Status never comes from the screen; the box is
//! the one screen read, and an unreadable box refuses.
//!
//! The read-to-write gap stays until rex ships the guarded input described in
//! `docs/plans/rex-guarded-input.md` in the flywheel repo.

use toron_core::pane_types::AgentStatus;

/// The plane's program status for one block. `Unknown` fails closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramStatus {
    Idle,
    Working,
    Blocked,
    Done,
    Error,
    Unknown,
}

impl From<AgentStatus> for ProgramStatus {
    fn from(status: AgentStatus) -> Self {
        match status {
            AgentStatus::Idle => Self::Idle,
            AgentStatus::Working => Self::Working,
            AgentStatus::Blocked => Self::Blocked,
            AgentStatus::Done => Self::Done,
            AgentStatus::Unknown => Self::Unknown,
        }
    }
}

/// What the input box holds. The parser lives in the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputBox {
    Empty,
    HasText,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefuseReason {
    Busy,
    OperatorTyping,
    StatusUnknown,
    BoxUnknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardDecision {
    Send,
    Refuse(RefuseReason),
}

/// Status first, then the box; any unknown refuses.
pub fn guard_input(status: ProgramStatus, input_box: InputBox) -> GuardDecision {
    match status {
        ProgramStatus::Unknown => GuardDecision::Refuse(RefuseReason::StatusUnknown),
        ProgramStatus::Idle | ProgramStatus::Done => match input_box {
            InputBox::Unknown => GuardDecision::Refuse(RefuseReason::BoxUnknown),
            InputBox::HasText => GuardDecision::Refuse(RefuseReason::OperatorTyping),
            InputBox::Empty => GuardDecision::Send,
        },
        _ => GuardDecision::Refuse(RefuseReason::Busy),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_guarded_table() {
        let cases = [
            (ProgramStatus::Idle, InputBox::Empty, GuardDecision::Send),
            (
                ProgramStatus::Idle,
                InputBox::HasText,
                GuardDecision::Refuse(RefuseReason::OperatorTyping),
            ),
            (
                ProgramStatus::Idle,
                InputBox::Unknown,
                GuardDecision::Refuse(RefuseReason::BoxUnknown),
            ),
            (ProgramStatus::Done, InputBox::Empty, GuardDecision::Send),
            (
                ProgramStatus::Done,
                InputBox::HasText,
                GuardDecision::Refuse(RefuseReason::OperatorTyping),
            ),
            (
                ProgramStatus::Done,
                InputBox::Unknown,
                GuardDecision::Refuse(RefuseReason::BoxUnknown),
            ),
            (
                ProgramStatus::Working,
                InputBox::Empty,
                GuardDecision::Refuse(RefuseReason::Busy),
            ),
            (
                ProgramStatus::Blocked,
                InputBox::Empty,
                GuardDecision::Refuse(RefuseReason::Busy),
            ),
            (
                ProgramStatus::Error,
                InputBox::Empty,
                GuardDecision::Refuse(RefuseReason::Busy),
            ),
            (
                ProgramStatus::Unknown,
                InputBox::Empty,
                GuardDecision::Refuse(RefuseReason::StatusUnknown),
            ),
            (
                ProgramStatus::Unknown,
                InputBox::HasText,
                GuardDecision::Refuse(RefuseReason::StatusUnknown),
            ),
        ];
        for (status, input_box, want) in cases {
            assert_eq!(
                guard_input(status, input_box),
                want,
                "status={status:?} box={input_box:?}"
            );
        }
    }

    #[test]
    fn send_guarded_maps_agent_status() {
        assert_eq!(ProgramStatus::from(AgentStatus::Idle), ProgramStatus::Idle);
        assert_eq!(
            ProgramStatus::from(AgentStatus::Working),
            ProgramStatus::Working
        );
        assert_eq!(
            ProgramStatus::from(AgentStatus::Blocked),
            ProgramStatus::Blocked
        );
        assert_eq!(ProgramStatus::from(AgentStatus::Done), ProgramStatus::Done);
        assert_eq!(
            ProgramStatus::from(AgentStatus::Unknown),
            ProgramStatus::Unknown
        );
    }
}
