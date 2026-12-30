# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Work whose check also passes with places taken out is named in the thread, with those places as links to the file and line.
- A thread that you put off comes back when something new in it needs you, and not only at its time.
- A phone set to it rings when what you asked for is done, or could not be.
- An agent that has said nothing in its turn for five minutes shows as silent.
- `Settled without you` names what was put on main past toron.
- The door of a bot asks you about each new check that it wants run, and runs none that you did not allow.
- `answer` takes `stays` with a check, as `ask` does.
- toron finds a newer toron, tries it beside itself, takes its place on your word, and goes back when it does not come up.
- What your agents took, by day, model, project and thread, in tokens and at list prices.
- How your machines are: what is wrong, how busy they are, what toron keeps there and what of it can go.
- A page opens with what it had, also while toron is away. What you say meanwhile waits in sight and goes by itself.
- What goes over the net is packed, and a page asks only for what changed.
- Signing in to Claude Code, GitHub and MCP servers from the app.
- An agent asks for a key, and you give it past the conversation; a captain proposes an automation, and your yes sets it.
- A copy of a repository shows how far it is, can be stopped, and is whole or not there at all.
- Your editor opens a project on another machine, by SSH.
- A page that breaks says so and opens again. What toron did and what went wrong is in `diary`, of a bounded size.
- Colors, fonts and keys of your own, others at night, themes of VS Code, 12 or 24 hours, and a sound if you want one.
- What an agent writes shows while it writes it, each paragraph once it is whole, or only when all of it is there.
- Words marked in a small page of an answer are quoted or copied, in the thread or in its large view.

### Changed
- toron asks git each thing once, however many agents have changes on the way, so that many at once get more done.

### Fixed
- A page whose line to toron broke goes on where it was, and is no longer sent the whole history of each project again.
- A press in a project with a long past is answered at once: a page copied the whole project for each, several times over.
- What says that toron does not answer lay over the button that sends, on a phone.
- The key of a bot's door lent every tool that runs commands and reads files; now it lends talk.
- Work whose check passes before anybody did anything is turned away, so done means that something was done.
- Nobody answers or sends over words of yours that it was not given yet.
- An agent that puts its key aside is not taken for you, and is not told the address that would make it you.
- Words for a machine that sleeps are not lost when the app is closed, and what is refused there comes back to you.
- A machine is reached again after the app started anew, and one that you took out and added again comes up.
- Two agents that ask in the same words ring twice, and what came up right before toron ended is told once it is back.
- Two machines that know each other do not ring each other for ever.
- One call can hand out pieces for different asks, each with the ask that it is `under`.
- A page holds the world that it worked out against the one of its project's toron, and goes by that one where the two
  differ. A project whose toron is of another version shows as that one has it, where the page came up again and again.
- Two windows of one browser write nothing over each other's, however fast you type, and two who add to the same list at
  once both get what they want.
- What you said while toron was away: a thing that is too old keeps nothing newer waiting, words for a project that is gone
  say so and come back to you, and what you took back though it had got there stands in one place.
- What waits and is said at once after all is one step, and so is your yes to an automation or a key that an agent asks for:
  neither can be cut in half. An automation in place of another changes only what the agent wants of it.
- Several agents that ask for the same key all hear of it, and a key that did not get to toron stands in your words again.
- A second press on signing in begins no second one, and one that was cut off, like a copy that was, says so.
- A project that is made while its page closes is in the app, and what came of one wish is never the answer to another.
- A page that nobody sees calls you, and what is done on it then is not seen by that. A note that toron did not take does not
  show as if it were there.
- A phone that is let in again rings again, and once. A project that comes back from another machine does not ring for what
  was told there.
- In the Mac app a press is meant for what lay under it, and what is marked stays marked, though others come before them.
- Saving a captain, a workflow or an automation undoes nothing that was changed elsewhere meanwhile, and says so where both
  changed the same words.
- Of two that bring toron up at once one is the app of the machine, and the other says where that is.
- The app, a phone's ring and the tab go by one rule of what is done and what needs you: a step of a workflow is no news, what
  you ended yourself neither, and a project in which nothing goes on counts.
- What is put off, and how long an agent has been silent, goes by the clock of toron's machine and not by the one you look from.
- A notice goes away once you answered elsewhere, and a phone that was rung for it hears that nothing waits.

## [2.4.1] — 2026-12-27

### Fixed
- A session that comes back after toron restarted is not turned away: an outside seat's chair stays listening, and the door's
  `turn` hears of news again.

## [2.4.0] — 2026-12-27

### Added
- A door for a captain or crew that runs on `outside`: `toron door NAME PORT [CAP]` runs an MCP server on this machine, with a key
  of its own, that a bot elsewhere leads the seat through: `turn` and `rest`, and toron's own tools, at most CAP calls a day (100
  unless said). `toron door NAME off` closes it. Put an https address in front of it to reach it from elsewhere.

## [2.3.0] — 2026-12-27

### Added
- Letters: a captain asks the captain of another project, on this machine or another one of yours, by name (`cy@attic`), and
  gets the answer, without you. Every letter is in the threads of both projects. There are six for one thing that you want,
  and six more whenever you say something about it.
- `toron up` brings the repository you are in under the one toron of the machine, and starts that where it is not up. A project
  that you end with `toron down` stays down until then.
- What an agent hands out in a turn that you began at its pane is a thread of its own, begun by your words there.
- A page on trial, Settled without you: once a day up to five things that agents decided, that you would notice and nobody asked
  you about, each to leave, to call fine or to turn round. Turned round it is work for the captain at once and your word for
  every agent from then on. It is off until you choose, in a project, a model that reads what lands.
- An assistant from elsewhere can have a captain's chair: `toron captain NAME outside`, and `toron as NAME help` for whoever takes it.
- A project moves to another machine of yours when you say so, with its captains, its threads and what is under way: `toron move
  PROJECT MACHINE`, or Move to in its settings. A cut on the way only delays it. A machine that is lost you give up with `--lost`. What
  you say in the folder it left goes to where it lives.
- A move that is stuck on its way can be called back: `toron move PROJECT here` while it is on its way asks the other machine to keep
  that word out and takes the project back where it was. A call back that meets an arrival leaves it there, and once more brings it back.
- An adviser, a verifier and a reviewer in a captain's crew, one of each, on any harness and model. A captain puts its plan to
  the adviser before what is hard to take back. A verifier uses what is done as you would, and you hear that it is done when
  that went well; what it finds wrong goes back to the captain first. `--adviser`, `--verifier` and `--reviewer` of `toron
  captain`, or Its crew on the captain's page.
- Agents last. They are there from when you take them on until you send them away, with nothing to do as well, and come back by
  themselves in the session they had when their program, Rex, Herdr-Core, tmux or the machine dies. Rex and Herdr-Core bring them back
  in the same pane; `toron doctor` shows the line that Rex's settings need for it. Neither starting nor coming back asks a model.
- An agent brings the toron of its project back when that died and the app is closed. `.toron/up.log` says when each one began
  and why it ended.
- Each agent shows as online, working, starting, restoring, offline or, with a machine that does not answer, away. `toron away NAME`
  sends one away and `toron go NAME` calls it back, as do buttons on the Agents page and the search. A captain has a tool for
  that, `away`, for its own crew.

### Changed
- `toron serve` is what `toron up` was: one project alone, in the terminal and without the app.
- `toron join NAME neighbour DIR` is gone. Captains find each other.
- Where your words leave open what will be seen, a captain writes that down first and reads its list once more as somebody
  new to it, before it splits the work.
- Work goes to those of a crew who are there before any that was sent away.
- Closing the pane of an agent that has nothing to do, or leaving its program, sends it away. An agent that lost its process
  used to have none until there was something for it to do.

### Fixed
- A captain that gave a check that can never pass gives the right one, instead of the work going round in circles.
- What an agent looks at with quotes around it is found, and a function of Blood is shown whole when it says what it needs.
- A machine can have more than twenty projects.
- A check, or a command, that an agent leads back to the folder it is in runs where its change is.
- The Mac app showed the times of automations as long numbers.
- The program for Linux on Intel and AMD runs on older processors as well; before, it needed one of about 2013 or newer. Where toron does
  not run on a machine you add, it says so.
- `toron down` ends agents too that were still waiting for a toron that had died.
- In a folder where no toron is at work, commands said "Not Found" once the app had been started.
- A project on a branch with the name that git on the other machine gives to a first branch, mostly `main`, could not move there.
- The dot of a captain that is offline was green.
- What reads the changes that landed asks its model at most every five minutes and goes back ten changes, no longer thirty in a row.
- A verifier that works for ever no longer holds the captain's answer back: a trial has ten minutes, and what it did not try is said in
  the answer.

