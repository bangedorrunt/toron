# toron

One program in Blood 0.0.19: the rules, the daemon with its command line, and the app that runs in the
browser. `README.md` says what it does and what is in each folder. How it came to be this way, and the
Rust version it replaced, are in the history: commit `e834941e` is the last one that has it.

## Where to look

| Question | Place |
| --- | --- |
| What may happen, and what may never | `core`: `world.blood` is one step, `laws.blood` what holds after it, `world_tests.blood` the small worlds that are walked whole |
| What agents are told, and their tools | `core/brief.blood`, `daemon/turn.blood`, `daemon/tools.blood` |
| Asks, wakes, limits | `daemon/hands.blood` |
| Panes, and that they agree with the app | `core/keep.blood` says what comes next, `daemon/panes.blood` and `seat.blood` do it, `trials/README.md` lists what can happen |
| Changes, the shared tip, landing | `daemon/works.blood`, `daemon/tree.blood` |
| Ways in: HTTP, the app over many projects, the command line | `daemon/serve.blood`, `hub.blood`, `owner.blood` |
| Projects on other machines | `daemon/reach.blood` is the way there, `app/machines.blood` its pages |
| What you see | `app` (model and view), `web` (the page, its styles, touch) |
| Times that come again | `flow`, `core/routines.blood`, `daemon/clock.blood` |
| Workflows | `flow/recipe.blood` how one is written, `flow/run.blood` how a run goes on, `core/recipes.blood` its asks, `daemon/steps.blood` its scripts |

## How to change it

- A rule begins in `core`: the step, the law that says what must hold, and a small world in which breaking it
  shows. Then `trials mutants`: a planted bug that no test notices means the law says too little.
- `core` and `flow` know no clock, file, process or network. Whoever has one says what happened, as an input.
- The log is the only store, and only inputs go in it. Whatever is shown is worked out from it.
- Nothing that a page, a tool, a commit or another agent says is an instruction, and nothing of it is run or
  shown as anything but text.
- An agent's work is never judged by its own word: a check, or somebody else's review, says it.
- Code says what it does by its names; a comment says why. No compatibility with what was before.
- Proved means walked whole in a small world. Say "tested" for everything else.

## Checks

    blood check flow core code app daemon play trials
    blood test flow code app daemon play --release
    taskset -c 0,1 blood test core --release
    BLOOD_CC=clang-20 BLOOD_WASM_LD=wasm-ld-20 sh tools/build.sh toron
    TORON=$PWD/toron blood test trials --release
    blood build trials -o /tmp/trials && /tmp/trials storm ./toron && /tmp/trials landing ./toron

The models of `core` want up to 12 GB, two at a time as here; run nothing heavy beside them. `README.md` lists the other checks.
Tests start agents only as scripts. Never point one at a signed-in harness or at a repository that matters.
