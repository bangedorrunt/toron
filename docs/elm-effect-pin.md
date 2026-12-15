# elm-effect-rs pin

elm-effect-rs is its own repository, used by several projects, so this repo
depends on it by git revision, never by a sibling path:

```toml
elm-effect = { git = "https://github.com/bangedorrunt/elm-effect-rs", rev = "<full sha>" }
```

Bump the `rev` (every elm-effect crate together) in the same commit as the
code that needs it, then run `cargo update -p elm-effect` so `Cargo.lock`
follows. When elm-effect-rs starts tagging releases, switch `rev` to `tag`.

## Working across both repos

To build against a local checkout without committing it, put this in an
uncommitted `.cargo/config.toml` (here or in a parent directory):

```toml
[patch."https://github.com/bangedorrunt/elm-effect-rs"]
elm-effect = { path = "../elm-effect-rs/crates/elm-effect" }
elm-effect-elm = { path = "../elm-effect-rs/crates/elm-effect-elm" }
# toron-core also uses: elm-effect-durable, elm-effect-journal, elm-effect-xstate
```

CI never sees that file, so a green CI run always proves the pinned revision.
