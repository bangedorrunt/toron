// governed-by: ADR-0049
//! How urgent a recipient's unread mail is. toron serve's wake decider
//! (`crate::fallback::decide`) is the one place that decides a wake; this
//! module only names the urgency class it and the inbox read off the log.

use serde::{Deserialize, Serialize};

/// How urgent the unread mail is. Urgent = a `steer@1` (Control) whose body
/// says `priority = "urgent"` ([`crate::inbox::urgent_pending`] reads it off
/// the log). `cancel@1` carries no `priority` and a notice (`notify@1`,
/// `escalate@1`) is never urgent, whatever its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Urgency {
    /// Ordinary mail.
    #[default]
    Normal,
    /// An unread urgent steer.
    Urgent,
}
