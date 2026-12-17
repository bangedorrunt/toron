// governed-by: ADR-0049
//! Crew supervision rules (architecture proposal step 4b): pure, no clock,
//! no I/O. toron serve watches its crews and posts one note per episode:
//!
//! - a seat stuck in a `blocked` prompt past [`BLOCKED_AFTER_MS`] -> captain;
//! - two holders with live, overlapping exclusive leases -> both holders;
//! - a `request-release` the holder has not answered inside the tier window
//!   -> captain;
//! - a mail whose subject marks a fork (`[fork] <bead>: <question>`) ->
//!   captain.
//!
//! An episode is a `(kind, subject)` key: it notes once, and a key that stops
//! showing is forgotten, so a recurrence notes again ([`Episodes`]). Every
//! captain note ends with a lesson line (ADR-0009: an escalation says what a
//! later wave could do differently).

use std::collections::BTreeSet;

use crate::mailbox::guard::pattern_matches;
use crate::mailbox::reservations::Reservation;

/// How long a seat may sit in `blocked` before the captain hears of it.
pub const BLOCKED_AFTER_MS: u64 = 600_000;

/// What kind of episode a note is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Blocked,
    Conflict,
    ReleaseLadder,
    Fork,
}

impl Kind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Blocked => "blocked-seat",
            Self::Conflict => "reserve-conflict",
            Self::ReleaseLadder => "reservation-ladder",
            Self::Fork => "fork",
        }
    }
}

/// One note, ready to post. `subject` is both the mail subject and, with
/// `to`, the episode key: a note with the same subject to the same reader
/// since the episode began means the episode has already been noted.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Note {
    pub kind: Kind,
    pub to: String,
    pub subject: String,
    pub body: String,
}

fn escalation(kind: Kind, captain: &str, key: &str, evidence: &str, lesson: &str) -> Note {
    Note {
        kind,
        to: captain.to_owned(),
        subject: format!("[observe] {} {key}", kind.as_str()),
        body: format!("{} · lesson: {}", evidence.trim(), lesson.trim()),
    }
}

/// A seat blocked for `blocked_ms`.
#[must_use]
pub fn blocked(captain: &str, pin: &str, blocked_ms: u64) -> Note {
    escalation(
        Kind::Blocked,
        captain,
        pin,
        &format!(
            "{pin} has sat in a blocked prompt for {}s (more than {}s)",
            blocked_ms / 1000,
            BLOCKED_AFTER_MS / 1000
        ),
        "unblock a blocked pane earlier: split the step, or mark the fork before it blocks",
    )
}

/// A `request-release` on `path` from `requester` to `holder`, unanswered
/// for `age_secs`.
#[must_use]
pub fn release_ladder(
    captain: &str,
    path: &str,
    requester: &str,
    holder: &str,
    age_secs: u64,
) -> Note {
    escalation(
        Kind::ReleaseLadder,
        captain,
        &format!("{path} ({requester})"),
        &format!("{requester} asked {holder} to release {path} {age_secs}s ago; no answer yet"),
        "answer a request-release by transferring the lease or yielding; an unanswered ask blocks a peer",
    )
}

/// A fork marked on `bead`.
#[must_use]
pub fn fork(captain: &str, bead: &str, question: &str) -> Note {
    escalation(
        Kind::Fork,
        captain,
        bead,
        question,
        "a wave that hits a judgment call should mark it before it blocks, not after",
    )
}

/// Parse the fork convention: a mail subject of `[fork] <bead>: <question>`.
#[must_use]
pub fn fork_subject(subject: &str) -> Option<(&str, &str)> {
    let rest = subject.trim().strip_prefix("[fork]")?.trim_start();
    let (bead, question) = rest.split_once(':')?;
    let (bead, question) = (bead.trim(), question.trim());
    (!bead.is_empty() && !question.is_empty()).then_some((bead, question))
}

/// The path a `[request-release] <path>` subject names.
#[must_use]
pub fn release_subject(subject: &str) -> Option<&str> {
    let path = subject.strip_prefix("[request-release]")?.trim();
    (!path.is_empty()).then_some(path)
}