## [2.2.1] — 2026-12-25

### Fixed
- An agent whose turn ended, or failed at a limit, just while toron was starting again was left as working for up to 45 minutes.
  Its harness says so again until toron hears it.

## [2.2.0] — 2026-12-25

### Added
- OpenCode 2. Version 1 is no longer supported: it is another program, with other plugins and settings, and `toron doctor` says
  so where it finds it.
- An app for the Mac, with a window, a Dock icon, a menu bar and notices of its own, and no browser. It is `toron-app_darwin_arm64.zip` below;
  if a browser fetched it, let it in once under System Settings, Privacy & Security.
- A crew of several kinds: two on OpenCode and one on Pi, say, each with its model, how hard that thinks and what stands in.
  The first you name gets work first, and at a limit, or where a harness does not start, the others take over. On a captain's
  page, in the message box, in the settings for new captains, and as `--crew` said more than once.
- `toron doctor` opens a pane, and has it say which agents' programs it finds.

### Changed
- toron finds programs where a new terminal of yours finds them, also when it was started by something that knows less, and
  gives every pane the same.
- In the app, the page beside the list is a pane of its own, with round corners, a gap, and its top and bottom in line with
  the list's.
- A folder without git is looked into when you choose it in the app. A repository starts there only when you say so.

### Fixed
- Rex was not found on a Mac when toron or the app was opened from the Finder, from the Dock or at a sign-in: only the shells in
  Rex's own windows know where it is. The app also starts toron without what is set in the shell it was opened from.
- Shutting toron down within seconds of an agent's start no longer loses the session that agent was in.
- With OpenCode 2, agents ran in the server that all of yours share, without toron's settings; they showed as starting while they
  worked, were started anew every two minutes in another session, and thought as hard as before when you chose another level.
- An agent whose session its harness no longer has could not be started again. It begins another one now.
- Ctrl-C in the terminal of `toron app` ended the toron of every project that the app had started.
- The app writes Herdr-Core as its name is.

## [2.1.0] — 2026-12-24

### Added
- Automations that wait for something on GitHub: an issue, a label, a pull request, a comment, failed checks. What people
  wrote who may not write to the repository reaches an agent only after your yes to those very words.
- The app says when a captain or its crew finishes a turn on what you chose before, with a button to have the change at
  once, and what is in the way when no pane opens. `trials/README.md` lists what can happen between the app and a terminal,
  what toron does then, and how each case is tried.

### Changed
- Another model, harness, level or place for panes counts from the end of the turn at hand, for the crew too. Before, an agent
  at work could get more to do on the old one, and other panes waited for the next start.
- What tries toron from outside is written in Blood as well, with no Python left in it.

### Fixed
- An agent that you stopped could go on after a late message of its own about a limit.
- After you chose another model, an agent still waited for the limit of the old one.
- No pane opening looked like an agent that keeps crashing. Now it is no fault of the agent, and holds nobody else up.
- A program could live on unseen when its watcher was killed, or when a pane closed around something that ignores it.
- Rex brings its windows back after a crash with nothing in them. toron closes those that were its own.
- A pane that you renamed was lost to the app. Panes are known by their number now.
- `toron up` right after `toron down` said that another toron has the log open.
- The first two panes in tmux could get in each other's way, which cost a new agent 15 seconds.

## [2.0.0] — 2026-12-24

### Changed
- **toron is one program in Blood**, for what toron, flywheel and beads did together: asks in place of mail, jobs and
  beads; one shared tip in place of file reservations and worktrees; one log in place of the Nostr store, the index and
  the git archive; automations in place of cron files; and an app in place of the terminal dashboard. Agents have five
  tools in place of 83.

### Added
- Other machines, over your tailnet or ssh, through Rex: a page for each with how far it is and what stops it, several ways to
  one machine, and toron put there by itself. Phones have to be let in anew after 30 days away.
- Workflows: recipes in Markdown, of words for a captain, scripts, questions to you and waits, by hand or on a schedule.
- In the app: words are found inside threads, a `/` offers what can be done from where you write, an answer can be quoted,
  and a harness can have more than one account (`claude@work:opus`).

### Removed
- The Rust version, with its crates, docs, specs and scripts. Commit `e834941e` is the last one that has it, and what
  still builds against its crates can go on doing so from there. Older entries are about that version.

## [1.7.1] — 2026-11-09

### Fixed
- **Session-pinned multiplexer plane (`PinnedPlane`).** Prevents per-call fallback oscillation between `rex` and `hc`, eliminating split-plane namespace querying and ghost lease wiping.
- **Send armor deduplication and probe.** Fixed duplicate send-armor execution and half-open probe handling.
- **Lease boundary realigned.** Realigned lease boundary checks and claim epoch hydration.

## [1.7.0] — 2026-11-09

### Added
- **One same-plane identity snapshot (`PanePlane::identity_snapshot`).** Pane cleanup reconciles the pane and agent halves from one plane read; the fallback backend pins the pair, so a rex pane list can never be compared with an hc agent list. A failed pane list now aborts cleanup instead of marking every live identity dead.
- **Daemon-free behavior matrix in CI.** `scripts/e2e-behavior.sh` covers channel/job/mail/supervisor paths without a live daemon.

### Fixed
- **`channel post --mention` requires the body marker.** A `--mention Name` whose body lacks `@Name` exits 2 and publishes neither the channel post nor a 43001 job, matching the dispatcher's dual requirement.
- **Rex roster enrichment no longer shares one sweep deadline.** Each status call has its own bound and up to eight probe concurrently, so later blocks are not silently reported as `Unknown`; the cap still lists every pane.

## [1.6.1] — 2026-11-03

### Fixed
- **A failed OSC 7501 record is never masked by a finished sibling (`bd-xgea`).** `fold_attention` ranked `done` above `error`, so a root `state=error` with a `done` child classified `Done` and a pane read the failure as finished. Per the program-status protocol `error` is "failed and stopped" with the same lifetime as `done`: failure now outranks success for attention and maps to `Unknown` (never `Done`, never `Idle`), in both directions (failed root / done child and done root / failed child). `working` still outranks a failure (the terminal is busy).
- **The retired `loop` topology is `open` again (`bd-topology-loop-alias-qkdl`).** A restore commit re-added the `Loop` variant while the wire contract (0fe5b85c) says a stored `loop` loads as `open` and writers emit `open`; the roundtrip and the stored-fact assertion could never both pass. The variant is out of `ALL`/`as_str`/`global_of` and `parse(open|loop) = Open`; `G_LOOP` and its projection test stay — the choreography exists, the mode does not.

## [1.6.0] — 2026-11-03
### Docs
- ADR-0003 **Rev10** GS-062 live cutover: flip P0 busy-owner / P1 leave·close FireLive / lifecycle / delivery-cursor to **Landed** where toron call sites prove it; **ReAdd fence Landed** on live leave/close hold + settle_authority; join gen from held. Presence fail-closed via SQLite `ping()` (never Redis). Flywheel wake classifier (`wake_liveness`) is sibling ship `gs-062/wake-health` — not claimed on this toron tip.
- `docs/notes/2026-08-07-buzz-agentmail-comparison.md` — GS-062 delta (cutover landed).

