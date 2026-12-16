// governed-by: ADR-0049
//! The one wake decision (architecture proposal step 4): pure, no clock, no
//! I/O. A seat's adapter (its in-seat mcp-events plugin) delivers wakes on
//! the events stream. toron decides, per seat, when that is not enough and a
//! note must be typed into the seat's pane instead; flywheel only carries
//! the order out.
//!
//! ```text
//! decide(s) =
//!   pending(s) = 0                                  -> Nothing
//!   adapter live, or gone for less than GRACE,
//!     and the oldest unread is younger than STALE   -> Covered
//!   an order went out less than WINDOW ago          -> Hold
//!   otherwise                                       -> Order(pending)
//! ```
//!
//! "Pending" is mail past the seat's cursor: work is picked up when the seat
//! runs `toron next`, whichever path woke it, so a late or doubled note costs
//! one harmless line and never repeats work. The grace window keeps a toron
//! restart (every adapter drops at once) from typing into every pane: a seat
//! counts as having no adapter only once it has been without one for
//! [`GRACE_MS`], counted from the serve's start after a restart.

use serde::{Deserialize, Serialize};

/// How long a seat may be without a connected adapter before a note is
/// typed instead.
pub const GRACE_MS: u64 = 20_000;
/// How long mail may sit unread, adapter or not, before one note is typed
/// (the adapter's harness ignored the wake, or the plugin cannot push).
pub const STALE_MS: u64 = 600_000;
/// At most one note per seat in this window.
pub const WINDOW_MS: u64 = 600_000;
/// After the pane refused a note (busy, or a half-typed line), offer the
/// same order again this much later.
pub const RETRY_MS: u64 = 30_000;

/// What the decision reads for one seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatInput {
    /// Messages past the seat's cursor.
    pub pending: u64,
    /// When the oldest of them arrived.
    pub oldest_unread_ms: Option<u64>,
    /// `None` while an adapter that can push is connected; otherwise when
    /// the seat last had one (or when the serve started).
    pub adapter_gone_since_ms: Option<u64>,
    /// When the last note was ordered for this seat.
    pub last_order_ms: Option<u64>,
    /// The caller's clock.
    pub now_ms: u64,
}

/// What to do for one seat now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum Decision {
    /// Nothing unread: drop any order.
    Nothing,
    /// The adapter has it: drop any order.
    Covered,
    /// A note went out recently: keep any order, start no new one.
    Hold {
        /// When a new order may start.
        until_ms: u64,
    },
    /// Type one note naming this many new items.
    Order {
        /// Messages waiting.
        count: u64,
    },
}

/// The rule. Pure and total.
#[must_use]
pub fn decide(s: &SeatInput) -> Decision {
    if s.pending == 0 {
        return Decision::Nothing;
    }
    let since = |t: u64| s.now_ms.saturating_sub(t);
    let no_adapter = s
        .adapter_gone_since_ms
        .is_some_and(|t| since(t) >= GRACE_MS);
    let stale = s.oldest_unread_ms.is_some_and(|t| since(t) >= STALE_MS);
    if !no_adapter && !stale {
        return Decision::Covered;
    }
    if let Some(last) = s.last_order_ms {
        let until_ms = last.saturating_add(WINDOW_MS);
        if s.now_ms < until_ms {
            return Decision::Hold { until_ms };
        }
    }
    Decision::Order { count: s.pending }
}

/// How every note starts, so a pane's screen reader can tell a queued note
/// from the operator's own typing.
pub const NOTE_PREFIX: &str = "[wake from toron]";

/// The note typed into a pane: a pointer, never the message, safe to read
/// at any time and harmless when it arrives late or twice.
#[must_use]
pub fn note(count: u64) -> String {
    format!(
        "{NOTE_PREFIX} when you are free, call the toron next tool or run toron next ({count} new)"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 10_000_000;

    fn seat() -> SeatInput {
        SeatInput {
            pending: 2,
            oldest_unread_ms: Some(NOW - 1_000),
            adapter_gone_since_ms: None,
            last_order_ms: None,
            now_ms: NOW,
        }
    }

    #[test]
    fn nothing_unread_means_nothing() {
        let s = SeatInput {
            pending: 0,
            adapter_gone_since_ms: Some(0),
            ..seat()
        };
        assert_eq!(decide(&s), Decision::Nothing);
    }

    #[test]
    fn a_live_adapter_covers_fresh_mail() {
        assert_eq!(decide(&seat()), Decision::Covered);
    }

    #[test]
    fn a_seat_without_an_adapter_gets_a_note_after_the_grace_window() {
        let within = SeatInput {
            adapter_gone_since_ms: Some(NOW - GRACE_MS + 1),
            ..seat()
        };
        assert_eq!(decide(&within), Decision::Covered);
        let past = SeatInput {
            adapter_gone_since_ms: Some(NOW - GRACE_MS),
            ..seat()
        };
        assert_eq!(decide(&past), Decision::Order { count: 2 });
    }

    #[test]
    fn mail_left_unread_too_long_gets_a_note_even_with_an_adapter() {
        let s = SeatInput {
            oldest_unread_ms: Some(NOW - STALE_MS),
            ..seat()
        };
        assert_eq!(decide(&s), Decision::Order { count: 2 });
    }

    #[test]
    fn one_note_per_window() {
        let s = SeatInput {
            adapter_gone_since_ms: Some(0),
            last_order_ms: Some(NOW - 1),
            ..seat()
        };
        assert_eq!(
            decide(&s),
            Decision::Hold {
                until_ms: NOW - 1 + WINDOW_MS
            }
        );
        let later = SeatInput {
            last_order_ms: Some(NOW - WINDOW_MS),
            ..s
        };
        assert_eq!(decide(&later), Decision::Order { count: 2 });
    }

    #[test]
    fn the_note_points_at_toron_next() {
        assert_eq!(
            note(3),
            "[wake from toron] when you are free, call the toron next tool or run toron next (3 new)"
        );
    }
}