/// Live, overlapping exclusive leases held by two different holders: one
/// note to each holder, naming the other. Shared leases never block a
/// writer; overlap is symmetric (`src/**` and `src/lib.rs` conflict).
#[must_use]
pub fn conflicts(leases: &[Reservation], now_us: i64) -> Vec<Note> {
    let live: Vec<&Reservation> = leases
        .iter()
        .filter(|r| r.exclusive && r.expires_ts_us.is_none_or(|e| e > now_us))
        .collect();
    let mut out = BTreeSet::new();
    for (i, a) in live.iter().enumerate() {
        for b in &live[i + 1..] {
            if a.agent_name == b.agent_name
                || !(pattern_matches(&a.path_pattern, &b.path_pattern)
                    || pattern_matches(&b.path_pattern, &a.path_pattern))
            {
                continue;
            }
            for (me, other) in [(a, b), (b, a)] {
                out.insert(Note {
                    kind: Kind::Conflict,
                    to: me.agent_name.clone(),
                    subject: format!(
                        "[reserve] conflict with {} on {}",
                        other.agent_name, me.path_pattern
                    ),
                    body: format!(
                        "You and {} both hold exclusive leases that overlap: yours `{}`, theirs `{}`. \
                         Re-plan or split the file set, or ask with `toron reserve request-release`; \
                         never wait on a lease.",
                        other.agent_name, me.path_pattern, other.path_pattern
                    ),
                });
            }
        }
    }
    out.into_iter().collect()
}

/// The episodes noted so far. [`Episodes::fresh`] folds one pass and returns
/// only the notes whose episode is new; episodes that stopped showing are
/// forgotten, so a recurrence notes again.
#[derive(Debug, Default)]
pub struct Episodes {
    live: BTreeSet<(String, String)>,
}

impl Episodes {
    #[must_use]
    pub fn fresh(&mut self, current: Vec<Note>) -> Vec<Note> {
        let keys: BTreeSet<(String, String)> = current
            .iter()
            .map(|n| (n.to.clone(), n.subject.clone()))
            .collect();
        self.live.retain(|k| keys.contains(k));
        current
            .into_iter()
            .filter(|n| self.live.insert((n.to.clone(), n.subject.clone())))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mailbox::reservations::ReservationStatus;

    fn lease(holder: &str, path: &str, exclusive: bool, expires: Option<i64>) -> Reservation {
        Reservation {
            id: format!("{holder}-{path}"),
            agent_name: holder.into(),
            agent_pubkey: String::new(),
            path_pattern: path.into(),
            exclusive,
            reason: String::new(),
            expires_ts_us: expires,
            status: ReservationStatus::Held,
            epoch: 0,
            repo_root: None,
        }
    }

    #[test]
    fn overlapping_exclusive_leases_note_both_holders_once() {
        let rows = [
            lease("Ada", "src/**", true, None),
            lease("Bo", "src/lib.rs", true, Some(200)),
        ];
        let notes = conflicts(&rows, 100);
        assert_eq!(notes.len(), 2);
        assert!(notes[0].subject.contains("with Bo on src/**"), "{notes:?}");
        assert_eq!(notes[1].to, "Bo");
    }

    #[test]
    fn shared_expired_and_own_leases_are_not_conflicts() {
        let rows = [
            lease("Ada", "src/**", true, None),
            lease("Bo", "src/lib.rs", false, None),
            lease("Cy", "src/main.rs", true, Some(50)),
            lease("Ada", "src/main.rs", true, None),
        ];
        assert!(conflicts(&rows, 100).is_empty());
    }

    #[test]
    fn an_episode_notes_once_and_again_after_it_clears() {
        let mut e = Episodes::default();
        let n = blocked("Cap", "Bo", BLOCKED_AFTER_MS);
        assert_eq!(e.fresh(vec![n.clone()]).len(), 1);
        assert!(e.fresh(vec![n.clone()]).is_empty(), "same episode");
        assert!(e.fresh(vec![]).is_empty());
        assert_eq!(e.fresh(vec![n]).len(), 1, "a recurrence notes again");
    }

    #[test]
    fn every_captain_note_carries_a_lesson() {
        for n in [
            blocked("Cap", "Bo", BLOCKED_AFTER_MS),
            release_ladder("Cap", "src/a.rs", "Ada", "Bo", 900),
            fork("Cap", "bd-1", "fix or hand over?"),
        ] {
            assert_eq!(n.to, "Cap");
            assert!(n.subject.starts_with("[observe] "), "{n:?}");
            assert!(n.body.contains(" · lesson: "), "{n:?}");
        }
    }

    #[test]
    fn fork_and_release_subjects_parse_only_their_convention() {
        assert_eq!(
            fork_subject("[fork] bd-9: fix or hand over?"),
            Some(("bd-9", "fix or hand over?"))
        );
        assert_eq!(fork_subject("[fork] bd-9:"), None);
        assert_eq!(fork_subject("re: [fork] bd-9: q"), None);
        assert_eq!(
            release_subject("[request-release] src/a.rs"),
            Some("src/a.rs")
        );
        assert_eq!(release_subject("[request-release-response] agreed"), None);
    }
}