### Changed
- **A reservation is a heartbeat (`bd-lease-ttl-180s-bayi`).** The default lease TTL is **180 s** (it fell back to the 90-day envelope TTL), `reserve renew` defaults `--extend-secs` to 180 s, and `reserve with-lease` renews by half a TTL every half a TTL while its child runs, so a long test run keeps its hold and a crashed wrapper frees the path in one TTL. A live holder that only works (no mail read) is vouched by acquire/renew/send.
- A pin is `--as`, else `AGENT_NAME`. `TORON_AGENT` and `FLYWHEEL_MAIL_AS` do not supply one. The guard, presence, and the operator console use that same pair and name `AGENT_NAME` when the pin is missing.
- **P0 dispatch fence (GS-062 Landed)** (Buzz #7337/#7340): public `DispatchPool::try_acquire` routes through `try_acquire_fenced` with wall-clock `now_ms` + current generation; private `try_acquire_slots` holds semaphore/in_flight; Drop→Release; live acquire inserts busy holder.
- **P1 presence fail-closed (GS-062 Landed)** (Buzz #7532 pattern, SQLite): ephemeral fanout uses `presence_admit(store.is_healthy())` via `BusEventStore::ping` (`SELECT 1`) — never hardcoded `true`, never Redis.
- **P1 convergence (GS-062 Landed)** (Buzz #7298): `ChannelStore::leave`/`close` run Propose→Commit→FireLive (Kick/Disable) and **clear authority after FireLive** (steady-state rejoin not permanently fenced). leave/close **hold** authority after FireLive (live join FenceReAdd); `settle_authority` ends hold; join attempted gen from **held** (not global counter) so other-channel bumps cannot skip FenceReAdd — **Landed**.
- **P1 workflow delete honesty (GS-062 Landed)** (Buzz #7735): `WorkflowHost` wires `WorkflowLifecycle` register/soft_delete/`try_start` on spawn path.
- **P1 delivery-cursor (GS-062 Landed)** (Buzz #7620): `wire_mention_dispatch_with_cursor` + session=assignee; agent-key≠delivery proof asserted at call site.
- **P1 workflow definition registry (GS-062 ask-user B):** `WorkflowHost.workflows` is `Arc<Mutex<Vec<Workflow>>>` shared on Clone — soft_delete_workflow and try_start / trigger-loop read ONE list (no Vec copy blind to soft_delete).
- **P0 dispatch fenced host path (GS-062 ask-user C):** live hosts use `DispatchPool::try_acquire_fenced` / `try_acquire_for_host` and journal/park `SleepUntilDeadline`; `try_acquire` Option shim remains e2e-only (must not map fenced Err→None on live path).

### Added
- **Lease-liveness oracle in the daemon (`bd-lease-liveness-oracle-ro8i`).** An expired file reservation held by a LIVE agent still blocks: `toron serve` installs a 5 s-refreshed pubkey→activity map (`mailbox/lease_liveness.rs`), the predicate is a sync membership read under a lock, and the clock enters only at the tick edge (injected `now_us`). No oracle installed keeps pure NIP-40, byte-identical to before. A transient store error keeps the previous map instead of publishing an empty live set (`99243cd6`).
- **`inbox_cursors.last_poll_us` (migration 0031, `bd-oracle-dead-source-72az`, `bd-liveness-any-command-mc34`).** Every authenticated command stamps liveness with the host clock at its effect edge — inbox read/`next`, acquire, renew, send — including empty inboxes, where the delivery high-water never advances. It is a separate column from the rumor-time `last_seen_us` delivery cursor, so a wall-clock stamp can never skip late-arriving mail.
- **Operator console (`toron tui`)** — the single-pane dashboard is now a Gmail-style console: five tabs (Mail / Channels / Agents / Dashboard / Settings), a responsive reader that folds three panes (108+ columns) to two (80+) to one pane at a time at phone width (40-79 columns, `h`/`l` switches) and refuses below 40x12, and vim keys (`q`, `?`, Tab/`1`-`5`, `j`/`k`, `space`, `g`/`G`, `h`/`l`, Enter, `/`, `a`, `m`, `r`, `[`/`]`, `-`/`+`, `d`, `t`, `c`, `C`). The whole thing is an Elm core — `tick(&Model, Msg) -> (Model, Vec<Effect>)` with no I/O in the fold (ADR-0031 §7) — and the host runs every effect under a bound (10s default, `TORON_TUI_TIMEOUT_MS`), reporting timeouts as a typed failure instead of hanging the pane. `--refresh-ms`, `--project`, `--as`, `--tab`, `--folder`, and `--all` select the store, identity, tab, folder, and closed-channel visibility; project falls back to `$TORON_PROJECT` and the agent to `$AGENT_NAME` (`--as` wins), and without either the tab fails loud rather than guessing. Channels and Dashboard refresh on a slower cadence than Mail/Agents so the console stays honest under a live tick.
- **Compose and send mail from the operator console (`bd-compose-send-xisd`)** — `c` opens a compose form on any tab: it prefills from the roster row under the cursor on Agents (so you can write to any registered pin, online or not), from the open conversation on Mail (a reply thread, subject copied verbatim), and blank otherwise. The form has seven stops (To / Subject / Body / Wake / Importance / Ack / Send) walked with Tab and Enter, a multi-line body whose caret follows the logical line it sits on (Up/Down keep the column), and every stop is drawn at every size — a stop Tab can reach but nothing renders is a defect, not a hidden feature. Wake and Importance cycle the same vocabulary `toron mail send` carries (`Standing`/`Tasked`, `normal`/`high`/`urgent`), encoded by the ONE `build_send_tags` the CLI verb uses, so the ring cannot be skipped by a second encoder. Send goes through `MailSurface::send_message`, and the status line tells the truth about what happens next: a landed send names the thread id, and when the roster knows the recipient has no live pane it says the wake waits in their digest rather than implying a notification. A refused send keeps the draft with the reason on it instead of discarding what you typed.
- **First-run onboarding in the operator console (`bd-u07c`)** — an empty pane now names the exact next command with THIS project and pin already substituted, so it can be pasted without editing: Mail offers `toron mail send … --to <pin> --subject <subject> --body <body>` (plus the room opener), Channels offers `toron channel create <id> --name <name> --project … --as …`, and Agents offers `toron agent bootstrap …`. An unknown pin stays a `<pin>` placeholder rather than a guess about who the operator is. Every hint is parsed by the same clap surface the binary uses (`onboarding_commands_parse_as_real_cli_invocations`), so a renamed flag or a new required argument fails the suite instead of rotting into a dead command in a pane nobody exercises.
- Engine run-path journal honesty (ADR-0032 Spec 6, `bd-engine-run-path-journaling-fwlx`): an effectful host-sink leaf dispatched with no injected `EffectRunner` is now marked `EFFECT_JOURNAL_BYPASSED` (`bypassed-no-effect-runner`) on its step value instead of falling through to the compat runner unflagged, and a sink an injected runner does not cover is marked `EFFECT_JOURNAL_SINK_UNCOVERED` (`bypassed-sink-uncovered`) — two markers because they are two gaps with two different fixes. Both warn loudly with the reason. Pure and engine-control leaves pass through untouched. (Since the flip below, the engine only ever emits the first: every reason a HostSink leaf can fall through is now "no runner injected". `EFFECT_JOURNAL_SINK_UNCOVERED` remains part of the contract for HOST runners that cover only some of their sinks.)
- The fail-closed half landed (`bd-engine-run-path-journaling-fwlx`, the same record): the engine now carries an explicit `EffectJournalMode`. `Recording` (default) keeps the bypass/uncovered markers for arms that record instead of perform; `Enforced` REFUSES an effectful host sink with no injected runner, so a dispatcher that really performs effects cannot run one nobody journaled. Both embeddings construct `Enforced` where they really dispatch (`flywheel/src/pane.rs`, `flywheel/src/cron.rs`, `toron-mcp/src/workflow_host.rs`) and `Recording` on the dry arms.
- `HostSink{verify}` routes through the normalized boundary's host-sink path like every other effectful leaf (it previously had its own direct-to-`VerifySink` arm that never reached an injected runner). The engine executes the embedding's `VerifySink` first and passes the already-executed result to the runner through the new `RunContext.provider_result`, so a journaling runner settles AROUND an effect that already happened rather than re-performing it (ADR-0024 Spec 2 keeps the sink the executor). Both runners journal the observation (flywheel's `effect_journal.rs`, toron-mcp's `mailbox_effect_runner`); a host with no `VerifySink` now reports the sink's own `{ok:false, error:"verify sink missing"}` and journals it as a proven failure, instead of failing with a generic "no sink" error outside the journal. The sink's whole contract moved behind `VerifySink::project`, so the projection cannot drift between callers.
- Fixed a latent render bug the verify arm carried: because it bypassed the shared dispatch path, a templated `command: "{{inputs.verify}}"` (the spelling the builtin repair loop uses) reached the `VerifySink` verbatim — the sink executed the literal placeholder instead of the verification command. `verify` now renders through the same `render_action` path as mailbox/job leaves.
- The run-lifecycle half landed (`bd-mi9n`, ADR-0032 Spec 5/6, the last item re-cut out of `bd-engine-run-path-journaling-fwlx`): the engine now reports its OWN run lifecycle through an injected `RunJournal` — `Started` → `Running` → `Succeeded`/`Failed`, one transition per phase — so an engine-driven run has a `workflow_runs` row without the embedding calling `create_run`/`cas_run_status` itself, and the run row and its effect rows agree on `run_id` by construction (the engine supplies the same id to both seams). `RunTransition { run_id, workflow, workflow_digest, phase }` is the payload; `WorkflowEngine::{local,remote}_with_resolvers_effect_mode_and_run_journal` are the mode+journal constructors, and every earlier constructor funnels through them with `None` (an absent journal = no run rows, the previous behavior, exactly). The seam is sync and best-effort by the same house rule as `EffectRunner`: a journal failure is reported loud and never changes the run's outcome.
- Idempotence is part of the contract, not a nicety: a durable run replays, so the same phase arrives more than once. `apply_run_status` is now the ONE write path for `workflow_runs` — the host's own `track_run_durable`/`set_run_state_durable` calls and the engine's injected journal both land there — so the row is created if absent (born `started`), CAS'd to the target only when it differs, and a terminal row never moves (toron-core refuses the CAS), so a replayed tail cannot resurrect a finished run and the two writers cannot double-write. The engine reports only the four phases it can prove; host-level states (`Suspended`, `Blocked`, `Cancelled`) stay host calls through the same path.
- Captain alias auto-bind at project ensure; roster recency (`last_active`, stale flag) with prune cadence; mail-surface honesty (read semantic, typed contact requests, corr re-use never returns a stale id).
- Receipts `degraded` state (acked-unknown, never resend-inviting) with printed corr-preserving resend pointer; `--resolve-bead` structural done-hold tag.
- Outer urgency tag on gift-wrap (visible without decrypting); `WhoIs.stale` defaults for pre-F2 daemon rows (wire compat).

### Fixed
- **Cross-instance lease visibility** (`ecd7b8d3`): a lease published through one mailbox is seen by a check through a second mailbox over the same store — exclusive hard-blocks and names the holder, shared stays advisory — proven by `two_mailboxes_one_store` tests, and the 5 s refresh keeps the oracle lag under a +7 s check horizon.
- **A store-skew refusal carries a machine marker (`bd-6as4`)** — when the shared index store is ahead of the running binary, the refusal is now stamped `toron-error=store_skew` (exported as `index::schema::STORE_SKEW_MARKER`) on both the migration-skew and the content-mismatch paths. The prose named the store, the ceiling and the fix, but nothing matched on it stably, so the sibling doorbell's health probe had to recognise a sentence. A caller that wants to classify the fault greps the marker; a caller that wants to read it still gets the sentence.
- **Operator console settles a refused fetch (`bd-u07c`)** — a typed failure only reached the status line, so a pane whose fetch was REFUSED said "loading…" forever: a fresh console with an unregistered pin showed `loading the index…` under an error status and never named a way out. A failure now settles the pane that owns it (`settle_failure`, keyed on the op) and the Mail list renders the refusal beside the command that fixes it (`toron agent bootstrap …`), cleared by the next successful fetch. Found by hunting why the real-PTY witness never saw the onboarding text it waited for; the witness now waits for the settled pane rather than a needle the header already satisfies.
- **Operator console follow-ups (`bd-hg50`)** — the agent detail card scrolls now (it had no scroll offset, so `j`/`k` were a no-op in that pane and a long task or status line just clipped), and a different agent opens at the top of its own card. The dashboard's slow tick fetches exactly what entering the tab fetches (`tab_enter_refresh`), because its arrival chart and inbox/agents/channels cards used to freeze at whatever the operator saw on arrival while the header sat next to a moving spinner saying "live". The phone-width path is also witnessed on a real terminal now: `crates/toron-cli/tests/cli_tui_pty.rs` runs the real binary on a 45x24 PTY (`script(1)` + `stty`, no new dependency), quits with `q`, and asserts the console drew, no resize card appeared and the exit was 0 — and it says it skipped, loudly, on a box without `script(1)` rather than passing quietly.
- **Operator console responsive ladder (`bd-y1co`)** — a review found the ladder was not real. `Stacked` was unreachable dead code (`MIN_W == DUAL_PANE_W == 80` made its arm empty); `Dual` silently dropped the sidebar, so the folder axis and the room list were invisible at 80-107 columns while `Pane::Sidebar` stayed focusable (j/k changed folders with nothing on screen); the folder highlight clamped against the message count instead of the folder count, so two messages plus `Important` highlighted `Unread`; `Enter` on a readerless tab installed a `Reader` pane that tab cannot show, after which Esc meant "close reader" instead of "quit"; a panicking effect never answered, so the in-flight count stayed above zero and every later refresh was refused (now DERIVED from live task handles, never accumulated); and a write did not clear the badge in the open reader (the list cleared on the next fetch, the reader never did). Server search hits are no longer re-filtered by a local predicate that cannot see the body, and rows whose read/ack state the projection does not carry no longer invent an unread dot or an owed ack. The ladder is now `TooSmall -> one pane (40-79 cols, phone width) -> dual (80-107) -> tri (108+)`, and it has the render witness it never had: `TestBackend` frames at 45 and 90 columns plus a tiling assertion for every mode.
- **GS-062 adversarial HIGH/MEDIUM (toron tip, requeue spin):** TRANSPORT-REQUEUE-HOT-SPIN — Transient Transport/acquire requeues use exponential backoff + retry budget (not flush_ready forever on 250ms timer); Exhausted stops. FLUSHNOW-TRANSPORT-AMBIGUOUS-AFTER-REQUEUE — FlushNow Transport+requeue returns quiet Delivered{deferred} (not Ambiguous→Unknown dual-publish). NOSIGNER-FAILED-PLUS-REQUEUE — NoSigner is terminal ProvenFailed with no requeue. REQUEUE-FLUSH-READY-LOST-ON-CONCURRENT-SUBMIT — Transient schedule applied on non-empty merge. LOW: flush tick drains FreshWindow without bus events. Regression tests + gs062-live.
- **GS-062 adversarial HIGH/MEDIUM (toron tip):** TRANSPORT-DROP-TRIGGER/FLUSHNOW — Transport/NoSigner after flush requeue (not warn+drop); FlushNow Transport requeues. PARTIAL-KEEP-FULL-SPEC — `retain_parents` so kind-43001 spec excludes SkipAlreadyDelivered. INFLIGHT-RESERVATION-LEAK — `ReservationGuard` Drop clears in_flight. REQUEUE-EVENT-STARVATION — trigger loop `COALESCE_FLUSH_TICK_MS` timer + event select. LOW: FlushNow acquire requeue → quiet Delivered deferred (not Ambiguous→Unknown). Regression tests + gs062-live if present.
- **GS-062 auto-fix HIGH/MEDIUM (adversarial):** EMPTYKEEP-INFLIGHT — `reserve_undelivered` keep=[] via SkipInFlight → `CoalescePublishError::InFlight` → Ambiguous/requeue (not Settled); cursor-proven skip stays AlreadyDelivered→Settled. ACQUIRE-DROP — trigger flush requeues on acquire Err; `host_acquire_for_assignee` sleeps full hold_bound (no 5s truncate). CREATE-CLOSED-NO-SETTLE — apply_lifecycle CHANNEL_CREATE+closed settles (CLI 39000 rebuild); live close() still holds. PARTIAL-WIRE — FlushNow/`mention_outcome` acquires via DispatchPool (captain C). Regression tests + gs062-live library harness.
- **GS-062 auto-fix ERROR fixes (tip cutover):** DeliveryCursor idempotent skip is `CoalescePublishError::AlreadyDelivered` → `ProviderOutcome::Delivered`/`Settled` (never Transport→Ambiguous→Unknown); `apply_lifecycle` leave/close calls `settle_authority` so rebuild/replay does not permanent-FenceReAdd (live `leave()`/`close()` still hold for in-process CS); `add_workflow` never calls `lifecycle.register` while holding `workflows` (lock order matches soft_delete). Captain A: CLI `channel_leave`/`channel_close` settle after successful publish CS. Captain C: `WorkflowHost` owns `DispatchPool`; trigger flush uses `host_acquire_for_assignee` / `try_acquire_for_host` (Park→deadline_wake); Option `try_acquire` remains e2e-only.
- `fetch_inbox` now HEALS the search projection at read time (bd-fts-projection-lag): the `messages`/FTS index's only writer was the daemon's unwrap loop, so a CLI-only session left fresh mail invisible to `search_messages` until a projecting daemon happened to run. The read door already decrypted each wrap — it now writes the unwrapped mail through the same dual sink the daemon uses (git-first, idempotent on rumor-id), with a chunked bulk pre-check so steady-state replays skip the sink entirely. Best-effort: a sink failure degrades to the previous lag, never fails the fetch; triggers do not fire on reads (the daemon loop owns `message_posted`).
- Cap eviction is FIFO BY ARRIVAL (`rowid`), never by `created_at` (bd-eifs): NIP-17/NIP-59 gift wraps carry a randomized `created_at` up to 2 days in the past for metadata privacy, so under `created_at ASC` eviction a just-arrived mail wrap was the OLDEST row in a full store and got pruned before any reader saw it — while send had already reported success. Live reproduction: the doorbell's kind-9 wake flood pins the store at `MAX_STORED_EVENTS` continuously, so the prune tick (60s) runs constantly and the eviction window is seconds; escalation/ack mail silently vanished. Storage age is arrival order; `created_at` stays protocol metadata (replay ordering is unchanged).
- One identity resolver for the strict guard (ADR-0018 D1a): `guard check` folded the lease HOLDER against the committer NAME **raw**, so when the roster could not name a holder the daemon rendered it as an 8-char npub prefix — a string no agent name can equal — and the owner's own lease blocked its own commit. Both comparison surfaces now go through ONE fold: a held lease and a committer are the same person when they fold to the same pubkey, whatever spelling either side used (pin, slug, alias, npub, or the daemon's `npub[..8]` holder fallback). The fold unions the daemon's roster (the writer's view) with a best-effort embedded `whois` lookup, and it is fail-closed by construction — a spelling it cannot attribute folds to ITSELF, never a wildcard, and an ambiguous npub prefix stays itself (two candidates are not an attribution). Embedded and daemon paths share the fold (`fold_from_agents_resource` surfaces the `toron://agents/{project}` document).
- `fetch_inbox` projects rumor assignment tags (`corr`/`wake`/`priority`/`audience`/`result_path`/`verdict`) onto the row. Envelope 1059 still carries none.
- NIP-17 wrap cache renamed `wrap_idempotency` (not SLA). Receipts sqlite remains durable truth.

### Docs
- ADR-0027 Tick Law sentence: live path is held (grounding leftover table stays historical).
- ADR-0032 records the 2026-09-14 implementation state (engine bypass markers + the first embedding adopting the host-owned journal); `engine/boundary.rs` no longer says a journal-less run is invisible.

## [1.5.0] — 2026-09-10 ADR-0031 slices S1–S5 plus xstate steals

### Added
- **ADR-0031 accepted** — herdr runtime study companion to flywheel ADR-0012; all slices landed green (bd-9m16, bd-9l7v).
- **Opaque `PaneId` plus `normalize_herdr_status` (S1, bd-r1si)** — workspace-qualified ids constructed at the adapter edge only; unknown dialects fail safe to `Unknown`, which never proves completion.
- **Activity-gated, occupant-pinned `prompt_wait` (S2, bd-i7bh)** — 5s activity gate, `Stalled` distinct from `Timeout`, blocked fail-fast with zero bytes sent, abort-first plus mid-wait-abort-wins (bd-p71i).
- **Pure dispatch decision core (S3, bd-hie0)** — `tick(Model, Msg) -> (Model, Vec<Effect>)`, named `Guard` and/or/not combinators, parameterized effects, serializable `machine_config`; std plus serde only, import-fenced.
- **Model-based path harness (bd-mvf1)** — BFS shortest per reachable state plus depth-capped DFS simple paths, all edges tick-derived (41 states / 41 shortest / 501 simple); guard-bypass caught on 56 transition-cover paths.
- **Typed inspection taxonomy (bd-ii04, bd-p71i)** — six XState source kinds plus toron `degraded`, actorRef analog on every event, `STAGE_MAP` covering all seven journal stages, `why_fold` that stops loudly at gaps.
- **Persist envelope cross-check (bd-eg09)** — version-tolerant `EnvelopeRow` (missing `v` reads as 1), strict `fold_strict` (write-ahead, monotonic, seq-continuity), live-store pins.
- **Frozen method-shapes fixture (S5, bd-ucjx)** — 40 tools plus 25 resources pinned in `tool-method-shapes-v1.json`; drift without regen fails red (proven on a live trial).
- **RUST PRACTICES in AGENTS.md** — pure decision cores, platform isolation, multiplicative perf, frozen contracts, test constructors, VERIFY honesty.

### Changed
- **Platform extraction (bd-nc5d)** — OS-gated blocks moved verbatim out of `daemon.rs`/`serve_lock.rs` into `platform/<os>.rs`; both files carry zero `cfg(target_os)`. Behavior-preserving.
- Bump `toron-core`/`toron-workflow`/`toron-mcp`/`toron-cli` 1.4.0 → 1.5.0.

## [1.3.1] — 2026-09-01 R-E2 kinds + inbox e2e

### Added
- **`error_kinds` on `Step` / `GraphNode` (ADR-0024 Spec 1 R-E2).** `fail_run` without kinds still warns; a classified list (`rate_limit`, `timeout`, `blocked`, `auth`, `cancelled`, `unknown`) is silent. Unknown names are lint errors.

### Fixed
- **e2e FetchInbox** initializers pass `thread_id: None` (sc1/sc2 compile on the thread filter field).

## [1.3.0] — 2026-08-31 Tick Law + doorbell bind (GS-005 → GS-009)

### Added
- **Mailbox p-tag for pin names (GS-006, bd-gkw9)** — `emit_ack_sla_expired` now `p`-tags pin names (was hex-only, so `watch_targets` never resolved pin-name audience → doorbell never rang); `check_ack_sla_expired` now has a 60s production caller in the doorbell dispatcher (was test-only).
- **ADR-0026 accepted (both waves)** — `FailureKind` + classifier, funded preflight, fallback chains, bounded mail-health + `mail_degraded` + loop-identity fail-loud (all verified file:line, one recorded deviation: escalation rides eprintln+Blocked).

### Fixed
- **Ingress seam typed (bd-0or2)** — `ingress_to_loop_msg` with real `pane.agent_status_changed`/`pane.exited` strings (were invented strings ignored downstream); only `Closed` maps to `BrClose`.
- **Tick arms real (bd-ugd1)** — `Herdr` buffers into `pending_events` + drains at next `Tick`; `WaveGate`/`CommandVerified` via `LoopEvent` state machine (were `let _ =` no-ops).

### Changed
- Bump `toron-core`/`toron-workflow`/`toron-mcp`/`toron-cli` 1.2.0 → 1.3.0.

## [1.2.0] — 2026-08-30 orchestration engine + guard facts

- Engine: kind-aware `fail_run` (rate_limit/timeout same-node retry, bounded), R-E1/E2/E3
  lint rules, `VerifySink` exec contract pinned by tests, graph-canonical runtime pins
  (park proof, `{ok:false}` predicate).
- Guard: GitFact producer — attributed commits append facts to the orchestrator journal
  (best-effort, never blocks); guard check hardened against stale-holder false blocks
  (bd-0pjf tracks force-release propagation).
- Channels: react resolves just-posted targets from the bus (cross-process visibility;
  cli_robot + e2e sc30 green).
- CLI: `contact captain --clear` for parent-death policy (ADR-0025 W4a, bd-auqj).
- Tracker: bd-o5t7 doorbell hardening umbrella closed — all mirrored children landed;
  superseded-upward by the fact fabric (bd-cy0s).

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.1.0] — 2026-12-24
- **herdr protocol v20 conformance (2026-08-20)** — herdr upgraded to 0.8.2
  (socket protocol 19→20). Wire structs verified field-for-field against the
  live `herdr api schema --json`: additive only from this client's
  perspective — no struct changes needed. `HDR_PROTOCOL` 19→20 (successor of
  bd-4eze's v19 bump); fixture regenerated from the live 0.8.2-preview
  daemon (`tests/fixtures/herdr-schema-v20.json`, v19 fixture removed); new
  typed error code `agent_blocked` (protocol v20: `agent.prompt` rejects
  agents waiting at approval/question dialogs WITHOUT sending — previously
  flywheel prompts could type into a blocked agent's dialog; classification
  stays `SendVerdict::Coded`, no respawn/stall semantics). Empirical
  subscription-shape check: the daemon accepts `type` + dotted event names
  on `events.subscribe` (its own schema's EventMatch def with `event` +
  underscores diverges — herdr-side doc bug, client shape confirmed
  correct). Live round-trip + 27 backend tests + flywheel deps gate green
  ("herdr protocol: 20 (verified 20)").

- **Catalog pipeline (toron.dev ADR-0002 D3, 2026-08-14)** — `toron catalog`
  emits the machine-readable surface catalog to `docs/catalog/toron-mcp.json`:
  all 38 AM-Rust parity tools (name, group, description, input/output JSON
  schemas verbatim from the rmcp `#[tool]` definitions; the bd-h3oj additive
  excluded by contract) + the 25 resources + the CLI `Command` enum
  introspected from clap. `cargo test catalog_freshness` regenerates and
  diffs — a surface change without a regen fails red (unmergeable). New
  extractor modules: `toron-mcp/src/catalog.rs`, `toron-cli/src/catalog.rs`.
- **ADR-0014 — Kind Registry Specification (2026-08-14)** — formalizes all 12 custom
  Nostr kinds (fields, d-tag semantics, lifecycle states, `status:` field on 30031,
  @mention `p` tag convention, job lifecycle 43001-43006, approval kinds 46011/46012).
  Documents the process for adding/deprecating kinds. Amends ADR-0003.
- **ADR-0015 — Flywheel ↔ Toron Integration Contract (2026-08-14)** — formalizes the
  boundary: flywheel guarantees (one-way dep, single mail surface, `MessageId` String,
  single herdr client), toron guarantees (`MailSurface` superset, atomic reservations,
  crash-survivable workflows, durable root, addressable dedup, bounded @mention), what
  each side must NOT assume, and the versioning process.
- **Skill updates (2026-08-14)** — tool count 38→39 (38 AM-Rust parity + 1 toron additive
  `release_file_reservations_by_reason`). Skill version 0.2.0→0.3.0. Added 3 reference docs
  (mcp-surface, workflow-engine, daemon-ops). Added CLI table entries for `workflow`, `status`,
  `config`, `metrics`, `tui`, `doctor reconstruct`.
### Added

- **ADR-0012 — Standalone Cron Type (`bd-25g7`, 2026-08-11)** — cron is a FIRST-CLASS
  scheduled primitive DISTINCT from workflow (NOT a workflow-with-schedule-trigger). `CronSpec`
  (schedule + owner + scope + mode + `CronSpecPolicy` + a steps body composing workflows via
  `call_workflow`), `parse_cron`, `lint_cron`/`cron_lint_yaml` (distinct from workflow lint), and
  the engine cron path: a `CronManager` over `CronSpecRegistration`s, each a Resonate
  `ctx.sleep` durable-sleep loop firing the body as a durable child (`run_cron_tick`), with
  `catchup: latest` on wake. One engine, two input types (workflow + cron). Amends ADR-0005
  Spec 3.
- **ADR-0011 — Coalition Orchestration (toron-core substrate, `bd-foh8`, 2026-08-10)** — file
  reservations gain a `status: intent→held→released` tier (30031 state machine; status-less =
  held backward-compat). The conflict check splits HARD (held → block) vs SOFT (in-TTL intent →
  freeze+propose, NOT a hard block); `declare_intent` + intent TTL + must-convert (anti-griefing).
  Request-release negotiation + escalation. The atomic conflict-check floor is NEVER removed.
  Substrate for flywheel coalitions (NIP-29 channel + goal run).
- **ADR-0010 — Execution Wiring (engine surface, 2026-08-09/10)** — value-returning actions +
  `on_error: fail_run` (kind-46012 `status=failed`), the real-runner subprocess-reuse dispatch,
  headless (`harness -p --mode=json` + `runs/<run_id>.jsonl`) vs pane execution modes,
  `--execute`, the model registry (`models.toml` + per-harness injection + retry-on-429
  fallback), and per-step harness override.

### Fixed

- **Reservation replay-window truncation (P0, commit bd97afb, 2026-08-10)** — `BusEventStore`
  applied the SQL LIMIT (default 1000, ASC) to the raw scan BEFORE the kind filter, so with
  >1000 events the newest reservations were invisible to the conflict check → two distinct
  agents could hold the same exclusive path. Kind filter pushed into SQL. Verified live: a
  cross-agent acquire of a held path now hard-blocks.

- **P4.4 cron failure policy (ADR-0005 Spec 3, `bd-p4-bead-on-fail-0uaf`,
  toron-workflow)** — the DECISION layer of bead-on-failure + repeat-failure
  escalate. `cron_failure.rs`: pure `evaluate` (on_failure / on_repeat_failure
  at the exact `repeat_threshold` / on_success resets the streak), `is_failed`
  (kind-46012 `status=failed` shape), `failure_details`, `FailureBundle`, and
  a distinct-newtype `PolicySink` (TypeId-safe). The cron loop now captures
  each tick's child output and records a `PolicyEvent` on the sink; the
  embedding (flywheel) performs the side effects (`br create` bead / kind-14
  escalate DM). The consecutive streak is a durable loop local — a fresh loop
  (e.g. after restart) starts at 1, never double-counts. `PolicySink` is
  registered on the engine like the approval/spawn sinks. Rows green:
  `cron_failure_bead` (sc22) + `cron_escalate` (sc23, threshold exact);
  6 cron_failure unit tests; 123 toron-workflow tests; full e2e suite green.
- **P4.3 cron manager (ADR-0005 Spec 3, `bd-p4-cron-mgr-ur33`, toron-workflow)**
  — a Resonate **durable-sleep loop** drives each registered cron: the
  manager registers a `cron_loop` durable function; per cron, `cron:{name}`
  loops `ctx.sleep(until next tick)` → fires the owning workflow as a durable
  child → advances the durable checkpoint. Restart survival + no-double-fire
  fall out of Resonate replay (deterministic child ids, `cron:{name}`
  re-invocation resumes the same loop). Missed-tick policy = **`latest`**
  (`latest_due_at_or_before` picks the most-recent due tick at-or-before now —
  one run on wake, never a burst). Cron-expression parsing (`next_due`,
  5-field vixie → 6-field crate) lives in toron (ADR-0003 3A: no flywheel
  import); flywheel's `crons.toml` registry bridges via the `CronRegistry` DI
  seam. `cron` + `chrono` deps added. Rows: `cron_success` + `cron_restart`
  (sc21) + `cron_catchup` (sc24) green; 7 cron unit tests; 117 toron-workflow
  tests.

### Fixed

- **Approval/spawn promise-park regression (ADR-0005, `bd-p4-spawn-await-pxw6`)** —
  `ApprovalSink` and `SpawnSink` were the SAME concrete type
  (`Arc<Mutex<Vec<String>>>`); the Resonate dependency map keys by `TypeId`, so
  the second registration silently shadowed the first and every
  `get_dependency::<Sink>` resolved to the spawn sink. Approval runs parked
  their promise_id into the wrong channel — the embedding never saw it and
  `request_approval` appeared to hang (sc11/unit red post 0.6 migration).
  Both sinks are now distinct newtypes with `Deref` (unique `TypeId`, call
  sites unchanged). Approval + spawn + sc11 + sc18/sc19/sc20 all green;
  branch `then/else` test also now exercises the else arm.

### Added

- **P4 — Smart cron COMPLETE (ADR-0005, epic `bd-p4-smart-cron-xvbj` closed)** —
  self-reporting + defined-fixer cron fully landed: schedule trigger extension
  (P4.1), spawn-await + promise↔job binding (P4.2), Resonate durable-sleep
  cron manager with `latest` catch-up + restart survival (P4.3), failure policy
  with bead/escalate decisions (P4.4), sagas→workflow migration (P4.5), cron
  CLI (P4.6), and the full P4 Behavior Test Matrix (P4.7). **ADR-0005 now FULLY
  COMPLETE (P0–P6).** Final verification (BlackMarsh): verify-gates.sh PASS,
  toron-workflow lib 123/123, toron-e2e p1,p2,p4 39/39.
- **P4.2 spawn-await CLOSED (ADR-0005 Spec 4a, `bd-p4-spawn-await-pxw6`)** —
  spawn action + promise↔job binding + no_claim_timeout landed and closed by
  BlueOak; approval/spawn sink TypeId fix (see Fixed) shipped in the same bead.
- **P4.7 ALL P4 Behavior Test Matrix rows GREEN (ADR-0005, `bd-p4-tests-4cl7`,
  toron-e2e)** — harness fixtures (`tests/common/mod.rs`) + scenario IMPLS for
  every P4 row, against the landed P4.3/P4.4 code: `sc18` spawn_no_claim_timeout,
  `sc19` spawn_await_resume, `sc20` spawn_await_failure, `sc21` cron_success +
  cron_restart (BlueOak, hardened), `sc22` cron_failure_bead (FAILED run →
  PolicySink Bead event with full FailureBundle; human-in-loop when no fixer),
  `sc23` cron_escalate (repeat_failure ≥ threshold → Escalate event, streak ≥
  threshold), `sc24` cron_catchup (`latest_due_at_or_before` selects the latest
  missed tick — one, not a burst; manager wake fires a single tick). Full suite
  `cargo test -p toron-e2e --features p1,p2,p4` = 39/39 green; toron-workflow
  lib 123/123. The `p4` feature gate (p4 = p5). sc22/sc23 assert the policy
  DECISIONS (sink events); flywheel's `br create` / kind-14 DM execution is the
  embedding's wiring.
- **P4.7 P4 behavior-test HARNESS (ADR-0005, `bd-p4-tests-4cl7`, toron-e2e)** —
  shared cron fixtures (`tests/common/mod.rs`: `boot_server`/`wait_ready`,
  `cron_registry`/`fixture_registration`, `housekeeper_workflow`,
  `noop_runner`/`housekeeper_resolver`, `next_tick`) + scenario skeletons for
  the remaining FW rows — `sc22_cron_failure_bead` (P4.4: FAILED run → br bead
  with full failure bundle, human-in-loop when no fixer), `sc23_cron_escalate`
  (P4.4: repeat_failure ≥ threshold → kind-14 DM, importance=high/ack_required),
  `sc24_cron_catchup` (P4.3: missed tick → `latest` catch-up, no burst). All
  `#[ignore]`d until their P4.3/P4.4 dependencies land; the `p4` feature gate
  (p4 = p5) added. `sc21_cron_durable_loop` (BlueOak) covers `cron_success` +
  `cron_restart`. Run: `cargo test -p toron-e2e --features p4`.
- **P4.7 P4 Behavior Test Matrix rows (ADR-0005, `bd-p4-tests-4cl7`, toron-e2e)**
  — SC rows landed: `sc19_spawn_await_resume` (spawn+await SUSPENDS, resumes on
  kind-43004 resolve, run completes with the job result) and
  `sc20_spawn_await_failure` (kind-43006 reject → step fails, NOT a decision).
  Both green against BlueOak's P4.2 engine chain. `sc18_spawn_no_claim_timeout`
  (UT row) green. Run: `cargo test -p toron-e2e --features p5`.
- **P4.1 schedule trigger extension (ADR-0005 Spec 3, `bd-p4-schedule-ext-5v2s`,
  closed)** — trigger owner/scope + workflow cron policy landed (toron 2bc9840,
  flywheel 68fcc84). P4.1 closure was previously unrecorded in this changelog.
- **P4.2 spawn action + promise↔job binding (ADR-0005 Spec 4a,
  `bd-p4-spawn-await-pxw6`, engine chain)** — `spawn` action, `ProfileResolver`
  DI seam, `spawn_sink` side-channel, `resolve_spawn`/`reject_spawn` bridges,
  and the resonate-sdk 0.6 engine migration (a1fe947). The 43001 emit carries
  the promise_id in its `spec`; 43004/43006 resolve/reject the parked promise.
- **Squads (ADR-0005 P6.1/P6.2, flywheel)** — `Squad` (named group of profile
  counts) + `Squad::from_recipe` mapping the legacy `Recipe{oc,pi,gk,extra}`
  onto profiles; `flywheel squad {list,show,spawn}` (spawn resolves members
  via `Profile::resolve`); `recipes list` stays an alias. P6.1/P6.2.
- **Runs dashboard (ADR-0005 P6.3/P6.4, flywheel)** — `flywheel runs
  {list,show,pending,digest}` reads the per-project JSONL logs into a run list
  with state + owner + advisory per-run cost; `digest --since N[smhd]`
  reports failures/parked/broken>N; `--robot-snapshot` now carries a `runs`
  array for agent drivers.
- **P6 — Squads + observability COMPLETE** (ADR-0005, epic
  `bd-p6-squads-observability-61td`): squad/recipe unification, squad CLI +
  recipes alias, runs dashboard, robot-snapshot runs section, and the P6
  Behavior Test Matrix rows (`recipe_to_squad`, `runs_view`, squad CLI,
  `snapshot_runs`) all green. P6 is the last closed phase before P4 (smart
  cron) under the ADR-0005 orchestration tier.
- **ADR-0004 primitives LIVE in the daemon** (bd-pkc part 1): the MCP
  daemon's inbound path now runs the `UnwrapPipeline` projection loop
  (`Mailbox::spawn_unwrap_loop`) — inbound gift-wraps are unwrapped with the
  local agent keys, gated by the G14 contact policy, operator-Overseer-bypass
  aware, and written idempotently to the index. Wired in `demo_mailbox()`.
  The pipeline rebuilds when the on-disk agent-key set changes (runtime
  registration). Agent-key signature is now file-path based (no argon2 KDF in
  the async loop — the ≈1s/key decrypt runs once per registration, not per
  wrap). `BusPolicySource::load_many` added for multi-recipient policy
  snapshots.

### Changed

- **Edition 2021 → 2024** across all 5 workspace crates. Unlocks `let_chains`
  / `if_let_guard` (stable, edition-2024-gated); applied to 10 non-test
  sites + the test suite (nested `if let` collapses, clippy
  `collapsible_if`-driven). `std::env::set_var`/`remove_var` are `unsafe` in
  edition 2024 — the env-dependent test cases moved from unit tests to
  integration tests (`tests/{guard_env,coalesce_env,git_binary_env}.rs`),
  env parsing extracted to pure fns (`parse_timeout_ms`, `parse_millis`).
  `gen` reserved-keyword collision in a CLI test identifier renamed.
- **`Backend` trait → native async-fn-in-trait (AFIT)** — removed the
  `async-trait` macro from the trait + herdr/tmux/mock impls and the
  per-call `Box<dyn Future>` boxing. `Bus` + `ProjectionSink` deliberately
  keep `async-trait` (they are used as `dyn`; AFIT/RPITIT traits are not
  dyn-compatible — measured). async_trait sites 10 → 6.
- **Toolchain: nightly → stable** (`rust-toolchain.toml`). The workspace
  uses zero `#![feature]` gates; edition 2024, let-chains, and AFIT are all
  stable. Removes nightly-only build risk. Note: this shell's nix-profile
  `cargo-clippy` (nightly driver) shadows rustup's — use `cargo +stable
  clippy` or the rustup binary; CI (rustup-based) unaffected.

### Fixed

- **Inbound gift-wraps attributed to their project** (2026-08-08) — the
  unwrap-loop projection stored an empty `project_slug` (the wrap hides
  metadata), so project-filtered search always returned `[]`. Registration now
  indexes the `agents` table with the verbatim project slug, and the pipeline
  resolves `project_slug` from the recipient key at projection time; absolute
  project keys round-trip exactly (leading separator preserved).
- **Absolute project keys no longer escape `data_dir`** — `agent_key_path`
  strips the leading separator (was: `PathBuf::join` discarded the prefix, so
  keys landed in the slug's own tree and the unwrap-loop key scan never found
  them → projection never ran); the local-key scan is a bounded recursive walk
  (MAX_DEPTH 16, symlink-safe).
- **`search_messages` envelope parity with agent-mail** — returns
  `{result, next_cursor}` (`s<sort>:i<last-id>`) when rows are non-empty,
  matching the AM contract so the flywheel parity harness can compare shapes.

### Notes

- **RESOLVED (working tree, BlueOak P4.2 lane): `request_approval` suspend
  regression** — root cause was a TypeId collision in the Resonate dependency
  map: `ApprovalSink` and `SpawnSink` were both `Arc<Mutex<Vec<String>>>` type
  aliases, so `get_dependency` resolved both to the last-registered sink after
  the resonate-sdk 0.6 migration (a1fe947). Fix: distinct newtypes (unique
  `TypeId`), `Deref` preserves call sites. sc11 (ADR-0004 suite) + engine
  approval unit tests green again. Full p1/p2 e2e suite green.
- Bead bd-3wc closed: the "nightly features" payoff for toron is delivered
  by stable modern Rust + edition 2024, not `#![feature]` gates.
- **Parity shape catalog** (bd-96a/bd-3mp): `docs/parity/known-divergences.md`
  documents the intentional toron-vs-AM-Rust response-shape divergences (npub
  vs integer id, `*_ts_us` vs ISO, event-id returns, nested-vs-flat
  summaries). Cross-checked against `toron-mcp` `ToJson` impls + `toron-core`
  mailbox. Companion to `docs/parity/am-rust-tool-catalog.md` (the frozen
  38-tool surface). Unblocks bd-jgd (outputSchema).
- **Research epics filed as notes** (bd-nyg, bd-9o9): ATC learning-loop
  framework (`docs/notes/2026-08-07-atc-learning-loop.md`) and the Forge
  NIP-34 plan (`docs/notes/2026-08-07-forge-nip34-research.md`) — the latter
  carries a kind-map CORRECTION vs the ADR-0003 §Forge draft (canonical
  NIP-34 assigns `30621`=git commit, `1630`=Open status; only `46011` is
  toron-custom).

## [1.2.0] - 2026-08-24

Nostr protocol hygiene, NIP-29 group metadata (ADR-0023), rust-nostr 0.45.
Tracker: `bd-tt5o`, `bd-zb0y`.

### Added

- **ADR-0023 — NIP-29 group metadata** — channel create/close emit kind
  **39000** (`d`=`h`=channel id); join/leave emit **39002** member snapshots
  (`p` tags + JSON member list in content). Kinds 40/41/42 ingest-only.
  `ChannelStore` stays the membership gate. No 9000–9008 admin, no new MCP
  tools. Named rust-nostr kinds: `Kind::GroupMetadata` / `Kind::GroupMembers`.

### Changed

- **rust-nostr 0.45.2 / nostr 0.45.3** — protocol types live in the `nostr`
  crate (no `nostr_sdk::nostr` nest). Signing is `FinalizeEvent::finalize`.
  Relay bus uses `Client::notifications()` / `ClientNotification`. NIP
  features (`nip44`/`nip49`/`nip59`) plus `os-rng` sit on `nostr`.
- **`gift_wrap` is synchronous** — rust-nostr 0.45 `GiftWrapBuilder` is
  sync. Callers drop `.await`.

### Fixed

- **NIP-01 addressable latest-wins** — store rejects an older `created_at`
  for the same `(kind, author, d)`. Same-second upserts last-write-win
  (`Timestamp::now()` is 1s). Projection ties use the lowest event id.
- **Gift-wrap verify-before-decrypt** — envelope Schnorr sig is checked
  before NIP-44 decrypt (NIP-44/NIP-59).
- **NIP-10 marked `e` tags** — hex thread ids emit `["e", id, "", "root"]`
  (positional e-tags are deprecated).
- **NIP-25 reactions** — kind-7 now carries `p` (target author) and `k`
  (target kind) plus `e` and `h`.

## [1.1.0] - 2026-08-07

ADR-0004 Operational Hardening & Agent-Automation Efficiency (all 5 ships
shipped via beads, each governed-by ADR-0004). No MCP-surface change: the
38-tool / 25-resource / 9-cluster parity surface is preserved.

### Added

- **Mention coalescing** (`toron-workflow::coalesce`, Ship 1, bd-bzu):
  `MentionCoalescer` batches N `@mention`s to one kind-43001 job per
  assignee. Default 2s window (`TORON_COALESCE_WINDOW_MS`), 500ms
  immediate-flush sub-window (`TORON_COALESCE_SUBWINDOW_MS`) so a lone
  mention does not pay full window latency, hard cap 64, identical-mention
  dedup. Coalesced job keeps the wire shape (kind-43001, richer `spec`).
- **Workflow loop-prevention** (`toron-workflow::trigger_filter`, Ship 2,
  bd-nsv): `should_evaluate_trigger_event` excludes job kinds 43001–43006,
  workflow-run kinds 46001–46012, gift-wrap 1059, and events tagged
  `toron:workflow-emitted` at trigger INGRESS (not projection). Kind-only
  form for bus pre-filters. Regression test
  `self_send_message_workflow_cannot_loop`.
- **`toron doctor reconstruct`** (Ship 3, bd-jwa): disaster-recovery CLI
  rebuilding the SQLite index from the Git archive (`rebuild_index_from_git`,
  sc14a_dr_rebuild parity proof). Integrity + row pre-check → Healthy skip /
  dry-run preview / forensic bundle + quarantine → build fresh →
  convergence verify → atomic POSIX rename. Exit codes 0 ok · 1 failed
  (quarantine preserved) · 3 diagnostic. Flags `--dry-run`, `--project`,
  `--data-dir`.
- **Bounded workflow `if:` guard evaluation** (`toron-workflow::guard`,
  Ship 4, bd-n87): runtime evaluator (lint previously only validated
  syntax). 100ms timeout (`TORON_GUARD_TIMEOUT_MS`), 4 Buzz custom fns
  (`str_contains`, `str_starts_with`, `str_ends_with`, `str_len`),
  sandboxed evalexpr, fail-stop `TooComplex`/`TimedOut`/`TypeError` outcomes.
  Complexity pre-scan (chars, paren depth, bracket depth, subexpression
  count) prevents stack-overflow SIGABRT in evalexpr's recursive tree
  builder on adversarial expressions.
- **Operator Overseer bypass** (Ship 5, bd-o1h): operator-key-scoped
  override — operator-signed kind-14 messages tagged `toron:overseer` with
  `high`/`urgent` importance SKIP contact-policy enforcement at the
  projection (`block_all` cannot block the operator). Key-scoped, not
  name-scoped (an agent cannot spoof `HumanOverseer`). CLI
  `toron mail overseer --to <agent> --body <...>` signs with the operator
  key, sets importance=high, prepends the override preamble. Bypass requires
  the `toron:overseer` tag (operator key alone is not a blanket bypass).

### Changed

- All 38 MCP tools now declare `annotations` (`read_only_hint` /
  `destructive_hint`) — previously 27/38 lacked them (ADR-0003 rev7 L38).
- ADR-0004 Ship 5 env surface: `TORON_OPERATOR_KEY` (path to encrypted
  ncryptsec, matching the existing operator-key load) rather than a raw
  nsec in env.
- Crate versions aligned with the tag scheme: 0.1.0 → 1.1.0 across all
  workspace crates.

### Fixed

- **WAL checkpoint seal (critical)**: `build_fresh_index` now closes all
  pool connections deterministically (`close().await`), checkpoints on a
  single connection with an explicit busy check, and re-verifies the main
  file row count post-checkpoint — a busy checkpoint can no longer silently
  lose uncheckpointed WAL frames on the atomic rename (fail-loud, not
  fail-silent).
- **Guard timeout constant drift**: lint `GUARD_TIMEOUT_MS` now sources the
  runtime `guard::DEFAULT_TIMEOUT_MS` (single source of truth).
- **Guard complexity pre-scan** extended to `[`/`]` bracket depth (evalexpr
  array-literal nesting recursion surface).
- **Release builds on macOS arm64** (`cargo install`, `--release`): cargo's
  1.9x default `strip = "debuginfo"` corrupted the LINKEDIT segment of
  large proc-macro dylibs (`sqlx_macros` ≈ 8.8MB) — dyld rejected them at
  load with "mis-aligned LINKEDIT string pool", breaking
  `cargo install --locked --path` / any release build. Fixed with an
  explicit `[profile.release] strip = "none"` in the workspace manifest.
- **Leftover unused imports** in `trigger_filter.rs` test module removed.

### Security

- Overseer bypass is npub-scoped (seal signer == operator, NIP-59-enforced)
  + tag-scoped + importance-scoped — strictly stronger than AM-Rust's
  name-based `HumanOverseer`.

## [1.0.0] - 2026-08-06

ADR-0003 complete: Nostr-native agent mailbox — 38-tool / 25-resource
AM-Rust parity on Nostr, plus the collaboration & automation superset.
103 beads shipped. See `docs/decisions/0003-nostr-mailbox-fabric.md`.

### Added

- **Phase 1 — AM-Rust mailbox parity on Nostr**
  - Schnorr-signed identity, NIP-17/NIP-44/NIP-59 gift-wrap (true BCC,
    private acks)
  - NIP-49 ncryptsec key store, frozen kind registry
  - InProcessBus (Buzz pipeline: verify → auth → dedup → fanout → hooks),
    dual-emit tags
  - sqlx + FTS5 (porter unicode61 contract), write-behind cache, Git archive
    projection
  - Addressable replaceable + projection key-priority (operator > agent) for
    force-release
  - 38 rmcp `#[tool]` methods + 25 resources + subscriptions (<50ms inbox
    push)
  - Conformance harness, CI gates, CLI (operator + robot + bench), TUI
    dashboard
- **Phase 2 — Collaboration & Automation superset**
  - Resonate durable workflow engine — `request_approval` suspends, survives
    crash, resumes (Buzz WF-08 fix)
  - NIP-29 channels (membership-only gate, global-sub exclusion)
  - Job lifecycle 43001–43006 + @mention dispatch + A7 semaphore
  - Ephemeral presence 20001 + persona packs
- **Integrated mode** (Decision 3A): flywheel embeds toron-mcp in-process

### Notes

- `#![forbid(unsafe_code)]` workspace-wide; 0 asupersync; 0 fastmcp
  (CI-gated via `scripts/verify-gates.sh`).
