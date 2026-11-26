# shellcheck shell=bash
# Sourced by scripts/verify-mutations.sh. bd-90i7 sim witness, kept separate
# so the unit witness does not turn a genuine RED into RED-OTHER.

CARGO_ARGS=(-p toron-core --test sim_reservations)
TEST_FILTER=(a_stale_release_projection_keeps_the_kernel_lease)

mutation "M2  sim regression loses the epoch guard" \
    file=crates/toron-core/src/mailbox/reservations.rs \
    expect=a_stale_release_projection_keeps_the_kernel_lease \
    find='             WHERE project_slug=? AND path_pattern=? AND agent_pubkey=? AND epoch <= ?",
        )
        .bind(status)
        .bind(project_slug)
        .bind(path_pattern)
        .bind(agent_pubkey)
        .bind(epoch)' \
    replace='             WHERE project_slug=? AND path_pattern=? AND agent_pubkey=?",
        )
        .bind(status)
        .bind(project_slug)
        .bind(path_pattern)
        .bind(agent_pubkey)'
