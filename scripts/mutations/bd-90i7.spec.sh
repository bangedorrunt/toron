# shellcheck shell=bash
# Sourced by scripts/verify-mutations.sh. bd-90i7.
# One mutation: drop the generation guard from the terminal projection write,
# so a release published after a same-agent re-acquire clobbers the newer row.

CARGO_ARGS=(-p toron-core --lib --test sim_reservations)
TEST_FILTER=(
    terminal_projection_cannot_clobber_a_newer_epoch
    a_stale_release_projection_keeps_the_kernel_lease
)

mutation "M1  terminal projection loses its epoch guard" \
    file=crates/toron-core/src/mailbox/reservations.rs \
    expect=terminal_projection_cannot_clobber_a_newer_epoch \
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

mutation "M2  sim regression witness sees the same lost epoch guard" \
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
