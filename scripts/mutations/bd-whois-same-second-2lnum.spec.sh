# shellcheck shell=bash
# Sourced by scripts/verify-mutations.sh. bd-whois-same-second-2lnum.
# The writer stamps a re-registration strictly after the previous profile for
# the pin, even when both happen in the same clock second.

CARGO_ARGS=(-p toron-core --lib)
TEST_FILTER=(
    a_same_second_re_register_stamps_after_the_stale_profile
    a_first_registration_keeps_the_clock_second
)

mutation "W1  the re-registration stamp drops the +1/max" \
    file=crates/toron-core/src/mailbox/identity.rs \
    expect=a_same_second_re_register_stamps_after_the_stale_profile \
    find='        let secs = newest_prior_s.map_or(now_s, |prior| now_s.max(prior.saturating_add(1)));' \
    replace='        let secs = newest_prior_s.map_or(now_s, |_prior| now_s);'
