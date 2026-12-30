# What the door's empty answer was

`it cannot go on: at first it hears: 200 ` is a `turn` whose stream was cut after the 200 head and
before a body. The cause is the door being told to end while that `turn` waits.

`restart_door` (`daemon/owner.blood`) holds the seat for "its door changed" and then unholds it, so
the seat's pane is ended and launched again: two launches. The door in the old pane is sent
`SIGTERM` (`std.sys.Signals` in `door_serve`, `run_on_signals` drains for 200 ms). A `turn` that was
waiting in that old door has already had its 200 head written; when the drain ends the stream is
closed with no body. On the Mac the second launch comes a little later than here, so the bot's first
`turn` can be answered by the old door just before it goes.

Proved with `trials/door_tests.blood`, "a door told to end while turns wait answers each one on its
own stream": one process sends two `turn` calls that wait, another kills the door by its own pid with
`SIGTERM`. With the `handle.is_stopping()` branch removed from `pull`, both replies are
`HTTP/1.1 200 OK` with an empty body — the exact Mac failure.

Mend (`daemon/door.blood`): `Gate` keeps a shared `http.ServerHandle`. When `handle.is_stopping()`,
`turn` answers at once, and `pull` answers only the turn whose `request == flight.raw()` with
`toron starts this seat anew; call turn again.` as `isError: true`, and removes only that entry.
The first version wrote all waiting answers into the stream that was pulled and cleared the list;
the two-turn test fails that too (one body with two JSON answers, the other empty).

Ruled out: `request_id` is monotonic for the whole `ExchangeSession` (`pkg/http/server/exchange.blood`);
`FlightId.new(meta.request_id)` and `flight.raw()` are identity; `waiting` is one mutex on the one
`Gate` layer instance; pull streams have no heartbeat and a 60 s idle deadline, well past TURN_MS
(20 s), so the server's own limits do not cut them.

Also in this branch: `daemon/works_tests.blood`, "laying out a bench does not prune an owner's
worktree that is away", compares the ends of paths git prints (`/repo`, `/owner-tree`, `/bench0`)
instead of the raw `mktemp` prefix, since on a Mac `mktemp` says `/var/…` and git says
`/private/var/…`. The other new tests only look for suffixes (`weak-clean`, `job-0`), so none of
them compare a full path that git printed.

Checks: `blood check flow core code app daemon play trials`, `blood test daemon`
(151 passed), and the three `trials/door_tests.blood` plays all pass.
