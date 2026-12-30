# What the door's empty answer was

`it cannot go on: at first it hears: 200 ` is a `turn` whose stream was cut after the 200 head and
before a body. The cause is the door being told to end while that `turn` waits.

## Why the seat starts anew at that moment

`daemon/owner.blood:280` `door_setup` calls `restart_door(c, w, seat)` after writing the door's port,
key and cap. `restart_door` (`daemon/owner.blood:285-290`) sends `Cap { seat, epoch, until: core.HELD,
why: "its door changed" }` and then `Uncap(seat)`. In `core/world.blood:1102-1127` `Cap` sets
`at = .Capped` and `Uncap` sets `at = .Off`. On the next look `daemon/hands.blood:164-170` asks
`h.world.next(...)` for what to start, gets `.Called(s)`, and emits `.Launch { seat, epoch }`; the
daemon answers the seat pane's `GET /launch` (`daemon/serve.blood:338`) from `House.launch`
(`daemon/plug.blood:41,71`), whose `outside` launch (`daemon/chair.blood:10` `outside(me)`) runs
`"$0" chair &` and, if `$h/door` exists, `"$0" door &`.

So the play has **two** seat launches in all: `captain duet outside` launches the chair-only pane
(no door file yet), and `toron door duet $port $cap` replaces it with the chair+door pane. Each
`toron door` call causes **one** replacement launch, not two (measured by
`h.pids("toron door")`: `[]` after `captain`, `[]` right after `toron door` returns, one door pid
once `tools/list` answers 200; no second launch before or during the first `turn`). The replacement
is not needless: the door is a child of the seat pane and has to be replaced to take the new port,
key and cap. On the Mac the slower pane shell can write/see `$h/door` around the replacement, so an
older door answers `tools/list` 200 and is then sent `SIGTERM` when its pane is ended, right as the
bot's first `turn` waits in it.

## What failed, and how often

- `trials/door_tests.blood`, "a door told to end while turns wait answers each one on its own
  stream": two `turn` calls wait, another process kills the door by its own pid with `SIGTERM`.
  Without the `handle.is_stopping()` branch in `pull`, **3 of 3** runs gave two `HTTP/1.1 200 OK`
  bodies that were both empty — the exact Mac failure.
- The first mend wrote all waiting answers into the stream that was pulled and cleared the list;
  the two-turn test failed **1 of 1** with two JSON answers in one body and the other stream empty.
  Answering only `o.request == flight.raw()` and retaining only that entry passes.
- `pull` also ended in a bare `.Abort` when the `waiting` entry was gone. To prove the replacement,
  `on_close` was temporarily made to clear all entries while a `turn` waited (a fault injection,
  restored before commit). With the new line removed, **1 of 1** runs gave an empty 200 body; with
  `out.push_str(mcp_error("null", -32000, "this turn was lost; call turn again"))` and
  `PullStep.Done`, the turn got that JSON error instead. No bare `PullStep.Abort` remains in
  `daemon/door.blood`.
- `trials/door_tests.blood` now uses `door_turn` for the first `turn` (the play's failing call):
  when the door says it is starting anew it calls again, at most three times, and an empty 200 body
  fails on the spot.

## Mend

`Gate` keeps a shared `http.ServerHandle`. When `handle.is_stopping()`, `turn` answers at once, and
`pull` answers only the turn whose `request == flight.raw()` with
`toron starts this seat anew; call turn again.` as `isError: true`, removing only that entry. If an
entry is lost anyway, `pull` answers with the JSON-RPC error `this turn was lost; call turn again`
and `PullStep.Done`.

Ruled out: `request_id` is monotonic for the whole `ExchangeSession`
(`pkg/http/server/exchange.blood`); `FlightId.new(meta.request_id)` and `flight.raw()` are identity;
`waiting` is one mutex on the one `Gate` layer instance; pull streams have no heartbeat and a 60 s
idle deadline, well past TURN_MS (20 s), so the server's own limits do not cut them.

Also in this branch: `daemon/works_tests.blood`, "laying out a bench does not prune an owner's
worktree that is away", compares the ends of paths git prints (`/repo`, `/owner-tree`, `/bench0`)
instead of the raw `mktemp` prefix, since on a Mac `mktemp` says `/var/…` and git says
`/private/var/…`. The other new tests only look for suffixes (`weak-clean`, `job-0`), so none of
them compare a full path that git printed.

Checks: `blood check flow core code app daemon play trials`, `blood test daemon`
(151 passed), and the three `trials/door_tests.blood` plays all pass.
